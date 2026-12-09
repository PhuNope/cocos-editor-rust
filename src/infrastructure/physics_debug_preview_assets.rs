//! Immutable, caller-staged trusted assets for an isolated debug preview.
//! HTTP serving never performs filesystem lookup, path normalization,
//! redirects or credential routing. Staged files are loaded before binding.
use std::{collections::{BTreeMap, BTreeSet}, fs::{self, File}, io::{self, Read}, net::{Ipv4Addr, SocketAddr}, path::Path};
use super::physics_debug_http::BrowserDebugRequest;

pub const MAX_PREVIEW_ASSET_BYTES: usize = 32 * 1024 * 1024;
pub const MAX_PREVIEW_TOTAL_BYTES: usize = 128 * 1024 * 1024;
pub const MAX_PREVIEW_ASSETS: usize = 4096;
const MAX_INVENTORY_BYTES: usize = 3 * 1024 * 1024;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct StagedInventory {
    version: u32,
    files: Vec<String>,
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
pub enum PreviewAssetError { InvalidPath, DuplicatePath, Budget, MissingPage, InvalidStagedFile, InvalidInventory, Io(io::ErrorKind) }

impl From<io::Error> for PreviewAssetError {
    fn from(error: io::Error) -> Self { Self::Io(error.kind()) }
}

pub(super) struct PreviewAsset {
    pub(super) kind: PreviewAssetKind,
    pub(super) bytes: Vec<u8>,
}

#[derive(Default)]
pub struct PreviewAssets {
    entries: BTreeMap<String, PreviewAsset>,
    total: usize,
}

impl PreviewAssets {
    /// Load the Engine producer's v1 inventory and snapshot its assets.
    /// The inventory is metadata, not a signature or a served asset.
    pub fn from_compiled_preview(output: &Path) -> Result<Self, PreviewAssetError> {
        if !fs::symlink_metadata(output)?.is_dir() {
            return Err(PreviewAssetError::InvalidStagedFile);
        }
        let inventory_path = output.join("inventory.json");
        if !fs::symlink_metadata(&inventory_path)?.is_file() {
            return Err(PreviewAssetError::InvalidStagedFile);
        }
        let file = File::open(inventory_path)?;
        let meta = file.metadata()?;
        if !meta.is_file() { return Err(PreviewAssetError::InvalidStagedFile); }
        if meta.len() > MAX_INVENTORY_BYTES as u64 { return Err(PreviewAssetError::Budget); }
        let mut bytes = Vec::new();
        file.take(MAX_INVENTORY_BYTES as u64 + 1).read_to_end(&mut bytes)?;
        if bytes.len() > MAX_INVENTORY_BYTES { return Err(PreviewAssetError::Budget); }
        if bytes.len() as u64 != meta.len() { return Err(PreviewAssetError::InvalidStagedFile); }
        let inventory: StagedInventory = serde_json::from_slice(&bytes)
            .map_err(|_| PreviewAssetError::InvalidInventory)?;
        if inventory.version != 1 { return Err(PreviewAssetError::InvalidInventory); }
        let names: Vec<_> = inventory.files.iter().map(String::as_str).collect();
        Self::from_staged_directory(&output.join("assets"), &names)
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
