//! Trusted Web compiler process adapter. Compilation and ID acceptance are
//! separate operations; the pending result holds the shared semantic lock.
use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
use crate::application::build::BuildControl;
use super::{
    host_process::{ProjectLock, RunDirectory, diagnostics, wait_controlled},
    web_compilation::{VerifiedWebCompilation, WebCompileOptions, WebCompileRequest, read_plain, validate_request, verify_web_compilation},
};

const MAX_JSON: u64 = 8 * 1024 * 1024;
static NEXT_ID_WRITE: AtomicU64 = AtomicU64::new(0);

pub struct NodeWebCompiler {
    node: PathBuf,
    tool: PathBuf,
    timeout: Duration,
}

impl NodeWebCompiler {
    /// Only trusted, machine-local host paths, never project executable settings.
    pub fn new(node: PathBuf, tool: PathBuf, timeout: Duration) -> Self {
        Self { node, tool, timeout }
    }

    pub fn from_host_environment() -> Result<Self, String> {
        let required = |name: &str| -> Result<PathBuf, String> {
            let path = PathBuf::from(std::env::var_os(name).ok_or_else(|| format!("Set {name} to a trusted absolute path"))?);
            if !path.is_absolute() { return Err(format!("{name} must be absolute")); }
            Ok(path)
        };
        Ok(Self::new(required("COCOS_SEMANTIC_NODE")?, required("COCOS_WEB_COMPILER_TOOL")?, Duration::from_secs(120)))
    }

    pub fn compile(&self, project_root: &Path, entries: Vec<String>, options: WebCompileOptions,
                   control: &BuildControl) -> Result<PendingWebCompilation, String> {
        control.checkpoint()?;
        if !self.node.is_absolute() || !self.node.is_file() || !self.tool.is_absolute() || !self.tool.is_file() {
            return Err("Configure absolute trusted Node and build-stage.cjs paths".into());
        }
        let root = std::path::absolute(project_root).map_err(|e| e.to_string())?;
        if !root.is_dir() { return Err("Project root must be a directory".into()); }
        let settings = root.join("settings");
        fs::create_dir_all(&settings).map_err(|e| format!("Create settings: {e}"))?;
        if !fs::symlink_metadata(&settings).map_err(|e| e.to_string())?.file_type().is_dir() {
            return Err("Expected plain project settings directory".into());
        }
        let lock = ProjectLock::acquire(settings.join(".semantic-generation.lock"))?;
        let id_file = settings.join("interface-ids.json");
        let previous_bytes = read_ids(&id_file)?;
        let previous_ids: BTreeMap<String, String> = match &previous_bytes {
            Some(bytes) => serde_json::from_slice(bytes).map_err(|e| format!("Invalid persistent IDs: {e}"))?,
            None => BTreeMap::new(),
        };
        let request = WebCompileRequest { version:1, target:"web".into(), project_root:root.clone(),
            entries, previous_ids, options };
        validate_request(&request)?;
        let raw = serde_json::to_vec(&request).map_err(|e| e.to_string())?;
        if raw.len() as u64 > MAX_JSON { return Err("Build request exceeds size limit".into()); }

        let compilation=self.execute_request(&root,&raw,control)?;
        if read_ids(&id_file)? != previous_bytes { return Err("Persistent ID mapping changed during compilation".into()); }
        control.checkpoint()?;
        Ok(PendingWebCompilation { compilation, id_file, previous_bytes, request, _lock:lock })
    }
    fn execute_request(&self,root:&Path,raw:&[u8],control:&BuildControl)->Result<VerifiedWebCompilation,String>{
        let run = RunDirectory::create()?;
        let stage = run.0.join("stage");
        fs::create_dir(&stage).map_err(|e| e.to_string())?;
        let request_file = run.0.join("request.json");
        fs::write(&request_file, &raw).map_err(|e| e.to_string())?;
        let stderr = run.0.join("diagnostics.log");
        let log = File::create(&stderr).map_err(|e| e.to_string())?;
        control.checkpoint()?;
        let mut child = Command::new(&self.node).arg(&self.tool).arg(&request_file).arg(&stage)
            .current_dir(&root)
            .env_remove("NODE_OPTIONS").env_remove("NODE_PATH").env_remove("ESBUILD_BINARY_PATH")
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::from(log))
            .spawn().map_err(|e| format!("Start Web compiler: {e}"))?;
        let status = wait_controlled(&mut child, Some(control), self.timeout, "Web compiler")?;
        control.checkpoint()?;
        if !status.success() { return Err(format!("Web compiler failed ({status}): {}", diagnostics(&stderr))); }
        let compilation = verify_web_compilation(&stage, &raw)?;
        compilation.report.toolchain.verify_host(&self.node,&self.tool,None,true,Some(control))?;
        Ok(compilation)
    }
}

fn read_ids(file: &Path) -> Result<Option<Vec<u8>>, String> {
    match fs::symlink_metadata(file) {
        Ok(_) => read_plain(file, MAX_JSON).map(Some),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("Read persistent ID mapping: {e}")),
    }
}

/// Dropping a pending result leaves the prior ID mapping unchanged. The host
/// can inspect the verified result but cannot mutate it before ID acceptance.
pub struct PendingWebCompilation {
    compilation: VerifiedWebCompilation,
    id_file: PathBuf,
    previous_bytes: Option<Vec<u8>>,
    request:WebCompileRequest,
    _lock: ProjectLock,
}

impl PendingWebCompilation {
    pub fn compilation(&self) -> &VerifiedWebCompilation { &self.compilation }
    /// Re-run the checked tool using the already-proposed stable IDs, still
    /// holding the project lock. No source changes or ID persistence occur.
    pub fn revalidate(&self,compiler:&NodeWebCompiler,control:&BuildControl)->Result<(),String>{
        if read_ids(&self.id_file)?!=self.previous_bytes{return Err("Persistent IDs changed before EV5 publication".into())}
        let mut request=self.request.clone();request.previous_ids=self.compilation.proposed_ids.clone();
        let raw=serde_json::to_vec(&request).map_err(|e|e.to_string())?;
        let checked=compiler.execute_request(&request.project_root,&raw,control)?;
        if checked.fingerprint!=self.compilation.fingerprint||checked.code!=self.compilation.code||checked.metadata_json!=self.compilation.metadata_json||checked.source_map!=self.compilation.source_map{
            return Err("EV5 compiler inputs changed before publication; previous output retained".into())
        }
        Ok(())
    }


    /// Reserve identities before later publication. This is intentionally not
    /// an all-or-nothing transaction with the eventual build output.
    /// Keep this pending object alive to hold the lock through publication.
    pub fn accept_ids(&mut self, control: &BuildControl) -> Result<(), String> {
        control.checkpoint()?;
        if read_ids(&self.id_file)? != self.previous_bytes {
            return Err("Persistent ID mapping changed before acceptance".into());
        }
        let mut bytes = serde_json::to_vec_pretty(&self.compilation.proposed_ids).map_err(|e| e.to_string())?;
        bytes.push(b'\n');
        if bytes.len() as u64 > MAX_JSON { return Err("Persistent IDs exceed size limit".into()); }
        if self.previous_bytes.as_deref() == Some(bytes.as_slice()) { return Ok(()); }
        let parent = self.id_file.parent().ok_or("Missing settings parent")?;
        let temp = parent.join(format!(".interface-ids-{}-{}.tmp", std::process::id(), NEXT_ID_WRITE.fetch_add(1, Ordering::Relaxed)));
        let mut file = OpenOptions::new().create_new(true).write(true).open(&temp)
            .map_err(|e| format!("Create ID staging file: {e}"))?;
        let written = file.write_all(&bytes).and_then(|_| file.sync_all());
        drop(file);
        let result = (|| -> Result<(), String> {
            written.map_err(|e| format!("Write staged IDs: {e}"))?;
            control.checkpoint()?;
            if read_ids(&self.id_file)? != self.previous_bytes {
                return Err("Persistent ID mapping changed before replacement".into());
            }
            fs::rename(&temp, &self.id_file).map_err(|e| format!("Replace persistent IDs: {e}"))?;
            Ok(())
        })();
        if result.is_err() { let _ = fs::remove_file(&temp); }
        result?;
        self.previous_bytes = Some(bytes);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fixture { run: RunDirectory, project: PathBuf, node: PathBuf }
    impl Fixture {
        fn new() -> Self {
            let run=RunDirectory::create().unwrap();
            let project=run.0.join("project");
            fs::create_dir_all(project.join("assets")).unwrap();
            fs::create_dir_all(project.join("types")).unwrap();
            fs::write(project.join("assets/main.ts"), "import {mark} from 'cc'; mark(); export interface I {}").unwrap();
            fs::write(project.join("types/cc.d.ts"), "declare module 'cc' { export function mark():void; export function registerInterfaces(map:Record<string,string[]>):void; export type ManagedFields=Record<string,unknown>; export interface ManagedClassBinding { classId:string; } export interface ExternalReferenceOptions { scope:string; } export class ManagedGraphCodec { constructor(bindings:readonly ManagedClassBinding[], external?:ExternalReferenceOptions); } }").unwrap();
            let node=PathBuf::from(std::env::var_os("COCOS_NODE_EXECUTABLE").expect("configured Node executable"));
            Self{run,project,node}
        }
        fn compiler(&self) -> NodeWebCompiler {
            NodeWebCompiler::new(self.node.clone(),Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/semantic-index/build-stage.cjs"),Duration::from_secs(60))
        }
        fn compile(&self, compiler:&NodeWebCompiler, control:&BuildControl) -> Result<PendingWebCompilation,String> {
            compiler.compile(&self.project,vec!["assets/main.ts".into()],WebCompileOptions{declarations:vec!["types/cc.d.ts".into()],defines:vec![],..Default::default()},control)
        }
        fn id_file(&self)->PathBuf { self.project.join("settings/interface-ids.json") }
        fn lock_file(&self)->PathBuf { self.project.join("settings/.semantic-generation.lock") }
    }

    #[test]
    #[ignore = "requires pinned Node host tools"]
    fn actual_web_compiler_id_acceptance() {
        let f=Fixture::new();let compiler=f.compiler();let control=BuildControl::default();
        let mut pending=f.compile(&compiler,&control).unwrap();
        assert!(f.lock_file().exists());assert!(!f.id_file().exists());
        assert!(f.compile(&compiler,&control).err().unwrap().contains("lock"));
        let ids=pending.compilation().proposed_ids.clone();
        assert!(ids.contains_key("assets/main.ts#I"));
        pending.accept_ids(&control).unwrap();
        assert!(f.lock_file().exists());
        assert_eq!(serde_json::from_slice::<BTreeMap<String,String>>(&fs::read(f.id_file()).unwrap()).unwrap(),ids);
        drop(pending);assert!(!f.lock_file().exists());
        let mut second=f.compile(&compiler,&control).unwrap();
        assert_eq!(second.compilation().proposed_ids,ids);
        second.accept_ids(&control).unwrap();drop(second);
        fs::write(f.project.join("assets/main.ts"), "import {mark} from 'cc'; mark(); export interface I {} export interface Next {}").unwrap();
        let mut third=f.compile(&compiler,&control).unwrap();
        assert_eq!(third.compilation().proposed_ids["assets/main.ts#I"],ids["assets/main.ts#I"]);
        assert!(third.compilation().proposed_ids.contains_key("assets/main.ts#Next"));
        third.accept_ids(&control).unwrap();drop(third);
        let accepted=fs::read(f.id_file()).unwrap();
        fs::write(f.project.join("assets/main.ts"), "const bad: number = 'wrong';").unwrap();
        assert!(f.compile(&compiler,&control).err().unwrap().contains("Web compiler failed"));
        assert_eq!(fs::read(f.id_file()).unwrap(),accepted);
        assert!(!f.lock_file().exists());
    }

    #[test]
    #[ignore = "requires pinned Node host tools"]
    fn actual_web_compiler_cancellation_and_timeout() {
        let f=Fixture::new();
        let slow=f.run.0.join("slow.cjs");
        fs::write(&slow,"setInterval(()=>{},1000);").unwrap();
        let compiler=NodeWebCompiler::new(f.node.clone(),slow.clone(),Duration::from_millis(100));
        assert!(f.compile(&compiler,&BuildControl::default()).err().unwrap().contains("timed out"));
        assert!(!f.lock_file().exists());assert!(!f.id_file().exists());
        let control=BuildControl::default();let canceller=control.clone();
        let compiler=NodeWebCompiler::new(f.node.clone(),slow,Duration::from_secs(10));
        let thread=std::thread::spawn(move||{std::thread::sleep(Duration::from_millis(200));canceller.cancel();});
        let error=f.compile(&compiler,&control).err().unwrap();
        thread.join().unwrap();
        assert!(error.contains("Build cancelled"));
        assert!(!f.lock_file().exists());assert!(!f.id_file().exists());
    }

    #[test]
    #[ignore = "requires pinned Node host tools"]
    fn actual_web_compiler_rejects_changed_ids_and_cancelled_acceptance() {
        let f=Fixture::new();let compiler=f.compiler();let control=BuildControl::default();
        let mut pending=f.compile(&compiler,&control).unwrap();
        fs::write(f.id_file(),b"{}").unwrap();
        assert!(pending.accept_ids(&control).unwrap_err().contains("changed"));
        assert_eq!(fs::read(f.id_file()).unwrap(),b"{}");
        drop(pending);
        let mut next=f.compile(&compiler,&control).unwrap();
        control.cancel();
        assert!(next.accept_ids(&control).unwrap_err().contains("cancelled"));
        assert_eq!(fs::read(f.id_file()).unwrap(),b"{}");
    }
}
