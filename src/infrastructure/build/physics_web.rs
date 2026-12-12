//! Opt-in export of a trusted local solver package for an external Web player.
//! No solver execution in Rust, no downloads, no preview activation.
use std::{fs::{self, OpenOptions}, io::{ErrorKind, Write}, path::Path};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use crate::application::build::{BuildControl, BuildOptions};
use crate::domain::physics::{CollisionMatrix,ConfiguredPhysicsBackend};
use crate::infrastructure::web_compilation::read_plain;

const FILES: [&str; 3] = ["cocos-box2d-wasm-host.mjs", "cocos-box2d-wasm-host.wasm", "LICENSE.box2d"];
const MAX_FILE: u64 = 32 * 1024 * 1024;
const MAX_MANIFEST: u64 = 64 * 1024;
const BOOTSTRAP: &str = include_str!("../../../data/templates/physics-player-bootstrap.mjs");

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Config {
    expected_manifest_sha256: String,
    capacity: u32,
    solver_substeps: u32,
    timeout_ms: Option<u32>,
    #[serde(default)]
    collision_matrix: Option<Value>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manifest {
    version: u32,
    backend: String,
    solver_version: String,
    abi_version: u32,
    target: String,
    toolchain: String,
    source_commit: String,
    source_inventory_sha256: String,
    initial_memory_bytes: u32,
    maximum_memory_bytes: u32,
    files: Vec<FileRecord>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileRecord { path: String, bytes: u64, sha256: String }

fn hex(value: &str, len: usize) -> bool {
    value.len() == len && value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
fn version(value: &str) -> bool {
    let parts: Vec<_> = value.split('.').collect();
    parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}
fn sha(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }
fn plain_dir(path: &Path) -> Result<(), String> {
    if !fs::symlink_metadata(path).map_err(|e| format!("{}: {e}", path.display()))?.file_type().is_dir() {
        return Err(format!("Expected plain physics directory: {}", path.display()));
    }
    Ok(())
}
fn write_new(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    OpenOptions::new().write(true).create_new(true).open(dir.join(name))
        .and_then(|mut f| f.write_all(bytes)).map_err(|e| format!("Physics export {name}: {e}"))
}

fn read_config_bytes(root:&Path)->Result<Option<Vec<u8>>,String> {
    let settings = root.join("settings");
    match fs::symlink_metadata(&settings) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
        Ok(meta) if !meta.file_type().is_dir() => {
            // Do not alter existing projects with no opt-in file.
            if !settings.join("physics-web.json").exists() { return Ok(None); }
            return Err("Expected plain settings directory for physics export".into());
        }
        Ok(_) => {}
    }
    let path = settings.join("physics-web.json");
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
        Ok(_) => {}
    }
    read_plain(&path, MAX_MANIFEST).map(Some)
}

fn parse_config(bytes: &[u8]) -> Result<Config, String> {
    let config: Config = serde_json::from_slice(bytes)
        .map_err(|e| format!("Invalid physics-web settings: {e}"))?;
    if !hex(&config.expected_manifest_sha256, 64) || !(1..=65536).contains(&config.capacity)
        || !(1..=16).contains(&config.solver_substeps) || config.timeout_ms.is_some_and(|n| !(1..=120000).contains(&n)) {
        return Err("Invalid physics-web settings digest or bounds".into());
    }
    config.matrix()?;
    Ok(config)
}

fn read_config(root: &Path) -> Result<Option<Config>, String> {
    read_config_bytes(root)?.map(|bytes| parse_config(&bytes)).transpose()
}
impl Config {
    fn matrix(&self)->Result<Option<CollisionMatrix>,String>{
        self.collision_matrix.as_ref().map(CollisionMatrix::parse).transpose()
    }

    fn runtime_settings(&self, collision_matrix: Option<&CollisionMatrix>) -> Value {
        let mut settings = json!({
            "backend2D": crate::domain::physics::BOX2D_WEB.id,
            "box2DWasm": {
                "baseUrl": "./physics/",
                "expectedManifestSha256": self.expected_manifest_sha256,
                "capacity": self.capacity,
                "solverSubsteps": self.solver_substeps,
                "timeoutMs": self.timeout_ms.unwrap_or(30000)
            }
        });
        if let Some(matrix)=collision_matrix {settings["collisionMatrix"]=matrix.engine_settings();}
        settings
    }
}

/// Configuration-only comparison input. Uses the same parser, normalization
/// and authored limits as staging; never reads or revalidates package bytes.
pub(super) fn current_authored_preview_settings(root: &Path) -> Result<(String, Value), String> {
    let config = read_config(root)?.ok_or("No explicit Physics Web backend configured")?;
    let matrix = config.matrix()?;
    normalize_authored_preview_settings(config.runtime_settings(matrix.as_ref()), matrix.is_some())
}

fn normalize_authored_preview_settings(mut expected: Value, explicit_matrix: bool) -> Result<(String, Value), String> {
    if !explicit_matrix { return Err("Authored preview requires an explicit collision matrix".into()); }
    let solver = expected["box2DWasm"].as_object_mut().ok_or("Missing solver settings")?;
    if !solver.get("capacity").and_then(Value::as_u64).is_some_and(|n| (1..=48).contains(&n))
        || !solver.get("timeoutMs").and_then(Value::as_u64).is_some_and(|n| (1..=30000).contains(&n)) {
        return Err("Authored preview solver capacity or timeout exceeds supported bounds".into());
    }
    let digest = solver.get("expectedManifestSha256").and_then(Value::as_str).ok_or("Missing manifest digest")?.to_owned();
    solver.remove("baseUrl");
    Ok((digest, expected))
}

/// Read only bounded configuration for authoring diagnostics, not package
/// admission. Build still verifies every package byte independently.
pub fn configured_physics_backend(root:&Path)->Result<Option<ConfiguredPhysicsBackend>,String> {
    read_config(root)?.map(|config|Ok(ConfiguredPhysicsBackend::box2d_web(config.matrix()?))).transpose()
}

/// Project-local persistence adapter for an existing opt-in configuration.
/// Never creates a backend selection or changes package trust/settings.
pub struct FsCollisionMatrixStore {
    pub root: std::path::PathBuf,
}

use crate::application::ports::{CollisionMatrixDocument, CollisionMatrixStore};
use std::sync::atomic::{AtomicU64, Ordering};
static NEXT_MATRIX_TEMP: AtomicU64 = AtomicU64::new(0);

struct MatrixTemp(std::path::PathBuf);
impl Drop for MatrixTemp {
    fn drop(&mut self) { let _ = fs::remove_file(&self.0); }
}

impl FsCollisionMatrixStore {
    fn bytes(&self) -> Result<Vec<u8>, String> {
        read_config_bytes(&self.root)?.ok_or("No explicit Physics Web backend configured".into())
    }
    fn document(bytes: &[u8]) -> Result<CollisionMatrixDocument, String> {
        Ok(CollisionMatrixDocument { revision: sha(bytes), matrix: parse_config(bytes)?.matrix()? })
    }
}

impl CollisionMatrixStore for FsCollisionMatrixStore {
    fn load(&self) -> Result<CollisionMatrixDocument, String> {
        Self::document(&self.bytes()?)
    }

    fn save(&self, document: &CollisionMatrixDocument) -> Result<CollisionMatrixDocument, String> {
        let settings = self.root.join("settings");
        plain_dir(&settings)?;
        // Serialize cooperating editor writers. An abandoned lock fails
        // closed; never remove another process's lock automatically.
        let lock_path = settings.join(".physics-web.edit.lock");
        let lock_file = OpenOptions::new().write(true).create_new(true).open(&lock_path)
            .map_err(|e| format!("Cannot acquire physics configuration edit lock: {e}"))?;
        let _lock = MatrixTemp(lock_path);
        drop(lock_file);
        let bytes = self.bytes()?;
        let current = Self::document(&bytes)?;
        if current.revision != document.revision {
            return Err("Physics configuration changed; discard draft and reload before saving".into());
        }
        if current.matrix == document.matrix { return Ok(current); }
        let mut value: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        let object = value.as_object_mut().ok_or("Invalid physics configuration object")?;
        match &document.matrix {
            Some(matrix) => { object.insert("collisionMatrix".into(), matrix.authored_settings()); }
            None => { object.remove("collisionMatrix"); }
        }
        let updated = serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?;
        if updated.len() as u64 > MAX_MANIFEST { return Err("Physics configuration exceeds size limit".into()); }
        let saved = Self::document(&updated)?;
        let path = settings.join("physics-web.json");
        let temp = settings.join(format!(".physics-web-{}-{}.tmp", std::process::id(),
            NEXT_MATRIX_TEMP.fetch_add(1, Ordering::Relaxed)));
        let mut output = OpenOptions::new().write(true).create_new(true).open(&temp).map_err(|e| e.to_string())?;
        let cleanup = MatrixTemp(temp);
        // Preserve permissions of the existing plain file. Recheck exact
        // bytes immediately before replace; non-cooperating writers are
        // not an OS-level compare-and-swap, so cannot be fully excluded.
        let meta = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
        if !meta.file_type().is_file() { return Err("Expected plain physics configuration file".into()); }
        let result = output.set_permissions(meta.permissions())
            .and_then(|_| output.write_all(&updated))
            .and_then(|_| output.sync_all());
        drop(output);
        result.map_err(|e| e.to_string())?;
        if self.bytes()? != bytes {
            return Err("Physics configuration changed during save; reload before saving".into());
        }
        fs::rename(&cleanup.0, &path).map_err(|e| format!("Cannot replace physics configuration: {e}"))?;
        Ok(saved)
    }
}

pub(super) struct PhysicsWebExport {
    manifest: Vec<u8>,
    files: Vec<(&'static str, Vec<u8>)>,
    settings: Value,
    pub(super) collision_matrix: Option<CollisionMatrix>,
}

impl PhysicsWebExport {
    /// Fixed project-local input paths; the user supplies the expected digest
    /// independently of package bytes. No symlink traversal in settings inputs.
    pub(super) fn prepare(root: &Path, opts: &BuildOptions, control: &BuildControl) -> Result<Option<Self>, String> {
        control.checkpoint()?;
        let Some(config)=read_config(root)? else {return Ok(None);};
        if opts.platform != "web" || opts.preview || !opts.native_scene {
            return Err("Physics Web export requires Web Build with native scene export; legacy preview cannot run this backend".into());
        }
        let settings=root.join("settings");
        let package = settings.join("physics-package");
        plain_dir(&package)?;
        let mut names = fs::read_dir(&package).map_err(|e| e.to_string())?
            .map(|e| e.map(|e| e.file_name())).collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
        names.sort();
        let mut expected: Vec<std::ffi::OsString> = FILES.iter().copied().chain(["manifest.json"]).map(Into::into).collect();
        expected.sort();
        if names != expected { return Err("Unexpected physics package inventory".into()); }
        let manifest = read_plain(&package.join("manifest.json"), MAX_MANIFEST)?;
        if sha(&manifest) != config.expected_manifest_sha256 { return Err("Physics manifest integrity mismatch".into()); }
        let parsed: Manifest = serde_json::from_slice(&manifest).map_err(|e| format!("Invalid physics manifest: {e}"))?;
        if parsed.version != 1 || parsed.backend != "box2d-v3" || parsed.abi_version != 1
            || parsed.target != "wasm32-scalar-single-thread" || parsed.initial_memory_bytes != 16777216
            || parsed.maximum_memory_bytes != 268435456 || !version(&parsed.solver_version)
            || !parsed.toolchain.strip_prefix("emscripten-").is_some_and(version)
            || !hex(&parsed.source_commit, 40) || !hex(&parsed.source_inventory_sha256, 64)
            || parsed.files.len() != FILES.len() {
            return Err("Incompatible physics manifest metadata".into());
        }
        let mut files = Vec::new();
        for (name, record) in FILES.into_iter().zip(&parsed.files) {
            control.checkpoint()?;
            if record.path != name || !(1..=MAX_FILE).contains(&record.bytes) || !hex(&record.sha256, 64) {
                return Err("Invalid physics package file record".into());
            }
            let bytes = read_plain(&package.join(name), record.bytes)?;
            if bytes.len() as u64 != record.bytes || sha(&bytes) != record.sha256 {
                return Err(format!("Physics file integrity mismatch: {name}"));
            }
            if name.ends_with(".wasm") && !bytes.starts_with(b"\0asm\x01\0\0\0") {
                return Err("Invalid WASM header".into());
            }
            files.push((name, bytes));
        }
        let collision_matrix=config.matrix()?;
        let settings = config.runtime_settings(collision_matrix.as_ref());
        Ok(Some(Self { manifest, files, settings, collision_matrix }))
    }

    /// The bounded authored fixture producer requires explicit collision
    /// matrix and stricter solver limits than ordinary Web export.
    pub(super) fn authored_preview_settings(&self) -> Result<(String, Value), String> {
        normalize_authored_preview_settings(self.settings.clone(), self.collision_matrix.is_some())
    }

    pub(super) fn stage(self, out: &Path, control: &BuildControl) -> Result<(), String> {
        let dir = out.join("physics");
        fs::create_dir(&dir).map_err(|e| e.to_string())?;
        write_new(&dir, "manifest.json", &self.manifest)?;
        for (name, bytes) in self.files {
            control.checkpoint()?;
            write_new(&dir, name, &bytes)?;
        }
        let settings = serde_json::to_vec_pretty(&json!({"physics":self.settings})).map_err(|e| e.to_string())?;
        write_new(out, "physics-settings.json", &settings)?;
        // Embed the verified configuration in generated trusted bootstrap;
        // no unauthenticated settings fetch at runtime.
        let embedded = serde_json::to_string(&self.settings).map_err(|e| e.to_string())?;
        let module = BOOTSTRAP.replace("/*__PHYSICS_SETTINGS__*/null", &embedded);
        write_new(out, "physics-player-bootstrap.mjs", module.as_bytes())?;
        Ok(())
    }
}

#[cfg(test)]
mod matrix_store_tests {
    use super::*;
    struct Root(std::path::PathBuf);
    impl Root {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("cocos-matrix-{}-{}", std::process::id(),
                NEXT_MATRIX_TEMP.fetch_add(1, Ordering::Relaxed)));
            fs::create_dir(&path).unwrap();
            fs::create_dir(path.join("settings")).unwrap();
            Self(path)
        }
        fn path(&self) -> std::path::PathBuf { self.0.join("settings/physics-web.json") }
        fn store(&self) -> FsCollisionMatrixStore { FsCollisionMatrixStore { root: self.0.clone() } }
    }
    impl Drop for Root { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
    fn config() -> Value {
        json!({"expectedManifestSha256":"a".repeat(64),"capacity":48,"solverSubsteps":4,"timeoutMs":1234})
    }
    fn write(root: &Root, value: &Value) { fs::write(root.path(), serde_json::to_vec(value).unwrap()).unwrap(); }

    #[test]
    fn authored_config_normalizes_equivalent_runtime_values_without_package_io() {
        let root = Root::new();
        let mut original = config();
        original["timeoutMs"] = json!(30000);
        original["collisionMatrix"] = json!({"0":1,"1":-2147483648i64,"2":0,"31":2});
        write(&root, &original);
        let baseline = current_authored_preview_settings(&root.0).unwrap();
        assert_eq!(baseline.0, "a".repeat(64));
        assert_eq!(baseline.1["box2DWasm"]["timeoutMs"], json!(30000));
        assert!(baseline.1["box2DWasm"].get("baseUrl").is_none());
        assert_eq!(baseline.1["collisionMatrix"]["1"], json!(2147483648u64));
        assert_eq!(baseline.1["collisionMatrix"].as_object().unwrap().len(), 32);
        let mut equivalent = original.clone();
        equivalent.as_object_mut().unwrap().remove("timeoutMs");
        equivalent["collisionMatrix"] = json!({"31":2,"1":2147483648u64,"0":1});
        fs::write(root.path(), serde_json::to_vec_pretty(&equivalent).unwrap()).unwrap();
        assert_eq!(current_authored_preview_settings(&root.0).unwrap(), baseline);
        for (key, value) in [("capacity", json!(32)), ("solverSubsteps", json!(8)),
            ("timeoutMs", json!(1000)), ("expectedManifestSha256", json!("b".repeat(64))),
            ("collisionMatrix", json!({"0":1,"1":0,"31":0}))] {
            let mut changed = original.clone();
            changed[key] = value;
            write(&root, &changed);
            assert_ne!(current_authored_preview_settings(&root.0).unwrap(), baseline, "{key}");
        }
        assert!(!root.0.join("settings/physics-package").exists());
    }

    #[test]
    fn authored_config_comparison_rejects_missing_invalid_and_unsupported_inputs() {
        let root = Root::new();
        assert!(current_authored_preview_settings(&root.0).is_err());
        let mut valid = config();
        valid["collisionMatrix"] = json!({"0":1});
        write(&root, &valid);
        assert!(current_authored_preview_settings(&root.0).is_ok());
        for (key, value) in [("capacity", json!(49)), ("solverSubsteps", json!(17)),
            ("timeoutMs", json!(30001)), ("expectedManifestSha256", json!("invalid")),
            ("collisionMatrix", json!({"0":2,"1":0})), ("collisionMatrix", Value::Null),
            ("unexpectedField", json!(true))] {
            let mut invalid = valid.clone();
            invalid[key] = value;
            write(&root, &invalid);
            assert!(current_authored_preview_settings(&root.0).is_err(), "{key}");
        }
        fs::write(root.path(), b"invalid JSON").unwrap();
        assert!(current_authored_preview_settings(&root.0).is_err());
        fs::write(root.path(), vec![b' '; MAX_MANIFEST as usize + 1]).unwrap();
        assert!(current_authored_preview_settings(&root.0).is_err());
        fs::remove_file(root.path()).unwrap();
        assert!(current_authored_preview_settings(&root.0).is_err());
    }

    #[test]
    fn matrix_save_preserves_other_fields_and_inheritance() {
        let root = Root::new();
        let original = config();
        write(&root, &original);
        let store = root.store();
        let mut draft = store.load().unwrap();
        let original_bytes = fs::read(root.path()).unwrap();
        assert!(draft.matrix.is_none());
        assert_eq!(store.save(&draft).unwrap().revision, draft.revision);
        assert_eq!(fs::read(root.path()).unwrap(), original_bytes);
        let mut matrix = CollisionMatrix::default_group_only();
        matrix.declare_group(31).unwrap();
        matrix.set_pair(0, 31, true).unwrap();
        draft.matrix = Some(matrix.clone());
        let mut saved = store.save(&draft).unwrap();
        assert_ne!(saved.revision, draft.revision);
        assert_eq!(saved.matrix, Some(matrix.clone()));
        let mut expected = original.clone();
        expected["collisionMatrix"] = matrix.authored_settings();
        assert_eq!(serde_json::from_slice::<Value>(&fs::read(root.path()).unwrap()).unwrap(), expected);
        assert_eq!(configured_physics_backend(&root.0).unwrap().unwrap().collision_matrix, Some(matrix));
        saved.matrix = None;
        store.save(&saved).unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&fs::read(root.path()).unwrap()).unwrap(), original);
        assert_eq!(fs::read_dir(root.0.join("settings")).unwrap().count(), 1);
    }

    #[test]
    fn matrix_save_rejects_stale_invalid_missing_or_locked_config() {
        let root = Root::new();
        let store = root.store();
        assert!(store.load().is_err());
        write(&root, &config());
        let mut draft = store.load().unwrap();
        draft.matrix = Some(CollisionMatrix::default_group_only());
        let mut changed = config(); changed["capacity"] = json!(64);
        write(&root, &changed);
        let bytes = fs::read(root.path()).unwrap();
        assert!(store.save(&draft).unwrap_err().contains("changed"));
        assert_eq!(fs::read(root.path()).unwrap(), bytes);
        let draft = store.load().unwrap();
        let lock = root.0.join("settings/.physics-web.edit.lock");
        fs::write(&lock, b"another writer").unwrap();
        assert!(store.save(&draft).unwrap_err().contains("lock"));
        assert!(lock.exists());
        fs::remove_file(lock).unwrap();
        fs::write(root.path(), b"invalid").unwrap();
        assert!(store.save(&draft).is_err());
        assert_eq!(fs::read(root.path()).unwrap(), b"invalid");
        fs::remove_file(root.path()).unwrap();
        assert!(store.save(&draft).is_err());
        assert!(!root.path().exists());
    }
}
