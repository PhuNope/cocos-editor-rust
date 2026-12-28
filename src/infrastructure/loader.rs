//! Finds and reads data: the editor's own built-in manifest and profile (embedded in the
//! program so it always works), plus extension folders on disk (`extensions/<name>/package.json`).

use std::fs;
use std::path::{Path, PathBuf};

use super::manifest::{ExtensionManifest, LoadedManifest};
use crate::application::profile::EditorProfile;
use crate::extension::model::LayoutNode;

pub const BUILTIN_MANIFEST: &str = include_str!("../../data/builtin/package.json");
pub const DEFAULT_PROFILE: &str = include_str!("../../data/profile.json");
pub const DEFAULT_LAYOUT: &str = include_str!("../../data/layout.json");

/// Look for `name` next to the program, in its parent folders, then in the working folder.
pub fn locate(name: &str) -> Option<PathBuf> {
    let mut starts = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        starts.extend(exe.parent().map(Path::to_path_buf));
    }
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    for s in starts {
        for dir in s.ancestors().take(5) {
            let p = dir.join(name);
            if p.exists() {
                return Some(p);
            }
        }
    }
    None
}

/// The built-in defaults (for "Reset to defaults").
pub fn default_profile() -> EditorProfile {
    serde_json::from_str(DEFAULT_PROFILE).unwrap_or_default()
}

pub fn load_profile(errors: &mut Vec<String>) -> EditorProfile {
    let mut base: serde_json::Value = serde_json::from_str(DEFAULT_PROFILE).unwrap_or_default();
    // A `profile.json` beside the extensions folder overrides any default key.
    if let Some(p) = locate("profile.json")
        && let Ok(text) = fs::read_to_string(&p)
    {
        match serde_json::from_str::<serde_json::Value>(&text) {
            Ok(user) => merge(&mut base, user),
            Err(e) => errors.push(format!("{}: {e}", p.display())),
        }
    }
    serde_json::from_value(base).unwrap_or_else(|e| {
        errors.push(format!("profile: {e}"));
        EditorProfile::default()
    })
}

fn merge(a: &mut serde_json::Value, b: serde_json::Value) {
    match (a, b) {
        (serde_json::Value::Object(a), serde_json::Value::Object(b)) => {
            for (k, v) in b {
                merge(a.entry(k).or_insert(serde_json::Value::Null), v);
            }
        }
        (a, b) => *a = b,
    }
}

pub fn load_layout() -> LayoutNode {
    #[derive(serde::Deserialize)]
    struct File {
        layout: LayoutNode,
    }
    serde_json::from_str::<File>(DEFAULT_LAYOUT).map(|f| f.layout).unwrap_or_default()
}

pub fn load_workspaces() -> std::collections::BTreeMap<String, LayoutNode> {
    serde_json::from_str(include_str!("../../data/workspaces.json")).expect("embedded workspace layouts")
}

/// The built-in manifest first, then every extension folder, sorted by name.
pub fn load_manifests(errors: &mut Vec<String>) -> Vec<LoadedManifest> {
    let mut out = Vec::new();
    match serde_json::from_str::<ExtensionManifest>(BUILTIN_MANIFEST) {
        Ok(m) => out.push(LoadedManifest { manifest: m, origin: "built-in".into(), builtin: true }),
        Err(e) => errors.push(format!("built-in manifest: {e}")),
    }
    if let Some(dir) = locate("extensions") {
        let mut dirs: Vec<PathBuf> = fs::read_dir(&dir)
            .map(|r| r.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.join("package.json").is_file()).collect())
            .unwrap_or_default();
        dirs.sort();
        for d in dirs {
            let file = d.join("package.json");
            match fs::read_to_string(&file).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<ExtensionManifest>(&t).map_err(|e| e.to_string())) {
                Ok(m) => out.push(LoadedManifest { manifest: m, origin: d.display().to_string(), builtin: false }),
                Err(e) => errors.push(format!("{}: {e}", file.display())),
            }
        }
    }
    out
}

/// The project folder: `sample-project` beside the program when present, else `./project`.
pub fn project_root() -> PathBuf {
    let root = locate("sample-project").unwrap_or_else(|| std::env::current_dir().unwrap_or_default().join("project"));
    let _ = fs::create_dir_all(root.join("assets"));
    root
}
