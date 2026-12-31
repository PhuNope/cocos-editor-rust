//! Consumer of the trusted staged Web compiler protocol. No process launch,
//! project mutation or publication: the host owns those operations.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use crate::application::semantic_generation::valid_fingerprint;
use crate::domain::semantic::{SemanticDocument, SemanticIndex};

fn is_false(v:&bool)->bool{!*v}

const MAX_JSON: u64 = 8 * 1024 * 1024;
const MAX_BUNDLE: u64 = 32 * 1024 * 1024;
const ARTIFACTS: [&str; 5] = ["bundle.mjs", "bundle.mjs.map", "index.json", "ids.json", "report.json"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WebCompileRequest {
    pub version: u32,
    pub target: String,
    pub project_root: PathBuf,
    pub entries: Vec<String>,
    pub previous_ids: BTreeMap<String, String>,
    pub options: WebCompileOptions,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WebCompileOptions {
    #[serde(default)]
    pub declarations: Vec<String>,
    #[serde(default)]
    pub defines: Vec<String>,
    #[serde(default,rename="nativeEvents",skip_serializing_if="is_false")]
    pub native_events: bool,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub discovery: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manifest {
    version: u32,
    target: String,
    request_sha256: String,
    fingerprint: String,
    artifacts: Vec<Artifact>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Artifact {
    name: String,
    bytes: u64,
    sha256: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WebCompileReport {
    pub version: u32,
    pub target: String,
    pub format: String,
    pub esbuild: String,
    pub toolchain: super::semantic_generator::toolchain_receipt::ToolchainReceipt,
    pub entries: Vec<String>,
    pub graph: serde_json::Value,
    pub typecheck: serde_json::Value,
    pub preparation: serde_json::Value,
    pub lowering: serde_json::Value,
    pub external_imports: Vec<String>,
    #[serde(default,skip_serializing_if="is_false")]
    pub native_events: bool,
    #[serde(default,skip_serializing_if="is_false")]
    pub optimized: bool,
}

/// Verified in-memory bytes; do not reopen staged paths for publication.
#[derive(Debug)]
pub struct VerifiedWebCompilation {
    pub code: String,
    pub source_map: String,
    pub index: SemanticIndex,
    pub metadata_json: Vec<u8>,
    pub proposed_ids: BTreeMap<String, String>,
    pub report: WebCompileReport,
    pub fingerprint: String,
}

fn sha256(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

fn parse<T: serde::de::DeserializeOwned>(bytes: &[u8], label: &str) -> Result<T, String> {
    serde_json::from_slice(bytes).map_err(|e| format!("{label}: {e}"))
}

pub(super) fn read_plain(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let meta = fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if !meta.file_type().is_file() || meta.len() > limit {
        return Err(format!("Invalid or oversized artifact: {}", path.display()));
    }
    let mut bytes = Vec::new();
    File::open(path).and_then(|f| f.take(limit + 1).read_to_end(&mut bytes))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    if bytes.len() as u64 > limit { return Err("Artifact exceeds size limit".into()); }
    Ok(bytes)
}

fn valid_asset_entry(value: &str) -> bool {
    value.starts_with("assets/") && value.ends_with(".ts") && !value.ends_with(".d.ts")
        && !value.contains(['\\', ':']) && !value.chars().any(char::is_control)
        && value.split('/').all(|part| !matches!(part, "" | "." | ".." | "node_modules") && !part.eq_ignore_ascii_case("editor"))
}

pub(super) fn validate_request(request: &WebCompileRequest) -> Result<(), String> {
    let valid_list = |values: &[String]| values.len() <= 256 && values.iter().all(|s| !s.is_empty());
    if request.version != 1 || request.target != "web" || !request.project_root.is_absolute()
        || (request.entries.is_empty()&&(!request.options.native_events||request.options.discovery.is_empty())) || request.entries.len() > 2048
        || !request.entries.iter().all(|entry| valid_asset_entry(entry))
        || !valid_list(&request.options.declarations) || !valid_list(&request.options.defines)
        || request.options.discovery.len()>2048||request.options.discovery.iter().any(|s|!valid_asset_entry(s))
        || (!request.options.native_events&&!request.options.discovery.is_empty()) {
        return Err("Invalid Web compile request v1".into());
    }
    Ok(())
}

/// Call only after a successful trusted child exit. Request bytes must be the
/// exact immutable bytes sent to the child. Stage must be private to the host.
pub fn verify_web_compilation(stage: &Path, request_bytes: &[u8]) -> Result<VerifiedWebCompilation, String> {
    if request_bytes.len() as u64 > MAX_JSON { return Err("Request exceeds size limit".into()); }
    let request: WebCompileRequest = parse(request_bytes, "request")?;
    validate_request(&request)?;
    if !fs::symlink_metadata(stage).map_err(|e| e.to_string())?.file_type().is_dir() {
        return Err("Expected plain compilation stage directory".into());
    }
    let manifest: Manifest = parse(&read_plain(&stage.join("manifest.json"), MAX_JSON)?, "manifest")?;
    if manifest.version != 1 || manifest.target != "web" || !valid_fingerprint(&manifest.fingerprint)
        || manifest.request_sha256 != sha256(request_bytes) || manifest.artifacts.len() != ARTIFACTS.len() {
        return Err("Invalid compilation manifest or request hash".into());
    }
    let mut expected: BTreeSet<&str> = ARTIFACTS.into_iter().collect();
    expected.insert("manifest.json");
    let actual = fs::read_dir(stage).map_err(|e| e.to_string())?
        .map(|entry| entry.map_err(|e| e.to_string()).and_then(|entry|
            entry.file_name().into_string().map_err(|_| "Non-UTF-8 stage entry".to_owned())))
        .collect::<Result<BTreeSet<String>, String>>()?;
    if !actual.iter().map(String::as_str).eq(expected.iter().copied()) {
        return Err("Unexpected or missing stage files".into());
    }
    let mut contents = BTreeMap::new();
    let mut bundle_bytes = 0u64;
    for item in manifest.artifacts {
        if !ARTIFACTS.contains(&item.name.as_str()) || contents.contains_key(&item.name)
            || !valid_fingerprint(&item.sha256) {
            return Err("Invalid or duplicate manifest artifact".into());
        }
        let limit = if matches!(item.name.as_str(), "bundle.mjs" | "bundle.mjs.map") {
            bundle_bytes = bundle_bytes.checked_add(item.bytes).ok_or("Bundle size overflow")?;
            if bundle_bytes > MAX_BUNDLE { return Err("Bundle exceeds combined size limit".into()); }
            MAX_BUNDLE
        } else { MAX_JSON };
        if item.bytes > limit { return Err("Artifact exceeds declared size limit".into()); }
        let bytes = read_plain(&stage.join(&item.name), item.bytes)?;
        if bytes.len() as u64 != item.bytes || sha256(&bytes) != item.sha256 {
            return Err(format!("Artifact size or SHA-256 mismatch: {}", item.name));
        }
        contents.insert(item.name, bytes);
    }
    let mut take = |name: &str| contents.remove(name).ok_or_else(|| format!("Missing artifact: {name}"));
    let metadata_json = take("index.json")?;
    let doc: SemanticDocument = parse(&metadata_json, "index")?;
    let proposed_ids: BTreeMap<String, String> = parse(&take("ids.json")?, "ids")?;
    if !doc.binding_ready || doc.ids != proposed_ids ||
        request.previous_ids.iter().any(|(key, id)| proposed_ids.get(key) != Some(id)) {
        return Err("Invalid binding metadata or changed persistent IDs".into());
    }
    let index = SemanticIndex::try_from(doc)?;
    let report: WebCompileReport = parse(&take("report.json")?, "report")?;
    report.toolchain.validate(true)?;
    if report.version != 1 || report.target != "web" || report.format != "esm" || report.esbuild != "0.25.12"
        || (!request.options.native_events&&report.entries.is_empty()) || report.entries.iter().any(|entry| !valid_asset_entry(entry))
        || report.native_events!=request.options.native_events
        || report.optimized!=(request.options.native_events&&!request.options.defines.iter().any(|d|d=="DEBUG"))
        || (request.options.native_events&&(index.event_catalog().is_none()||request.entries.iter().any(|e|!report.entries.contains(e))))
        || report.external_imports.as_slice() != ["cc"]
        || report.graph["target"].as_str() != Some("web")
        || report.typecheck["profile"].as_str() != Some("web-strict-v1")
        || report.preparation["profile"].as_str() != Some("web-conditional-v1")
        || !report.lowering.is_object() {
        return Err("Invalid Web compilation report".into());
    }
    let code = String::from_utf8(take("bundle.mjs")?).map_err(|e| e.to_string())?;
    let source_map = String::from_utf8(take("bundle.mjs.map")?).map_err(|e| e.to_string())?;
    super::source_map::validate(&source_map,&code,&report.graph)?;
    Ok(VerifiedWebCompilation { code, source_map, index, metadata_json, proposed_ids, report, fingerprint: manifest.fingerprint })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    const A: &str = "if_11111111-1111-4111-8111-111111111111";
    const B: &str = "if_22222222-2222-4222-8222-222222222222";
    struct Fixture { root: PathBuf, request: Vec<u8> }
    impl Drop for Fixture { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.root); } }
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("cocos-web-verify-{}-{}-{}", std::process::id(),
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed)));
            fs::create_dir_all(root.join("stage")).unwrap();
            let request = serde_json::to_vec(&json!({"version":1,"target":"web","projectRoot":root.join("project"),
                "entries":["assets/main.ts"],"previousIds":{"assets/main.ts#I":A},"options":{}})).unwrap();
            let f = Self {root,request};
            f.write("bundle.mjs", b"export {};");
            f.write("bundle.mjs.map", br#"{"version":3,"sources":[],"names":[],"mappings":""}"#);
            f.write("index.json", &serde_json::to_vec(&json!({"version":3,"typescript":"5.8.3","bindingReady":true,
                "ids":{"assets/main.ts#I":A},"interfaces":[{"id":A,"key":"assets/main.ts#I","name":"I"}],
                "classes":[],"warnings":[]})).unwrap());
            f.write("ids.json", &serde_json::to_vec(&json!({"assets/main.ts#I":A})).unwrap());
            f.write("report.json", &serde_json::to_vec(&json!({"version":1,"target":"web","format":"esm","esbuild":"0.25.12",
                "toolchain":super::super::semantic_generator::toolchain_receipt::ToolchainReceipt::fixture(true),"entries":["assets/main.ts"],"graph":{"target":"web"},"typecheck":{"profile":"web-strict-v1"},
                "preparation":{"profile":"web-conditional-v1"},"lowering":{},"externalImports":["cc"]})).unwrap());
            f.manifest();
            f
        }
        fn stage(&self) -> PathBuf { self.root.join("stage") }
        fn write(&self,name:&str,bytes:&[u8]) { fs::write(self.stage().join(name),bytes).unwrap(); }
        fn manifest(&self) {
            let artifacts: Vec<_> = ARTIFACTS.iter().map(|name| {
                let data = fs::read(self.stage().join(name)).unwrap();
                json!({"name":name,"bytes":data.len(),"sha256":sha256(&data)})
            }).collect();
            self.write("manifest.json", &serde_json::to_vec(&json!({"version":1,"target":"web",
                "requestSha256":sha256(&self.request),"fingerprint":"a".repeat(64),"artifacts":artifacts})).unwrap());
        }
        fn verify(&self) -> Result<VerifiedWebCompilation,String> { verify_web_compilation(&self.stage(),&self.request) }
    }

    #[test]
    fn verifies_bytes_and_typed_index_without_writing_project() {
        let f = Fixture::new();
        let result = f.verify().unwrap();
        assert_eq!(result.code,"export {};");
        assert!(result.index.binding_ready());
        assert_eq!(result.proposed_ids["assets/main.ts#I"],A);
        assert!(!f.root.join("project").exists());
        assert_eq!(sha256(b"abc"),"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }

    #[test]
    fn rejects_tampered_artifact_request_and_unexpected_files() {
        let f = Fixture::new();
        f.write("bundle.mjs",b"export 1;");
        assert!(f.verify().is_err());
        f.write("bundle.mjs",b"export {};");
        let mut changed = f.request.clone();changed.push(b' ');
        assert!(verify_web_compilation(&f.stage(),&changed).is_err());
        f.write("unexpected",b"x");
        assert!(f.verify().is_err());
        fs::remove_file(f.stage().join("unexpected")).unwrap();
        fs::remove_file(f.stage().join("manifest.json")).unwrap();
        assert!(f.verify().is_err());
    }

    #[test]
    fn rejects_changed_ids_even_with_valid_hashes_and_bad_report() {
        let f = Fixture::new();
        f.write("ids.json",&serde_json::to_vec(&json!({"assets/main.ts#I":B})).unwrap());
        f.manifest();assert!(f.verify().is_err());
        let mut doc: serde_json::Value = serde_json::from_slice(&fs::read(f.stage().join("index.json")).unwrap()).unwrap();
        doc["ids"]["assets/main.ts#I"]=json!(B);doc["interfaces"][0]["id"]=json!(B);
        f.write("index.json",&serde_json::to_vec(&doc).unwrap());
        f.manifest();assert!(f.verify().is_err());
        let f=Fixture::new();f.write("report.json",b"{}");f.manifest();assert!(f.verify().is_err());
    }

    #[test]
    #[ignore = "requires pinned Node host tools"]
    fn actual_node_stage_consumer() {
        let f = Fixture::new();
        let project = f.root.join("project");
        fs::create_dir_all(project.join("assets")).unwrap();
        fs::create_dir_all(project.join("types")).unwrap();
        fs::write(project.join("assets/main.ts"), "import {mark} from 'cc'; mark(); export interface I {}").unwrap();
        fs::write(project.join("types/cc.d.ts"), "declare module 'cc' { export function mark():void; export function registerInterfaces(map:Record<string,string[]>):void; export type ManagedFields=Record<string,unknown>; export interface ManagedClassBinding { classId:string; } export interface ExternalReferenceOptions { scope:string; } export class ManagedGraphCodec { constructor(bindings:readonly ManagedClassBinding[], external?:ExternalReferenceOptions); } }").unwrap();
        let request = WebCompileRequest { version:1,target:"web".into(),project_root:project,
            entries:vec!["assets/main.ts".into()],previous_ids:BTreeMap::from([("assets/main.ts#I".into(),A.into())]),
            options:WebCompileOptions {declarations:vec!["types/cc.d.ts".into()],defines:vec![],..Default::default()} };
        let raw=serde_json::to_vec(&request).unwrap();
        let request_file=f.root.join("request.json");fs::write(&request_file,&raw).unwrap();
        let stage=f.root.join("actual");fs::create_dir(&stage).unwrap();
        let node=std::env::var_os("COCOS_NODE_EXECUTABLE").expect("configured Node executable");
        let tool=Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/semantic-index/build-stage.cjs");
        let output=std::process::Command::new(node).arg(tool).arg(request_file).arg(&stage)
            .env_remove("NODE_OPTIONS").env_remove("NODE_PATH").output().unwrap();
        assert!(output.status.success(),"{}",String::from_utf8_lossy(&output.stderr));
        let result=verify_web_compilation(&stage,&raw).unwrap();
        assert_eq!(result.proposed_ids["assets/main.ts#I"],A);
        assert!(result.index.interface(A).is_some());
        assert!(result.code.contains("initializeGeneratedRuntime"));
    }
}
