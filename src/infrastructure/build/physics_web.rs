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

fn read_config(root:&Path)->Result<Option<Config>,String> {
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
    let config: Config = serde_json::from_slice(&read_plain(&path, MAX_MANIFEST)?)
        .map_err(|e| format!("Invalid physics-web settings: {e}"))?;
    if !hex(&config.expected_manifest_sha256, 64) || !(1..=65536).contains(&config.capacity)
        || !(1..=16).contains(&config.solver_substeps) || config.timeout_ms.is_some_and(|n| !(1..=120000).contains(&n)) {
        return Err("Invalid physics-web settings digest or bounds".into());
    }
    config.matrix()?;
    Ok(Some(config))
}
impl Config {
    fn matrix(&self)->Result<Option<CollisionMatrix>,String>{
        self.collision_matrix.as_ref().map(CollisionMatrix::parse).transpose()
    }
}

/// Read only bounded configuration for authoring diagnostics, not package
/// admission. Build still verifies every package byte independently.
pub fn configured_physics_backend(root:&Path)->Result<Option<ConfiguredPhysicsBackend>,String> {
    read_config(root)?.map(|config|Ok(ConfiguredPhysicsBackend::box2d_web(config.matrix()?))).transpose()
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
        let mut settings = json!({
            "backend2D": crate::domain::physics::BOX2D_WEB.id,
            "box2DWasm": {
                "baseUrl": "./physics/",
                "expectedManifestSha256": config.expected_manifest_sha256,
                "capacity": config.capacity,
                "solverSubsteps": config.solver_substeps,
                "timeoutMs": config.timeout_ms.unwrap_or(30000)
            }
        });
        if let Some(matrix)=&collision_matrix {settings["collisionMatrix"]=matrix.engine_settings();}
        Ok(Some(Self { manifest, files, settings, collision_matrix }))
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
