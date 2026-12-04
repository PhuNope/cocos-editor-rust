//! Experimental module-only Web target. Never writes or activates the legacy
//! Web/Browser Preview outputs. The engine host/scene loader is a separate gate.
use std::{
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use crate::application::build::{BuildControl, BuildStage};
use crate::infrastructure::{
    web_compilation::{VerifiedWebCompilation, WebCompileOptions},
    web_compiler::NodeWebCompiler,
};
use super::output::StagedOutput;

const OUTPUT_NAME: &str = "web-modules";
const OWNER_FILE: &str = ".cocos-module-output";
const OWNER: &[u8] = b"cocos-web-module-output-v1\n";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WebModuleOutputReport {
    pub out_dir: PathBuf,
    pub bundle: PathBuf,
    pub source_map: PathBuf,
    pub fingerprint: String,
    pub classes: usize,
    pub entries: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ArtifactReceipt {
    name: &'static str,
    bytes: usize,
    sha256: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OutputReceipt<'a> {
    version: u32,
    target: &'static str,
    format: &'static str,
    fingerprint: &'a str,
    runtime_activated: bool,
    bootstrap_export: &'static str,
    artifacts: Vec<ArtifactReceipt>,
}

fn require_owned_output(destination: &Path) -> Result<(), String> {
    match fs::symlink_metadata(destination) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        Ok(meta) if meta.file_type().is_dir() => {},
        _ => return Err("Invalid module output directory".into()),
    }
    let marker = destination.join(OWNER_FILE);
    let valid = (|| -> Result<bool, std::io::Error> {
        let meta = fs::symlink_metadata(&marker)?;
        if !meta.file_type().is_file() || meta.len() != OWNER.len() as u64 { return Ok(false); }
        let mut bytes = Vec::new();
        File::open(&marker)?.take(OWNER.len() as u64 + 1).read_to_end(&mut bytes)?;
        Ok(bytes == OWNER)
    })().unwrap_or(false);
    if !valid {
        return Err(format!("Refusing to replace unowned module output: {}", destination.display()));
    }
    Ok(())
}

fn write_new(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    let file = dir.join(name);
    OpenOptions::new().write(true).create_new(true).open(&file)
        .and_then(|mut f| f.write_all(bytes))
        .map_err(|e| format!("{}: {e}", file.display()))
}

fn json_bytes<T: Serialize>(value: &T) -> Result<Vec<u8>, String> {
    let mut bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    bytes.push(b'\n');
    Ok(bytes)
}

// The private stage receives only verified in-memory artifacts, never rereads
// the child stage. The ID file is project settings data, not a runtime artifact.
fn stage_artifacts(stage: &Path, result: &VerifiedWebCompilation, control: &BuildControl) -> Result<(), String> {
    let report = json_bytes(&result.report)?;
    let artifacts = [
        ("bundle.mjs", result.code.as_bytes()),
        ("bundle.mjs.map", result.source_map.as_bytes()),
        ("index.json", result.metadata_json.as_slice()),
        ("report.json", report.as_slice()),
    ];
    let mut receipts = Vec::with_capacity(artifacts.len());
    for (name, bytes) in artifacts {
        control.checkpoint()?;
        write_new(stage, name, bytes)?;
        receipts.push(ArtifactReceipt { name, bytes:bytes.len(), sha256:format!("{:x}", Sha256::digest(bytes)) });
    }
    control.checkpoint()?;
    let receipt = OutputReceipt { version:1,target:"web",format:"esm",fingerprint:&result.fingerprint,
        runtime_activated:false,bootstrap_export:"initializeGeneratedRuntime",artifacts:receipts };
    write_new(stage,"module-output.json",&json_bytes(&receipt)?)?;
    write_new(stage,OWNER_FILE,OWNER)?;
    Ok(())
}

/// Publish a module-only artifact at the fixed project build/web-modules path.
/// Requires a fresh job control. Acquire output lock before semantic lock, as
/// the existing FsBuilder does. IDs are reserved before the directory rename;
/// if publication fails afterwards, identities remain reserved intentionally.
pub fn publish_web_modules(project_root: &Path, compiler: &NodeWebCompiler,
                           entries: Vec<String>, options: WebCompileOptions,
                           control: &BuildControl) -> Result<WebModuleOutputReport, String> {
    control.checkpoint()?;
    if control.stage() != BuildStage::Queued { return Err("Module publication requires a fresh build control".into()); }
    let root = std::path::absolute(project_root).map_err(|e| e.to_string())?;
    if !root.is_dir() { return Err("Project root must be a directory".into()); }
    control.advance(BuildStage::Enumerating)?;
    let destination = root.join("build").join(OUTPUT_NAME);
    let transaction = StagedOutput::begin(&destination)?;
    require_owned_output(&destination)?;
    control.advance(BuildStage::SemanticPreflight)?;
    let mut pending = compiler.compile(&root, entries, options, control)?;
    control.advance(BuildStage::WritingArtifacts)?;
    let result = pending.compilation();
    stage_artifacts(transaction.stage(), result, control)?;
    let report = WebModuleOutputReport {
        out_dir:destination.clone(),bundle:destination.join("bundle.mjs"),
        source_map:destination.join("bundle.mjs.map"),fingerprint:result.fingerprint.clone(),
        classes:result.index.classes().count(),entries:result.report.entries.clone(),
    };
    // Linearize cancellation before the first committed mutation. The shared
    // project lock remains held until publication has completed or failed.
    control.advance(BuildStage::Publishing)?;
    pending.accept_ids(control)?;
    transaction.publish()?;
    drop(pending);
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::host_process::RunDirectory;
    use serde_json::{Value, json};
    use std::time::Duration;

    #[test]
    fn ownership_guard_rejects_unmarked_or_invalid_outputs() {
        let root = RunDirectory::create().unwrap();
        let dest = root.0.join(OUTPUT_NAME);
        assert!(require_owned_output(&dest).is_ok());
        fs::create_dir(&dest).unwrap();
        assert!(require_owned_output(&dest).is_err());
        fs::write(dest.join(OWNER_FILE), b"user data").unwrap();
        assert!(require_owned_output(&dest).is_err());
        fs::write(dest.join(OWNER_FILE), OWNER).unwrap();
        assert!(require_owned_output(&dest).is_ok());
    }

    #[test]
    fn unowned_output_and_pre_cancelled_job_preserve_existing_files() {
        let root = RunDirectory::create().unwrap();
        let dest = root.0.join("build").join(OUTPUT_NAME);
        fs::create_dir_all(&dest).unwrap();
        fs::write(dest.join("user.txt"), b"keep").unwrap();
        let compiler = NodeWebCompiler::new(PathBuf::new(),PathBuf::new(),Duration::from_secs(1));
        let invoke = |control: &BuildControl| publish_web_modules(&root.0,&compiler,
            vec!["assets/main.ts".into()],WebCompileOptions::default(),control);
        assert!(invoke(&BuildControl::default()).unwrap_err().contains("unowned"));
        let cancelled = BuildControl::default();cancelled.cancel();
        assert!(invoke(&cancelled).unwrap_err().contains("cancelled"));
        assert_eq!(fs::read(dest.join("user.txt")).unwrap(),b"keep");
        assert!(!root.0.join("build/.web-modules.publish").exists());
        assert!(!root.0.join("settings").exists());
    }

    #[test]
    #[ignore = "requires pinned Node host tools"]
    fn actual_web_module_publication() {
        let root = RunDirectory::create().unwrap();
        fs::create_dir_all(root.0.join("assets")).unwrap();
        fs::create_dir_all(root.0.join("types")).unwrap();
        let main = root.0.join("assets/main.ts");
        fs::write(&main, "import {mark} from 'cc'; mark(); export interface I {}").unwrap();
        fs::write(root.0.join("types/cc.d.ts"), "declare module 'cc' { export function mark():void; export function registerInterfaces(map:Record<string,string[]>):void; export type ManagedFields=Record<string,unknown>; export interface ManagedClassBinding { classId:string; } export interface ExternalReferenceOptions { scope:string; } export class ManagedGraphCodec { constructor(bindings:readonly ManagedClassBinding[], external?:ExternalReferenceOptions); } }").unwrap();
        let legacy=root.0.join("build/web");fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("index.html"),b"existing preview").unwrap();
        let node=PathBuf::from(std::env::var_os("COCOS_NODE_EXECUTABLE").expect("configured Node executable"));
        let compiler=NodeWebCompiler::new(node,Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/semantic-index/build-stage.cjs"),Duration::from_secs(60));
        let invoke=|control:&BuildControl| publish_web_modules(&root.0,&compiler,vec!["assets/main.ts".into()],
            WebCompileOptions{declarations:vec!["types/cc.d.ts".into()],defines:vec![]},control);
        let control=BuildControl::default();let first=invoke(&control).unwrap();
        assert_eq!(control.stage(),BuildStage::Publishing);assert!(!control.cancel());
        assert_eq!(first.out_dir,root.0.join("build/web-modules"));
        let receipt:Value=serde_json::from_slice(&fs::read(first.out_dir.join("module-output.json")).unwrap()).unwrap();
        assert_eq!(receipt["fingerprint"],json!(first.fingerprint));
        assert_eq!(receipt["runtimeActivated"],json!(false));
        assert_eq!(receipt["bootstrapExport"],json!("initializeGeneratedRuntime"));
        assert_eq!(receipt["artifacts"].as_array().unwrap().len(),4);
        for item in receipt["artifacts"].as_array().unwrap() {
            let bytes=fs::read(first.out_dir.join(item["name"].as_str().unwrap())).unwrap();
            assert_eq!(item["bytes"],json!(bytes.len()));
            assert_eq!(item["sha256"],json!(format!("{:x}",Sha256::digest(&bytes))));
        }
        assert!(!first.out_dir.join("ids.json").exists());
        let ids=root.0.join("settings/interface-ids.json");
        let prior_ids=fs::read(&ids).unwrap();let prior_bundle=fs::read(&first.bundle).unwrap();
        fs::write(&main, "const invalid: number = 'wrong';").unwrap();
        assert!(invoke(&BuildControl::default()).is_err());
        assert_eq!(fs::read(&first.bundle).unwrap(),prior_bundle);
        assert_eq!(fs::read(&ids).unwrap(),prior_ids);
        fs::write(&main, "import {mark} from 'cc'; mark(); export interface I {} export interface Next {}").unwrap();
        let second=invoke(&BuildControl::default()).unwrap();
        assert_ne!(second.fingerprint,first.fingerprint);
        let before:Value=serde_json::from_slice(&prior_ids).unwrap();
        let after:Value=serde_json::from_slice(&fs::read(&ids).unwrap()).unwrap();
        assert_eq!(before["assets/main.ts#I"],after["assets/main.ts#I"]);
        assert!(after["assets/main.ts#Next"].is_string());
        assert_eq!(fs::read(legacy.join("index.html")).unwrap(),b"existing preview");
        assert!(!root.0.join("build/.web-modules.publish").exists());
        assert!(!root.0.join("settings/.semantic-generation.lock").exists());
    }
}
