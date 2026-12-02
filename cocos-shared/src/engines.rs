//! Engines on disk: installed Cocos Creator versions (their built-in, read-only engine) and
//! custom engine folders (a copy of an engine's sources, its own git repository).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use crate::engine_features::{EXPORT_LINE, FEATURE_FILES, SKELETON_PACKAGE, SKELETON_TSCONFIG, in_engine_variant, write};

/// Progress of a background engine job (compile, set-up copy).
#[derive(Debug, Clone)]
pub enum EngineEvent {
    Line(String),
    Done(Result<(), String>),
}

/// Folders never copied or fingerprinted: native code, packages, build output, caches.
pub const SKIP_DIRS: [&str; 11] = ["node_modules", "native", ".git", "temp", "dist", "tests", "test", "docs", "build", ".cache", "library"];

/// Every file under `dir` (sorted, at most 12 levels and 200 000 files) that `filter` accepts,
/// skipping [`SKIP_DIRS`].
pub fn walk_sources(dir: &Path, depth: usize, out: &mut Vec<PathBuf>, filter: &dyn Fn(&Path) -> bool) {
    if depth > 12 || out.len() > 200_000 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if p.is_dir() {
            if !SKIP_DIRS.contains(&name.as_str()) {
                walk_sources(&p, depth + 1, out, filter);
            }
        } else if filter(&p) {
            out.push(p);
        }
    }
}

/// The folder's `package.json` (empty when missing or unreadable).
pub fn read_package(p: &Path) -> serde_json::Value {
    fs::read_to_string(p.join("package.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Built-in engine of an installed Cocos Creator, given its folder (or the engine folder itself).
pub fn creator_engine(p: &Path) -> Option<PathBuf> {
    [p.join(r"resources/resources/3d/engine"), p.join("resources/3d/engine"), p.to_path_buf()]
        .into_iter()
        .find(|e| e.join("bin/.declarations/cc.d.ts").is_file())
}

/// One installed Cocos Creator.
#[derive(Clone, Debug, PartialEq)]
pub struct InstalledCreator {
    pub version: String,
    /// The Creator's own folder.
    pub folder: PathBuf,
    /// Its built-in engine.
    pub engine: PathBuf,
}

/// Every installed Cocos Creator found (newest version first): `extra_roots`, then
/// `COCOS_CREATOR_PATH`, then the usual install folders.
pub fn installed_creators(extra_roots: &[PathBuf]) -> Vec<InstalledCreator> {
    let mut roots: Vec<PathBuf> = extra_roots.to_vec();
    if let Some(e) = std::env::var_os("COCOS_CREATOR_PATH") {
        roots.push(PathBuf::from(e));
    }
    for d in ["C", "D", "E"] {
        roots.push(PathBuf::from(format!(r"{d}:\Applications\CocosEditors\Creator")));
        roots.push(PathBuf::from(format!(r"{d}:\CocosDashboard\resources\.editors")));
    }
    roots.push(PathBuf::from(r"C:\ProgramData\cocos\editors\Creator"));
    roots.push(PathBuf::from("/Applications/Cocos/Creator"));
    let mut out: Vec<InstalledCreator> = Vec::new();
    let mut add = |folder: PathBuf, engine: PathBuf| {
        if out.iter().any(|c| c.engine == engine) {
            return;
        }
        let pkg = read_package(&engine);
        let version = pkg["version"].as_str().map(str::to_owned).or_else(|| folder.file_name().map(|n| n.to_string_lossy().to_string())).unwrap_or_default();
        out.push(InstalledCreator { version, folder, engine });
    };
    for r in roots {
        if let Some(e) = creator_engine(&r) {
            add(r.clone(), e);
            continue;
        }
        if let Ok(rd) = fs::read_dir(&r) {
            for v in rd.flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
                if let Some(e) = creator_engine(&v) {
                    add(v, e);
                }
            }
        }
    }
    out.sort_by(|a, b| b.version.cmp(&a.version));
    out
}

/// The newest installed Creator's built-in engine.
pub fn latest_creator_engine() -> Option<PathBuf> {
    installed_creators(&[]).into_iter().next().map(|c| c.engine)
}

/// Whether a folder is the built-in engine inside a Cocos Creator install (read-only).
pub fn is_creator_builtin(p: &Path) -> bool {
    p.ancestors().take(6).any(|a| a.join("CocosCreator.exe").is_file() || a.join("Contents/MacOS/CocosCreator").is_file())
}

/// A custom engine folder's name and version (from its `package.json`), or why it isn't one.
pub fn inspect_custom_engine(path: &Path) -> Result<(String, String), String> {
    if !path.join("package.json").is_file() {
        return Err(format!("{} has no package.json: not an engine folder", path.display()));
    }
    let pkg = read_package(path);
    Ok((pkg["name"].as_str().unwrap_or("engine").to_owned(), pkg["version"].as_str().unwrap_or("").to_owned()))
}

/// Create a custom engine folder in the background: copy `source`'s sources (no native code,
/// packages or caches), or start a minimal engine when `source` is None; then add the engine
/// features and re-export them from module 'cc'. `target` must be missing or empty.
pub fn start_engine_setup(source: Option<&Path>, target: &Path) -> Result<Receiver<EngineEvent>, String> {
    if target.exists() && fs::read_dir(target).map(|mut r| r.next().is_some()).unwrap_or(false) {
        return Err(format!("{} already exists and isn't empty; choose an empty folder", target.display()));
    }
    let source = source.map(Path::to_path_buf);
    let target = target.to_path_buf();
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let result = (|| -> Result<(), String> {
            fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            match &source {
                Some(src) => {
                    let _ = tx.send(EngineEvent::Line(format!("Copying engine sources from {} (no native code, packages or caches)...", src.display())));
                    let mut files = Vec::new();
                    walk_sources(src, 0, &mut files, &|_| true);
                    for (i, f) in files.iter().enumerate() {
                        let rel = f.strip_prefix(src).unwrap_or(f);
                        let to = target.join(rel);
                        if let Some(d) = to.parent() {
                            fs::create_dir_all(d).map_err(|e| e.to_string())?;
                        }
                        fs::copy(f, &to).map_err(|e| format!("{}: {e}", f.display()))?;
                        if i % 500 == 0 {
                            let _ = tx.send(EngineEvent::Line(format!("  {} / {} files", i, files.len())));
                        }
                    }
                    let _ = tx.send(EngineEvent::Line(format!("Copied {} files", files.len())));
                }
                None => {
                    write(&target.join("package.json"), SKELETON_PACKAGE)?;
                    write(&target.join("tsconfig.json"), SKELETON_TSCONFIG)?;
                    write(&target.join("src/index.ts"), "// Engine customisations start here.\nexport * from '../engine-features';\nexport const CUSTOM_ENGINE_VERSION = '0.1.0';\n")?;
                }
            }
            for (name, text) in FEATURE_FILES {
                write(&target.join("engine-features").join(name), &in_engine_variant(&target, text))?;
            }
            // Cocos engines: make the features part of module 'cc'.
            let base = target.join("exports/base.ts");
            if base.is_file() {
                let text = fs::read_to_string(&base).map_err(|e| e.to_string())?;
                if !text.contains(EXPORT_LINE) {
                    write(&base, &format!("{}\n// Engine features for the Rust editor.\n{EXPORT_LINE}\n", text.trim_end()))?;
                    let _ = tx.send(EngineEvent::Line("exports/base.ts now re-exports engine-features (module 'cc')".into()));
                }
            }
            write(&target.join(".gitignore"), "node_modules/\ndist/\ntemp/\nbin/.cache/\n*.log\n")?;
            let _ = tx.send(EngineEvent::Line(format!("Engine folder ready: {} (make it its own git repository)", target.display())));
            Ok(())
        })();
        let _ = tx.send(EngineEvent::Done(result));
    });
    Ok(rx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimal_custom_engine_has_the_features() {
        let dir = std::env::temp_dir().join(format!("cocos-shared-engine-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let rx = start_engine_setup(None, &dir).unwrap();
        let done = rx.iter().find_map(|e| match e {
            EngineEvent::Done(r) => Some(r),
            EngineEvent::Line(_) => None,
        });
        assert_eq!(done, Some(Ok(())));
        assert!(dir.join("engine-features/ScriptableObject.ts").is_file());
        assert_eq!(inspect_custom_engine(&dir).map(|x| x.0).ok().is_some(), true);
        assert!(crate::engine_features::sync_engine_features(&dir).unwrap().is_empty(), "already current");
        let _ = fs::remove_dir_all(&dir);
    }
}
