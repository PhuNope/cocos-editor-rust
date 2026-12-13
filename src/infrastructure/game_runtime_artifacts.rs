//! Game-purpose immutable artifact handoff. Separate from physics diagnostics,
//! legacy Web output and runtime readiness. Caller supplies a trusted producer
//! and independently exported native scene bytes; no command execution here.
use std::{collections::BTreeMap, fs, io::Write, path::Path};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use crate::application::{build::BuildControl, managed_game_lifecycle::GameArtifactIdentity};
use super::{host_process::RunDirectory, web_compilation::read_plain};

const KIND: &str = "managed-game-runtime";
const RECEIPT: &str = "game-receipt.json";
const SCENE: &str = "scene.json";
const REQUIRED: [&str; 4] = ["index.html", "game-entry.mjs", SCENE, "config.json"];
const MAX_FILE: u64 = 32 * 1024 * 1024;
const MAX_TOTAL: u64 = 128 * 1024 * 1024;
const MAX_RECEIPT: u64 = 2 * 1024 * 1024;
const MAX_FILES: usize = 4096;
const MAX_ENTRIES: usize = 8192;
const MAX_DEPTH: usize = 16;

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileRecord {
    path: String,
    bytes: u64,
    sha256: String,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct GameReceipt {
    version: u32,
    kind: String,
    files: Vec<FileRecord>,
}

fn digest(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }

/// Conservative portable path subset for v1. Lowercase ASCII only; no
/// aliasing via case, trailing dots, URL escapes or Windows device names.
fn valid_component(name: &str) -> bool {
    if name.is_empty() || name.starts_with('.') || name.ends_with('.')
        || !name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_' | b'.')) {
        return false;
    }
    let stem = name.split('.').next().unwrap_or("");
    !matches!(stem, "con" | "prn" | "aux" | "nul")
        && !(stem.len() == 4 && (stem.starts_with("com") || stem.starts_with("lpt"))
            && stem.as_bytes()[3].is_ascii_digit())
}

fn plain_directory(path: &Path) -> Result<(), String> {
    if !fs::symlink_metadata(path).map_err(|e| e.to_string())?.file_type().is_dir() {
        return Err("Game artifact requires a plain directory".into());
    }
    Ok(())
}

#[derive(Default)]
struct AssetSnapshot {
    files: BTreeMap<String, Vec<u8>>,
    total: u64,
    entries: usize,
}

impl AssetSnapshot {
    fn load(root: &Path, control: &BuildControl) -> Result<Self, String> {
        let mut snapshot = Self::default();
        snapshot.walk(root, "", 0, control)?;
        for path in REQUIRED {
            if !snapshot.files.get(path).is_some_and(|bytes| !bytes.is_empty()) {
                return Err(format!("Missing or empty required game artifact: {path}"));
            }
        }
        Ok(snapshot)
    }

    fn walk(&mut self, directory: &Path, prefix: &str, depth: usize, control: &BuildControl) -> Result<(), String> {
        control.checkpoint()?;
        if depth > MAX_DEPTH { return Err("Game artifact depth exceeds budget".into()); }
        plain_directory(directory)?;
        let mut any = false;
        for entry in fs::read_dir(directory).map_err(|e| e.to_string())? {
            control.checkpoint()?;
            any = true;
            self.entries += 1;
            if self.entries > MAX_ENTRIES { return Err("Game artifact entry budget exceeded".into()); }
            let entry = entry.map_err(|e| e.to_string())?;
            let name = entry.file_name().into_string().map_err(|_| "Non-UTF8 game artifact path")?;
            if !valid_component(&name) { return Err(format!("Invalid portable game artifact name: {name}")); }
            let relative = if prefix.is_empty() { name } else { format!("{prefix}/{name}") };
            if relative.len() > 240 { return Err("Game artifact path exceeds budget".into()); }
            let kind = entry.file_type().map_err(|e| e.to_string())?;
            if kind.is_dir() {
                self.walk(&entry.path(), &relative, depth + 1, control)?;
            } else if kind.is_file() {
                if self.files.len() >= MAX_FILES { return Err("Game artifact file budget exceeded".into()); }
                let bytes = read_plain(&entry.path(), MAX_FILE.min(MAX_TOTAL - self.total))?;
                self.total += bytes.len() as u64;
                if self.files.insert(relative, bytes).is_some() {
                    return Err("Duplicate game artifact".into());
                }
            } else {
                return Err("Game artifact links and nonregular files are forbidden".into());
            }
        }
        if !any { return Err("Empty game artifact directory".into()); }
        Ok(())
    }

    fn receipt(&self) -> GameReceipt {
        GameReceipt { version: 1, kind: KIND.into(), files: self.files.iter().map(|(path, bytes)| FileRecord {
            path: path.clone(), bytes: bytes.len() as u64, sha256: digest(bytes),
        }).collect() }
    }

    fn compare_scene(&self, expected: &[u8]) -> Result<(), String> {
        if expected.is_empty() || expected.len() as u64 > MAX_FILE
            || self.files.get(SCENE).map(Vec::as_slice) != Some(expected) {
            return Err("Game artifact differs from independent authored scene export".into());
        }
        Ok(())
    }
}

/// Detached verified bytes. No mutable buffer, output path, browser or
/// launch capability is exposed. Identity means staged consistency only.
pub struct VerifiedGameArtifacts {
    identity: GameArtifactIdentity,
    snapshot: AssetSnapshot,
}

impl VerifiedGameArtifacts {
    pub fn identity(&self) -> &GameArtifactIdentity { &self.identity }
    pub fn asset(&self, path: &str) -> Option<&[u8]> { self.snapshot.files.get(path).map(Vec::as_slice) }
    pub fn files(&self) -> impl Iterator<Item = &str> { self.snapshot.files.keys().map(String::as_str) }
    pub fn total_bytes(&self) -> u64 { self.snapshot.total }
}

/// Only the future trusted game producer should call this off-thread.
/// It receives a fresh private assets directory and must finish all writes
/// before returning. The receipt is created last, never overwritten, then
/// independently reloaded. No normal project build publication occurs here.
/// This API neither validates executable semantics nor launches a game.
pub fn prepare_game_artifacts(
    expected_scene: &[u8], control: &BuildControl,
    produce: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<VerifiedGameArtifacts, String> {
    control.checkpoint()?;
    if expected_scene.is_empty() || expected_scene.len() as u64 > MAX_FILE {
        return Err("Independent scene export exceeds game artifact budget".into());
    }
    let run = RunDirectory::create()?;
    let assets = run.0.join("assets");
    fs::create_dir(&assets).map_err(|e| e.to_string())?;
    produce(&assets)?;
    control.checkpoint()?;
    let snapshot = AssetSnapshot::load(&assets, control)?;
    snapshot.compare_scene(expected_scene)?;
    let receipt = serde_json::to_vec(&snapshot.receipt()).map_err(|e| e.to_string())?;
    if receipt.len() as u64 > MAX_RECEIPT { return Err("Game receipt exceeds budget".into()); }
    drop(snapshot);
    let mut file = fs::OpenOptions::new().write(true).create_new(true)
        .open(run.0.join(RECEIPT)).map_err(|e| e.to_string())?;
    file.write_all(&receipt).map_err(|e| e.to_string())?;
    drop(file);
    control.checkpoint()?;
    verify_game_artifacts(&run.0, expected_scene, control)
}

/// Trusted stable stage only. Exact set, lengths and digests are checked
/// against the loaded bytes; never serve from the directory afterward.
/// A forged but consistent receipt is not a signature or runtime proof.
pub fn verify_game_artifacts(root: &Path, expected_scene: &[u8], control: &BuildControl)
    -> Result<VerifiedGameArtifacts, String>
{
    control.checkpoint()?;
    plain_directory(root)?;
    let mut names = fs::read_dir(root).map_err(|e| e.to_string())?
        .take(3).map(|entry| entry.map(|e| e.file_name())).collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    names.sort();
    if names != [std::ffi::OsString::from("assets"), std::ffi::OsString::from(RECEIPT)] {
        return Err("Unexpected game stage inventory".into());
    }
    let receipt_bytes = read_plain(&root.join(RECEIPT), MAX_RECEIPT)?;
    let receipt: GameReceipt = serde_json::from_slice(&receipt_bytes).map_err(|_| "Invalid game receipt")?;
    if receipt.version != 1 || receipt.kind != KIND || receipt.files.len() > MAX_FILES {
        return Err("Incompatible game receipt".into());
    }
    let snapshot = AssetSnapshot::load(&root.join("assets"), control)?;
    snapshot.compare_scene(expected_scene)?;
    if receipt != snapshot.receipt() { return Err("Game receipt does not match exact asset inventory".into()); }
    control.checkpoint()?;
    let identity = GameArtifactIdentity::new(&digest(&receipt_bytes), &digest(expected_scene))
        .map_err(|e| format!("Game artifact identity: {e:?}"))?;
    Ok(VerifiedGameArtifacts { identity, snapshot })
}

#[cfg(test)]
mod tests {
    use super::*;
    const SCENE_BYTES: &[u8] = b"[{\"__type__\":\"cc.SceneAsset\"}]";

    // Deliberately non-runnable bytes: tests qualify handoff, not Engine boot.
    fn fixture(assets: &Path) -> Result<(), String> {
        for (path, bytes) in [("index.html", &b"<html>fixture</html>"[..]),
            ("game-entry.mjs", &b"// fixture"[..]), (SCENE, SCENE_BYTES),
            ("config.json", &b"{}"[..])] {
            fs::write(assets.join(path), bytes).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn stage() -> RunDirectory {
        let run = RunDirectory::create().unwrap();
        let assets = run.0.join("assets");
        fs::create_dir(&assets).unwrap();
        fixture(&assets).unwrap();
        reseal(&run.0);
        run
    }

    fn reseal(root: &Path) {
        let snapshot = AssetSnapshot::load(&root.join("assets"), &BuildControl::default()).unwrap();
        fs::write(root.join(RECEIPT), serde_json::to_vec(&snapshot.receipt()).unwrap()).unwrap();
    }

    #[test]
    fn owned_stage_disappears_but_verified_bytes_remain() {
        let control = BuildControl::default();
        let mut private = None;
        let verified = prepare_game_artifacts(SCENE_BYTES, &control, |assets| {
            private = Some(assets.parent().unwrap().to_owned());
            fixture(assets)
        }).unwrap();
        assert!(!private.unwrap().exists());
        assert_eq!(verified.asset(SCENE), Some(SCENE_BYTES));
        assert_eq!(verified.identity().scene_sha256(), digest(SCENE_BYTES));
        assert_eq!(verified.files().count(), 4);
        assert!(verified.total_bytes() > SCENE_BYTES.len() as u64);
        assert!(verified.asset(RECEIPT).is_none());
    }

    #[test]
    fn verification_rejects_tampered_extra_missing_and_resealed_wrong_scene() {
        let run = stage();
        let control = BuildControl::default();
        let verify = || verify_game_artifacts(&run.0, SCENE_BYTES, &control);
        let assets = run.0.join("assets");
        let original = verify().unwrap();
        fs::write(assets.join("game-entry.mjs"), b"changed").unwrap();
        assert!(verify().is_err());
        fixture(&assets).unwrap();
        fs::write(assets.join("extra.mjs"), b"extra").unwrap();
        assert!(verify().is_err());
        fs::remove_file(assets.join("extra.mjs")).unwrap();
        fs::remove_file(assets.join("config.json")).unwrap();
        assert!(verify().is_err());
        fixture(&assets).unwrap();
        fs::write(assets.join(SCENE), b"[]").unwrap();
        reseal(&run.0);
        assert!(verify().is_err());
        assert_eq!(original.asset(SCENE), Some(SCENE_BYTES));
    }

    #[test]
    fn rejects_other_purpose_duplicate_record_and_unexpected_metadata() {
        let run = stage();
        let path = run.0.join(RECEIPT);
        let control = BuildControl::default();
        let verify = || verify_game_artifacts(&run.0, SCENE_BYTES, &control);
        let original: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let mut wrong = original.clone();
        wrong["kind"] = serde_json::json!("physics-debug-2d-authored-playback");
        fs::write(&path, serde_json::to_vec(&wrong).unwrap()).unwrap();
        assert!(verify().is_err());
        let mut duplicate = original.clone();
        let record = duplicate["files"][0].clone();
        duplicate["files"].as_array_mut().unwrap().push(record);
        fs::write(&path, serde_json::to_vec(&duplicate).unwrap()).unwrap();
        assert!(verify().is_err());
        fs::write(&path, serde_json::to_vec(&original).unwrap()).unwrap();
        fs::write(run.0.join("inventory.json"), b"{}").unwrap();
        assert!(verify().is_err());
    }

    #[test]
    fn portable_paths_and_size_limits_are_fail_closed() {
        for name in ["", ".", "..", "A.js", "a.", "a b", "a%20b", "con.txt", "lpt1", "a/b", "a\\b"] {
            assert!(!valid_component(name), "{name}");
        }
        assert!(valid_component("game-entry.mjs"));
        let run = stage();
        let file = fs::File::create(run.0.join("assets/large.bin")).unwrap();
        file.set_len(MAX_FILE + 1).unwrap();
        assert!(verify_game_artifacts(&run.0, SCENE_BYTES, &BuildControl::default()).is_err());
    }

    #[test]
    fn cancelled_or_failed_producer_never_admits_artifacts() {
        let control = BuildControl::default();
        control.cancel();
        assert!(prepare_game_artifacts(SCENE_BYTES, &control, |_| panic!("Cancelled producer invoked")).is_err());
        let control = BuildControl::default();
        let mut private = None;
        assert!(prepare_game_artifacts(SCENE_BYTES, &control, |assets| {
            private = Some(assets.parent().unwrap().to_owned());
            Err("producer failed".into())
        }).is_err());
        assert!(!private.unwrap().exists());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_asset_even_if_target_bytes_match() {
        let run = stage();
        let assets = run.0.join("assets");
        fs::rename(assets.join("config.json"), run.0.join("config-source.json")).unwrap();
        std::os::unix::fs::symlink(run.0.join("config-source.json"), assets.join("config.json")).unwrap();
        // Root extra-file rejection is independently tested above; test
        // the asset snapshot itself to prove link rejection.
        assert!(AssetSnapshot::load(&assets, &BuildControl::default()).is_err());
    }
}
