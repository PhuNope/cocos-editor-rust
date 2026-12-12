//! Immutable, caller-staged trusted assets for an isolated debug preview.
//! HTTP serving never performs filesystem lookup, path normalization,
//! redirects or credential routing. Staged files are loaded before binding.
use std::{collections::{BTreeMap, BTreeSet}, fs::{self, File}, io::{self, Read}, net::{Ipv4Addr, SocketAddr}, path::Path};
use super::physics_debug_http::BrowserDebugRequest;

pub const MAX_PREVIEW_ASSET_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_PREVIEW_TOTAL_BYTES: usize = 128 * 1024 * 1024;
pub const MAX_PREVIEW_ASSETS: usize = 4096;
const MAX_INVENTORY_BYTES: usize = 3 * 1024 * 1024;
const MAX_RECEIPT_BYTES: usize = 4 * 1024 * 1024;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct StagedInventory {
    version: u32,
    files: Vec<String>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewReceipt {
    version: u32,
    kind: String,
    inventory_sha256: String,
    assets: Vec<ReceiptAsset>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct ReceiptAsset {
    path: String,
    sha256: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewAssetKind { Html, JavaScript, Json, Wasm, Css, Png, Jpeg, Binary }

impl PreviewAssetKind {
    pub(super) fn mime(self) -> &'static str {
        match self {
            Self::Html => "text/html; charset=utf-8",
            Self::JavaScript => "text/javascript; charset=utf-8",
            Self::Json => "application/json",
            Self::Wasm => "application/wasm",
            Self::Css => "text/css; charset=utf-8",
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::Binary => "application/octet-stream",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PreviewAssetError { InvalidPath, DuplicatePath, Budget, MissingPage, InvalidStagedFile, InvalidInventory, InvalidReceipt, ReceiptMismatch, AuthoredSceneMismatch, AuthoredSettingsMismatch, Io(io::ErrorKind) }

impl From<io::Error> for PreviewAssetError {
    fn from(error: io::Error) -> Self { Self::Io(error.kind()) }
}

pub(super) struct PreviewAsset {
    pub(super) kind: PreviewAssetKind,
    pub(super) bytes: Vec<u8>,
}

/// Explicit producer/consumer mode; never derive it from untrusted metadata.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AuthoredPreviewMode {
    #[default]
    Finite,
    Continuous,
    Playback,
}

impl AuthoredPreviewMode {
    fn receipt_kind(self) -> &'static str {
        match self {
            Self::Finite => "physics-debug-2d-authored-native",
            Self::Continuous => "physics-debug-2d-authored-continuous",
            Self::Playback => "physics-debug-2d-authored-playback",
        }
    }
}

/// Immutable provenance of independently compared staged inputs, not a
/// runtime self-report, signature, or evidence of live solver internals.
/// No project paths, credentials, or raw asset bytes are retained here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewSettingsProvenance {
    mode: AuthoredPreviewMode,
    scene_sha256: String,
    config_sha256: String,
    solver_manifest_sha256: String,
    physics: serde_json::Value,
}

impl PreviewSettingsProvenance {
    pub fn mode(&self) -> AuthoredPreviewMode { self.mode }
    pub fn scene_sha256(&self) -> &str { &self.scene_sha256 }
    pub fn config_sha256(&self) -> &str { &self.config_sha256 }
    pub fn solver_manifest_sha256(&self) -> &str { &self.solver_manifest_sha256 }
    pub fn physics(&self) -> &serde_json::Value { &self.physics }
}

/// Capability proof created only by the verified authored receipt + settings
/// path. Raw assets or an untrusted config cannot enable the control server.
pub(super) struct VerifiedPlaybackAssets(PreviewAssets);

impl VerifiedPlaybackAssets {
    pub(super) fn into_assets(self) -> PreviewAssets { self.0 }
    pub(super) fn settings_provenance(&self) -> Option<&PreviewSettingsProvenance> {
        self.0.settings_provenance()
    }
}

#[derive(Default)]
pub struct PreviewAssets {
    entries: BTreeMap<String, PreviewAsset>,
    total: usize,
    settings_provenance: Option<PreviewSettingsProvenance>,
}

impl PreviewAssets {
    /// Load the Engine producer's v1 inventory and snapshot its assets.
    /// The inventory is metadata, not a signature or a served asset.
    pub fn from_compiled_preview(output: &Path) -> Result<Self, PreviewAssetError> {
        let (inventory, _) = load_inventory(output)?;
        let names: Vec<_> = inventory.files.iter().map(String::as_str).collect();
        Self::from_staged_directory(&output.join("assets"), &names)
    }

    /// Dedicated fixture-producer handoff. Verify the receipt against the
    /// exact inventory and immutable asset bytes, before binding/launch.
    /// This is consistency checking, NOT a signature or scene identity.
    pub fn from_receipted_preview(output: &Path) -> Result<Self, PreviewAssetError> {
        Self::load_receipt(output, "physics-debug-2d-fixture")
    }

    /// Independently compare the exact native scene bytes regenerated
    /// from the retained local snapshot with the immutable served buffer.
    pub fn from_authored_preview(output: &Path, binding: &super::physics_debug_authored_binding::AuthoredPreviewBinding)
        -> Result<Self, PreviewAssetError>
    {
        Self::from_authored_preview_mode(output, binding, AuthoredPreviewMode::Finite)
    }

    pub(super) fn from_authored_preview_mode(output: &Path,
        binding: &super::physics_debug_authored_binding::AuthoredPreviewBinding,
        mode: AuthoredPreviewMode) -> Result<Self, PreviewAssetError>
    {
        let assets = Self::load_receipt(output, mode.receipt_kind())?;
        let nonempty_module = |route: &str| assets.entries.get(route).is_some_and(|asset|
            asset.kind == PreviewAssetKind::JavaScript && !asset.bytes.is_empty());
        if mode != AuthoredPreviewMode::Finite && !nonempty_module("/preview-clock.mjs") {
            return Err(PreviewAssetError::InvalidReceipt);
        }
        if mode == AuthoredPreviewMode::Playback && (!nonempty_module("/playback-peer.mjs")
            || !assets.entries.contains_key("/config.json")) {
            return Err(PreviewAssetError::InvalidReceipt);
        }
        let scene = assets.entries.get("/authored.scene").ok_or(PreviewAssetError::AuthoredSceneMismatch)?;
        if scene.bytes.as_slice() != binding.native_scene() {
            return Err(PreviewAssetError::AuthoredSceneMismatch);
        }
        Ok(assets)
    }

    pub(super) fn from_verified_playback(output: &Path,
        binding: &super::physics_debug_authored_binding::AuthoredPreviewBinding,
        expected: &serde_json::Value, manifest_digest: &str) -> Result<VerifiedPlaybackAssets, PreviewAssetError>
    {
        Ok(VerifiedPlaybackAssets(Self::from_verified_authored_settings(
            output, binding, expected, manifest_digest, AuthoredPreviewMode::Playback)?))
    }

    pub(super) fn from_verified_authored_settings(output: &Path,
        binding: &super::physics_debug_authored_binding::AuthoredPreviewBinding,
        expected: &serde_json::Value, manifest_digest: &str, mode: AuthoredPreviewMode)
        -> Result<Self, PreviewAssetError>
    {
        let mut assets = Self::from_authored_preview_mode(output, binding, mode)?;
        assets.verify_authored_settings(expected, manifest_digest, mode)?;
        // All three immutable buffers are checked by the preceding receipt,
        // independent scene comparison and settings/manifest validation.
        assets.settings_provenance = Some(PreviewSettingsProvenance {
            mode,
            scene_sha256: digest(binding.native_scene()),
            config_sha256: digest(&assets.entries["/config.json"].bytes),
            solver_manifest_sha256: manifest_digest.to_owned(),
            physics: expected.clone(),
        });
        Ok(assets)
    }

    pub(super) fn settings_provenance(&self) -> Option<&PreviewSettingsProvenance> {
        self.settings_provenance.as_ref()
    }

    /// For the owned build path, bind normalized runtime settings and
    /// solver manifest to the independently verified project inputs.
    pub(super) fn verify_authored_settings(&self, expected: &serde_json::Value, manifest_digest: &str,
        mode: AuthoredPreviewMode) -> Result<(), PreviewAssetError>
    {
        let config = self.entries.get("/config.json").ok_or(PreviewAssetError::AuthoredSettingsMismatch)?;
        if config.bytes.len() > 65536 { return Err(PreviewAssetError::Budget); }
        let value: serde_json::Value = serde_json::from_slice(&config.bytes)
            .map_err(|_| PreviewAssetError::AuthoredSettingsMismatch)?;
        let valid_mode = match mode {
            AuthoredPreviewMode::Finite => value.as_object().is_some_and(|obj| obj.len() == 2)
                && value.get("mode").is_none(),
            AuthoredPreviewMode::Continuous => value.as_object().is_some_and(|obj| obj.len() == 3)
                && value.get("mode").and_then(serde_json::Value::as_str) == Some("continuous"),
            AuthoredPreviewMode::Playback => value.as_object().is_some_and(|obj| obj.len() == 3)
                && value.get("mode").and_then(serde_json::Value::as_str) == Some("continuous-playback"),
        };
        if !valid_mode
            || value.get("entry").and_then(serde_json::Value::as_str).is_none()
            || value.get("physics") != Some(expected) {
            return Err(PreviewAssetError::AuthoredSettingsMismatch);
        }
        let manifest = self.entries.get("/solver/manifest.json").ok_or(PreviewAssetError::AuthoredSettingsMismatch)?;
        if digest(&manifest.bytes) != manifest_digest {
            return Err(PreviewAssetError::AuthoredSettingsMismatch);
        }
        Ok(())
    }

    fn load_receipt(output: &Path, expected_kind: &str) -> Result<Self, PreviewAssetError> {
        let (inventory, raw) = load_inventory(output)?;
        let raw_receipt = read_metadata_file(&output.join("receipt.json"), MAX_RECEIPT_BYTES)?;
        let receipt: PreviewReceipt = serde_json::from_slice(&raw_receipt)
            .map_err(|_| PreviewAssetError::InvalidReceipt)?;
        if receipt.version != 1 || receipt.kind != expected_kind
            || !valid_digest(&receipt.inventory_sha256) || receipt.assets.len() > MAX_PREVIEW_ASSETS {
            return Err(PreviewAssetError::InvalidReceipt);
        }
        if digest(&raw) != receipt.inventory_sha256 {
            return Err(PreviewAssetError::ReceiptMismatch);
        }
        let mut expected = BTreeMap::new();
        for asset in &receipt.assets {
            if asset.path.is_empty() || asset.path.starts_with('/') || !valid_path(&format!("/{}", asset.path))
                || !valid_digest(&asset.sha256) || expected.insert(asset.path.as_str(), asset.sha256.as_str()).is_some() {
                return Err(PreviewAssetError::InvalidReceipt);
            }
        }
        let names: Vec<_> = inventory.files.iter().map(String::as_str).collect();
        if expected.len() != names.len() || names.iter().any(|name| !expected.contains_key(name)) {
            return Err(PreviewAssetError::ReceiptMismatch);
        }
        let assets = Self::from_staged_directory(&output.join("assets"), &names)?;
        if expected_kind != AuthoredPreviewMode::Playback.receipt_kind()
            && assets.entries.contains_key("/playback-peer.mjs") {
            return Err(PreviewAssetError::InvalidReceipt);
        }
        for name in names {
            let route = if name == "index.html" { "/".to_owned() } else { format!("/{name}") };
            let actual = assets.entries.get(&route).ok_or(PreviewAssetError::ReceiptMismatch)?;
            if digest(&actual.bytes) != expected[name] {
                return Err(PreviewAssetError::ReceiptMismatch);
            }
        }
        Ok(assets)
    }

    /// Snapshot an explicit inventory from a trusted, completed staging
    /// directory before opening the HTTP listener. The producer owns trust,
    /// integrity verification and exclusion of secrets; this is not a
    /// verifier or a sandbox against concurrent filesystem mutation.
    /// Relative file names only; index.html is served exclusively at "/".
    pub fn from_staged_directory(root: &Path, files: &[&str]) -> Result<Self, PreviewAssetError> {
        if files.len() > MAX_PREVIEW_ASSETS { return Err(PreviewAssetError::Budget); }
        let mut seen = BTreeSet::new();
        for &name in files {
            if name.is_empty() || name.starts_with('/') || !valid_path(&format!("/{name}")) {
                return Err(PreviewAssetError::InvalidPath);
            }
            if !seen.insert(name) { return Err(PreviewAssetError::DuplicatePath); }
        }
        if !seen.contains("index.html") { return Err(PreviewAssetError::MissingPage); }
        if !fs::symlink_metadata(root)?.is_dir() { return Err(PreviewAssetError::InvalidStagedFile); }
        let root = root.canonicalize()?;
        let mut assets = Self::default();
        for &name in files {
            let mut file_path = root.clone();
            let mut parts = name.split('/').peekable();
            while let Some(part) = parts.next() {
                file_path.push(part);
                let kind = fs::symlink_metadata(&file_path)?.file_type();
                if (parts.peek().is_some() && !kind.is_dir())
                    || (parts.peek().is_none() && !kind.is_file()) {
                    return Err(PreviewAssetError::InvalidStagedFile);
                }
            }
            if !file_path.canonicalize()?.starts_with(&root) {
                return Err(PreviewAssetError::InvalidStagedFile);
            }
            let limit = MAX_PREVIEW_ASSET_BYTES.min(MAX_PREVIEW_TOTAL_BYTES - assets.total);
            let file = File::open(&file_path)?;
            let meta = file.metadata()?;
            if !meta.is_file() { return Err(PreviewAssetError::InvalidStagedFile); }
            if meta.len() > limit as u64 { return Err(PreviewAssetError::Budget); }
            let mut bytes = Vec::new();
            file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
            if bytes.len() > limit { return Err(PreviewAssetError::Budget); }
            if bytes.len() as u64 != meta.len() { return Err(PreviewAssetError::InvalidStagedFile); }
            let route = if name == "index.html" { "/".to_owned() } else { format!("/{name}") };
            assets.insert(&route, staged_kind(name), bytes)?;
        }
        assets.require_page()?;
        Ok(assets)
    }

    /// Accept bytes from an explicitly trusted compiled preview producer.
    /// Never insert secrets or a credential-bearing bootstrap asset.
    pub fn insert(&mut self, path: &str, kind: PreviewAssetKind, bytes: Vec<u8>)
        -> Result<(), PreviewAssetError>
    {
        if !valid_path(path) { return Err(PreviewAssetError::InvalidPath); }
        if self.entries.contains_key(path) { return Err(PreviewAssetError::DuplicatePath); }
        let total = self.total.checked_add(bytes.len()).ok_or(PreviewAssetError::Budget)?;
        if bytes.len() > MAX_PREVIEW_ASSET_BYTES || total > MAX_PREVIEW_TOTAL_BYTES
            || self.entries.len() >= MAX_PREVIEW_ASSETS {
            return Err(PreviewAssetError::Budget);
        }
        self.entries.insert(path.to_owned(), PreviewAsset { kind, bytes });
        self.total = total;
        Ok(())
    }

    pub(super) fn require_page(&self) -> Result<(), PreviewAssetError> {
        if self.entries.get("/").is_some_and(|asset| asset.kind == PreviewAssetKind::Html && !asset.bytes.is_empty()) {
            Ok(())
        } else {
            Err(PreviewAssetError::MissingPage)
        }
    }

    pub(super) fn get(&self, request: &BrowserDebugRequest<'_>, address: SocketAddr)
        -> Result<&PreviewAsset, u16>
    {
        if request.peer.ip() != std::net::IpAddr::V4(Ipv4Addr::LOCALHOST) {
            return Err(403);
        }
        if request.method != "GET" || request.version != "HTTP/1.1" || !valid_path(request.target) {
            return Err(404);
        }
        let headers = request.headers;
        for (index, &(name, value)) in headers.iter().enumerate() {
            if headers[..index].iter().any(|(previous, _)| previous.eq_ignore_ascii_case(name))
                || !value.bytes().all(|b| (0x20..=0x7e).contains(&b)) {
                return Err(400);
            }
        }
        let header = |name: &str| headers.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| *value);
        let host = address.to_string();
        let origin = format!("http://{host}");
        if header("host") != Some(host.as_str())
            || header("origin").is_some_and(|value| value != origin.as_str())
            || header("sec-fetch-site").is_some_and(|value| !matches!(value, "none" | "same-origin")) {
            return Err(403);
        }
        if header("content-length").is_some_and(|value| value != "0")
            || ["transfer-encoding", "content-encoding", "expect", "trailer", "upgrade",
                "authorization", "proxy-authorization", "proxy-connection", "cookie", "range"]
                .iter().any(|name| header(name).is_some()) {
            return Err(400);
        }
        self.entries.get(request.target).ok_or(404)
    }
}

fn read_metadata_file(path: &Path, limit: usize) -> Result<Vec<u8>, PreviewAssetError> {
    if !fs::symlink_metadata(path)?.is_file() { return Err(PreviewAssetError::InvalidStagedFile); }
    let file = File::open(path)?;
    let meta = file.metadata()?;
    if !meta.is_file() { return Err(PreviewAssetError::InvalidStagedFile); }
    if meta.len() > limit as u64 { return Err(PreviewAssetError::Budget); }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit { return Err(PreviewAssetError::Budget); }
    if bytes.len() as u64 != meta.len() { return Err(PreviewAssetError::InvalidStagedFile); }
    Ok(bytes)
}

fn load_inventory(output: &Path) -> Result<(StagedInventory, Vec<u8>), PreviewAssetError> {
    if !fs::symlink_metadata(output)?.is_dir() { return Err(PreviewAssetError::InvalidStagedFile); }
    let raw = read_metadata_file(&output.join("inventory.json"), MAX_INVENTORY_BYTES)?;
    let inventory: StagedInventory = serde_json::from_slice(&raw).map_err(|_| PreviewAssetError::InvalidInventory)?;
    if inventory.version != 1 { return Err(PreviewAssetError::InvalidInventory); }
    Ok((inventory, raw))
}

fn digest(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    format!("{:x}", Sha256::digest(bytes))
}

fn valid_digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn staged_kind(name: &str) -> PreviewAssetKind {
    match Path::new(name).extension().and_then(|ext| ext.to_str()) {
        Some("html") => PreviewAssetKind::Html,
        Some("js" | "mjs") => PreviewAssetKind::JavaScript,
        Some("json" | "scene" | "prefab") => PreviewAssetKind::Json,
        Some("wasm") => PreviewAssetKind::Wasm,
        Some("css") => PreviewAssetKind::Css,
        Some("png") => PreviewAssetKind::Png,
        Some("jpg" | "jpeg") => PreviewAssetKind::Jpeg,
        _ => PreviewAssetKind::Binary,
    }
}

fn valid_path(path: &str) -> bool {
    if path == "/" { return true; }
    path.len() <= 512 && path.starts_with('/') && !path.starts_with("/__cocos_debug")
        && path[1..].split('/').all(|part| !part.is_empty() && part != "." && part != ".."
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn authored_settings_check_rejects_different_settings_or_solver_manifest() {
        use serde_json::json;
        let expected = json!({"backend2D":"cocos.box2d-v3-components","box2DWasm":{"capacity":48}});
        let mut assets = PreviewAssets::default();
        assets.insert("/config.json", PreviewAssetKind::Json,
            serde_json::to_vec(&json!({"entry":"/engine/cc.js","physics":expected})).unwrap()).unwrap();
        assets.insert("/solver/manifest.json", PreviewAssetKind::Json, b"manifest".to_vec()).unwrap();
        let finite = AuthoredPreviewMode::Finite;
        let continuous = AuthoredPreviewMode::Continuous;
        assert!(assets.verify_authored_settings(&expected, &digest(b"manifest"), finite).is_ok());
        assert_eq!(assets.verify_authored_settings(&json!({"different":true}), &digest(b"manifest"), finite),
            Err(PreviewAssetError::AuthoredSettingsMismatch));
        assert_eq!(assets.verify_authored_settings(&expected, &digest(b"other"), finite),
            Err(PreviewAssetError::AuthoredSettingsMismatch));
        assert_eq!(assets.verify_authored_settings(&expected, &digest(b"manifest"), continuous),
            Err(PreviewAssetError::AuthoredSettingsMismatch));
        assets.entries.get_mut("/config.json").unwrap().bytes =
            serde_json::to_vec(&json!({"entry":"/engine/cc.js","physics":expected,"mode":"continuous"})).unwrap();
        assert!(assets.verify_authored_settings(&expected, &digest(b"manifest"), continuous).is_ok());
        assert_eq!(assets.verify_authored_settings(&expected, &digest(b"manifest"), finite),
            Err(PreviewAssetError::AuthoredSettingsMismatch));
    }

    #[test]
    fn authored_receipt_must_match_independent_snapshot_even_when_rehashed() {
        use crate::infrastructure::{host_process::RunDirectory, physics_debug_authored_binding::{AuthoredPreviewBinding, test_snapshot}};
        use serde_json::json;
        let dir = RunDirectory::create().unwrap();
        let root = &dir.0;
        let snapshot = test_snapshot();
        let binding = AuthoredPreviewBinding::from_snapshot(&snapshot).unwrap();
        fs::create_dir(root.join("assets")).unwrap();
        fs::write(root.join("assets/index.html"), b"preview").unwrap();
        let inventory = br#"{"version":1,"files":["index.html","authored.scene"]}"#;
        fs::write(root.join("inventory.json"), inventory).unwrap();
        let publish = |scene: &[u8], kind: &str| {
            fs::write(root.join("assets/authored.scene"), scene).unwrap();
            let receipt = json!({"version":1,"kind":kind,"inventory_sha256":digest(inventory),
                "assets":[{"path":"index.html","sha256":digest(b"preview")},
                    {"path":"authored.scene","sha256":digest(scene)}]});
            fs::write(root.join("receipt.json"), serde_json::to_vec(&receipt).unwrap()).unwrap();
        };
        publish(binding.native_scene(), "physics-debug-2d-authored-native");
        assert!(matches!(PreviewAssets::from_receipted_preview(root), Err(PreviewAssetError::InvalidReceipt)));
        let assets = PreviewAssets::from_authored_preview(root, &binding).unwrap();
        assert_eq!(assets.entries["/authored.scene"].bytes.as_slice(), binding.native_scene());
        // A different scene with a perfectly consistent new receipt must
        // still fail the independently regenerated snapshot comparison.
        publish(b"[]", "physics-debug-2d-authored-native");
        assert!(matches!(PreviewAssets::from_authored_preview(root, &binding), Err(PreviewAssetError::AuthoredSceneMismatch)));
        assert_eq!(assets.entries["/authored.scene"].bytes.as_slice(), binding.native_scene());
        publish(binding.native_scene(), "physics-debug-2d-fixture");
        assert!(matches!(PreviewAssets::from_authored_preview(root, &binding), Err(PreviewAssetError::InvalidReceipt)));
    }

    #[test]
    fn continuous_receipt_requires_explicit_mode_clock_and_exact_scene() {
        use crate::infrastructure::{host_process::RunDirectory, physics_debug_authored_binding::{AuthoredPreviewBinding, test_snapshot}};
        use serde_json::json;
        let dir = RunDirectory::create().unwrap();
        let root = &dir.0;
        let binding = AuthoredPreviewBinding::from_snapshot(&test_snapshot()).unwrap();
        fs::create_dir(root.join("assets")).unwrap();
        let mode = AuthoredPreviewMode::Continuous;
        let publish = |scene: &[u8], clock: bool, kind: &str| {
            let mut files = vec![("index.html", b"preview".as_slice()), ("authored.scene", scene)];
            if clock { files.push(("preview-clock.mjs", b"export {};".as_slice())); }
            for (name, bytes) in &files { fs::write(root.join("assets").join(name), bytes).unwrap(); }
            let inventory = serde_json::to_vec(&json!({"version":1,"files":files.iter().map(|(n,_)| *n).collect::<Vec<_>>() })).unwrap();
            fs::write(root.join("inventory.json"), &inventory).unwrap();
            let receipt = json!({"version":1,"kind":kind,"inventory_sha256":digest(&inventory),
                "assets":files.iter().map(|(name,bytes)| json!({"path":name,"sha256":digest(bytes)})).collect::<Vec<_>>()});
            fs::write(root.join("receipt.json"), serde_json::to_vec(&receipt).unwrap()).unwrap();
        };
        publish(binding.native_scene(), true, mode.receipt_kind());
        assert!(PreviewAssets::from_authored_preview_mode(root, &binding, mode).is_ok());
        assert!(matches!(PreviewAssets::from_authored_preview(root, &binding), Err(PreviewAssetError::InvalidReceipt)));
        assert!(matches!(PreviewAssets::from_receipted_preview(root), Err(PreviewAssetError::InvalidReceipt)));
        publish(binding.native_scene(), true, AuthoredPreviewMode::Finite.receipt_kind());
        assert!(matches!(PreviewAssets::from_authored_preview_mode(root, &binding, mode), Err(PreviewAssetError::InvalidReceipt)));
        publish(binding.native_scene(), false, mode.receipt_kind());
        assert!(matches!(PreviewAssets::from_authored_preview_mode(root, &binding, mode), Err(PreviewAssetError::InvalidReceipt)));
        publish(b"[]", true, mode.receipt_kind());
        assert!(matches!(PreviewAssets::from_authored_preview_mode(root, &binding, mode), Err(PreviewAssetError::AuthoredSceneMismatch)));
    }

    #[test]
    fn playback_receipt_requires_distinct_mode_modules_and_independent_inputs() {
        use crate::infrastructure::{host_process::RunDirectory, physics_debug_authored_binding::{AuthoredPreviewBinding, test_snapshot}};
        use serde_json::json;
        let dir = RunDirectory::create().unwrap();
        let root = &dir.0;
        let binding = AuthoredPreviewBinding::from_snapshot(&test_snapshot()).unwrap();
        fs::create_dir(root.join("assets")).unwrap();
        fs::create_dir(root.join("assets/solver")).unwrap();
        let expected = json!({"backend2D":"fixture","capacity":48});
        let mode = AuthoredPreviewMode::Playback;
        let publish = |kind: &str, scene: &[u8], clock: Option<&[u8]>, peer: Option<&[u8]>, config_mode: &str| {
            let config = serde_json::to_vec(&json!({"entry":"/engine/cc.js","physics":expected,"mode":config_mode})).unwrap();
            let mut files = vec![("index.html", b"preview".as_slice()), ("authored.scene",scene),
                ("config.json",config.as_slice()), ("solver/manifest.json",b"manifest".as_slice())];
            if let Some(bytes) = clock { files.push(("preview-clock.mjs",bytes)); }
            if let Some(bytes) = peer { files.push(("playback-peer.mjs",bytes)); }
            for (name, bytes) in &files { fs::write(root.join("assets").join(name), bytes).unwrap(); }
            let inventory = serde_json::to_vec(&json!({"version":1,"files":files.iter().map(|(n,_)| *n).collect::<Vec<_>>() })).unwrap();
            fs::write(root.join("inventory.json"), &inventory).unwrap();
            let receipt = json!({"version":1,"kind":kind,"inventory_sha256":digest(&inventory),
                "assets":files.iter().map(|(name,bytes)| json!({"path":name,"sha256":digest(bytes)})).collect::<Vec<_>>()});
            fs::write(root.join("receipt.json"), serde_json::to_vec(&receipt).unwrap()).unwrap();
        };
        let module = Some(b"export {};".as_slice());
        publish(mode.receipt_kind(),binding.native_scene(),module,module,"continuous-playback");
        let assets = PreviewAssets::from_authored_preview_mode(root,&binding,mode).unwrap();
        assert!(assets.settings_provenance().is_none());
        let verified = PreviewAssets::from_verified_playback(root,&binding,&expected,&digest(b"manifest")).unwrap();
        let proof = verified.settings_provenance().unwrap();
        assert_eq!(proof.mode(), mode);
        assert_eq!(proof.scene_sha256(), digest(binding.native_scene()));
        assert_eq!(proof.config_sha256(), digest(&assets.entries["/config.json"].bytes));
        assert_eq!(proof.solver_manifest_sha256(), digest(b"manifest"));
        assert_eq!(proof.physics(), &expected);
        fs::write(root.join("assets/config.json"), b"changed after verification").unwrap();
        assert_eq!(proof.physics(), &expected);
        assert_eq!(proof.config_sha256(), digest(&assets.entries["/config.json"].bytes));
        // Restore the independent fixture before the rejection cases.
        publish(mode.receipt_kind(),binding.native_scene(),module,module,"continuous-playback");
        assert!(PreviewAssets::from_verified_playback(root,&binding,&expected,&digest(b"wrong")).is_err());
        assert!(PreviewAssets::from_verified_playback(root,&binding,&json!({"different":true}),&digest(b"manifest")).is_err());
        assert!(assets.verify_authored_settings(&expected,&digest(b"manifest"),mode).is_ok());
        assert!(assets.verify_authored_settings(&expected,&digest(b"wrong"),mode).is_err());
        assert!(assets.verify_authored_settings(&json!({"different":true}),&digest(b"manifest"),mode).is_err());
        assert!(PreviewAssets::from_authored_preview_mode(root,&binding,AuthoredPreviewMode::Continuous).is_err());
        for kind in [AuthoredPreviewMode::Finite.receipt_kind(), AuthoredPreviewMode::Continuous.receipt_kind(), "physics-debug-2d-fixture"] {
            publish(kind,binding.native_scene(),module,module,"continuous-playback");
            assert!(PreviewAssets::load_receipt(root,kind).is_err());
            assert!(PreviewAssets::from_authored_preview_mode(root,&binding,mode).is_err());
        }
        for (clock,peer) in [(None,module),(module,None),(Some(b"".as_slice()),module),(module,Some(b"".as_slice()))] {
            publish(mode.receipt_kind(),binding.native_scene(),clock,peer,"continuous-playback");
            assert!(matches!(PreviewAssets::from_authored_preview_mode(root,&binding,mode),Err(PreviewAssetError::InvalidReceipt)));
        }
        publish(mode.receipt_kind(),b"[]",module,module,"continuous-playback");
        assert!(matches!(PreviewAssets::from_authored_preview_mode(root,&binding,mode),Err(PreviewAssetError::AuthoredSceneMismatch)));
        publish(mode.receipt_kind(),binding.native_scene(),module,module,"continuous");
        let assets = PreviewAssets::from_authored_preview_mode(root,&binding,mode).unwrap();
        assert_eq!(assets.verify_authored_settings(&expected,&digest(b"manifest"),mode),Err(PreviewAssetError::AuthoredSettingsMismatch));
    }

    #[test]
    fn dedicated_receipt_verifies_exact_loaded_bytes_and_inventory() {
        use crate::infrastructure::host_process::RunDirectory;
        use serde_json::json;
        let dir = RunDirectory::create().unwrap();
        let root = &dir.0;
        fs::create_dir(root.join("assets")).unwrap();
        fs::write(root.join("assets/index.html"), b"preview").unwrap();
        fs::write(root.join("assets/main.mjs"), b"export {};").unwrap();
        let inventory = b"{\"version\":1,\"files\":[\"index.html\",\"main.mjs\"]}";
        fs::write(root.join("inventory.json"), inventory).unwrap();
        assert!(matches!(PreviewAssets::from_receipted_preview(root), Err(PreviewAssetError::Io(io::ErrorKind::NotFound))));
        let receipt = json!({"version":1,"kind":"physics-debug-2d-fixture",
            "inventory_sha256":digest(inventory),
            "assets":[{"path":"index.html","sha256":digest(b"preview")},
                {"path":"main.mjs","sha256":digest(b"export {};")}]});
        let write = |value: &serde_json::Value| fs::write(root.join("receipt.json"), serde_json::to_vec(value).unwrap()).unwrap();
        write(&receipt);
        let assets = PreviewAssets::from_receipted_preview(root).unwrap();
        assert_eq!(assets.entries.len(), 2);
        assert!(!assets.entries.contains_key("/receipt.json"));
        fs::write(root.join("assets/main.mjs"), b"export {x};").unwrap();
        assert!(matches!(PreviewAssets::from_receipted_preview(root), Err(PreviewAssetError::ReceiptMismatch)));
        assert_eq!(assets.entries["/main.mjs"].bytes, b"export {};");
        fs::write(root.join("assets/main.mjs"), b"export {};").unwrap();
        fs::write(root.join("inventory.json"), [inventory.as_slice(), b"\n"].concat()).unwrap();
        assert!(matches!(PreviewAssets::from_receipted_preview(root), Err(PreviewAssetError::ReceiptMismatch)));
        fs::write(root.join("inventory.json"), inventory).unwrap();
        let mut bad = receipt.clone();
        bad["assets"][1]["path"] = json!("index.html");
        write(&bad);
        assert!(matches!(PreviewAssets::from_receipted_preview(root), Err(PreviewAssetError::InvalidReceipt)));
        bad = receipt.clone();
        bad["assets"].as_array_mut().unwrap().pop();
        write(&bad);
        assert!(matches!(PreviewAssets::from_receipted_preview(root), Err(PreviewAssetError::ReceiptMismatch)));
        bad = receipt.clone();
        bad["kind"] = json!("ordinary-web-build");
        write(&bad);
        assert!(matches!(PreviewAssets::from_receipted_preview(root), Err(PreviewAssetError::InvalidReceipt)));
    }

    #[test]
    fn compiled_preview_inventory_is_versioned_strict_and_not_served() {
        use crate::infrastructure::host_process::RunDirectory;
        let directory = RunDirectory::create().unwrap();
        let root = &directory.0;
        fs::create_dir(root.join("assets")).unwrap();
        fs::write(root.join("assets/index.html"), b"preview").unwrap();
        let inventory = root.join("inventory.json");
        for raw in [
            r#"{"version":2,"files":["index.html"]}"#,
            r#"{"version":1,"files":["index.html"],"extra":true}"#,
            r#"{"version":1,"files":[42]}"#,
            r#"{"version":1,"version":1,"files":["index.html"]}"#,
        ] {
            fs::write(&inventory, raw).unwrap();
            assert_eq!(PreviewAssets::from_compiled_preview(root).err(), Some(PreviewAssetError::InvalidInventory));
        }
        fs::write(&inventory, r#"{"version":1,"files":["index.html","index.html"]}"#).unwrap();
        assert_eq!(PreviewAssets::from_compiled_preview(root).err(), Some(PreviewAssetError::DuplicatePath));
        File::create(&inventory).unwrap().set_len(MAX_INVENTORY_BYTES as u64 + 1).unwrap();
        assert_eq!(PreviewAssets::from_compiled_preview(root).err(), Some(PreviewAssetError::Budget));
        fs::write(&inventory, r#"{"version":1,"files":["index.html"]}"#).unwrap();
        let assets = PreviewAssets::from_compiled_preview(root).unwrap();
        assert_eq!(assets.entries.len(), 1);
        assert_eq!(assets.entries["/"].bytes, b"preview");
        assert!(!assets.entries.contains_key("/inventory.json"));
    }

    #[test]
    fn staged_inventory_snapshots_only_listed_files_and_assigns_mime() {
        use crate::infrastructure::host_process::RunDirectory;
        let directory = RunDirectory::create().unwrap();
        let root = &directory.0;
        fs::create_dir(root.join("engine")).unwrap();
        fs::write(root.join("index.html"), b"<html>preview</html>").unwrap();
        fs::write(root.join("engine/cc.js"), b"export const ready = true;").unwrap();
        fs::write(root.join("solver.wasm"), b"\\0asm").unwrap();
        fs::write(root.join("level.scene"), b"[]").unwrap();
        fs::write(root.join("not-listed.txt"), b"private fixture").unwrap();
        let assets = PreviewAssets::from_staged_directory(root,
            &["index.html", "engine/cc.js", "solver.wasm", "level.scene"]).unwrap();
        fs::remove_file(root.join("engine/cc.js")).unwrap();
        assert_eq!(assets.entries.len(), 4);
        assert_eq!(assets.entries["/"].kind, PreviewAssetKind::Html);
        assert_eq!(assets.entries["/engine/cc.js"].bytes, b"export const ready = true;");
        assert_eq!(assets.entries["/engine/cc.js"].kind, PreviewAssetKind::JavaScript);
        assert_eq!(assets.entries["/solver.wasm"].kind.mime(), "application/wasm");
        assert_eq!(assets.entries["/level.scene"].kind, PreviewAssetKind::Json);
        assert!(!assets.entries.contains_key("/not-listed.txt"));
        assert!(!assets.entries.contains_key("/index.html"));
    }

    #[test]
    fn staged_inventory_rejects_bad_paths_duplicates_missing_and_oversized_files() {
        use crate::infrastructure::host_process::RunDirectory;
        let directory = RunDirectory::create().unwrap();
        let root = &directory.0;
        fs::write(root.join("index.html"), b"preview").unwrap();
        let error = |files: &[&str]| PreviewAssets::from_staged_directory(root, files).err().unwrap();
        for name in ["", "/", "../outside", "a/../b", "a//b", "a\\b", "__cocos_debug/x", "C:/x", "a?x"] {
            assert_eq!(error(&["index.html", name]), PreviewAssetError::InvalidPath);
        }
        assert_eq!(error(&["index.html", "index.html"]), PreviewAssetError::DuplicatePath);
        assert_eq!(error(&["missing.js"]), PreviewAssetError::MissingPage);
        assert_eq!(error(&["index.html", "missing.js"]), PreviewAssetError::Io(io::ErrorKind::NotFound));
        fs::create_dir(root.join("folder")).unwrap();
        assert_eq!(error(&["index.html", "folder"]), PreviewAssetError::InvalidStagedFile);
        File::create(root.join("large.wasm")).unwrap().set_len(MAX_PREVIEW_ASSET_BYTES as u64 + 1).unwrap();
        assert_eq!(error(&["index.html", "large.wasm"]), PreviewAssetError::Budget);
        assert_eq!(error(&vec!["index.html"; MAX_PREVIEW_ASSETS + 1]), PreviewAssetError::Budget);
    }

    #[cfg(unix)]
    #[test]
    fn staged_inventory_rejects_symlink_files_and_directories() {
        use crate::infrastructure::host_process::RunDirectory;
        use std::os::unix::fs::symlink;
        let directory = RunDirectory::create().unwrap();
        let root = &directory.0;
        fs::write(root.join("index.html"), b"preview").unwrap();
        symlink(root.join("index.html"), root.join("alias.js")).unwrap();
        symlink(root, root.join("alias")).unwrap();
        for name in ["alias.js", "alias/index.html"] {
            assert_eq!(PreviewAssets::from_staged_directory(root, &["index.html", name]).err(),
                Some(PreviewAssetError::InvalidStagedFile));
        }
    }

    #[test]
    fn exact_paths_budgets_and_required_page() {
        let mut assets = PreviewAssets::default();
        assert_eq!(assets.require_page(), Err(PreviewAssetError::MissingPage));
        for path in ["", "index.html", "//index.html", "/../index.html", "/a/./b", "/a/%2e%2e/b",
            "/index.html?x=1", "/a\\b", "/__cocos_debug/physics-2d/v1/frame", "/a/"] {
            assert_eq!(assets.insert(path, PreviewAssetKind::Html, vec![]), Err(PreviewAssetError::InvalidPath));
        }
        assets.insert("/", PreviewAssetKind::Html, b"<html></html>".to_vec()).unwrap();
        assets.require_page().unwrap();
        assert_eq!(assets.insert("/", PreviewAssetKind::Html, vec![]), Err(PreviewAssetError::DuplicatePath));
        assert_eq!(assets.insert("/huge", PreviewAssetKind::Binary, vec![0; MAX_PREVIEW_ASSET_BYTES + 1]),
            Err(PreviewAssetError::Budget));
        assets.total = MAX_PREVIEW_TOTAL_BYTES;
        assert_eq!(assets.insert("/extra", PreviewAssetKind::Binary, vec![0]), Err(PreviewAssetError::Budget));
    }
}
