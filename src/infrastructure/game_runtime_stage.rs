//! Trusted managed game producer adapter. No browser, runtime-ready event,
//! release publication or physics diagnostic capability. Run off the UI thread.
use std::{fs::{self, File}, path::{Path, PathBuf}, process::{Command, Stdio}, time::Duration};
use serde::Deserialize;
use crate::application::build::{BuildControl, BuildSnapshot, BuildStage};
use super::{
    game_runtime_artifacts::{prepare_game_artifacts, VerifiedGameArtifacts},
    host_process::{RunDirectory, diagnostics, wait_controlled_checked},
    scene_export::{export_scene, registry::ProjectRegistry},
    web_compilation::read_plain,
};

const CONTRACT: &str = include_str!("../../docs/contracts/managed-game-stage-v1.md");
const PROFILE: &str = "managed-game-webgl-scene-v1";
const MAX_SCENE: usize = 1024 * 1024;
const MAX_CONFIG: usize = 16 * 1024;
const MAX_LOG: u64 = 4 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(300);

/// Independent authored export; do not reconstruct expected scene bytes
/// from the producer output. V1 accepts only component-free graphs.
struct GameSceneBinding {
    bytes: Vec<u8>,
    design: Design,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Design { width: u32, height: u32 }

impl GameSceneBinding {
    fn capture(snapshot: &BuildSnapshot) -> Result<Self, String> {
        fn dimension(value: f64) -> Result<u32, String> {
            if !value.is_finite() || value.fract() != 0. || !(1. ..=4096.).contains(&value) {
                return Err("Managed game design dimensions must be integers in 1..=4096".into());
            }
            Ok(value as u32)
        }
        let design = Design { width: dimension(snapshot.design.0)?, height: dimension(snapshot.design.1)? };
        for node in snapshot.scene.nodes() {
            if !node.components.is_empty() || node.prefab.is_some() {
                return Err("Managed game v1 supports only component-free scenes without prefab links".into());
            }
        }
        let namespace = snapshot.scene_url.clone().unwrap_or_else(|| format!("unsaved:{}", snapshot.scene.name));
        let exported = export_scene(&snapshot.scene, &namespace, &ProjectRegistry::default())
            .map_err(|error| format!("Managed game native export: {error}"))?;
        if !exported.warnings.is_empty() {
            return Err("Managed game native export would lose authored data".into());
        }
        let bytes = serde_json::to_vec_pretty(&exported.table).map_err(|e| e.to_string())?;
        if bytes.is_empty() || bytes.len() > MAX_SCENE || exported.table.len() > 8192 {
            return Err("Managed game native export exceeds scene budget".into());
        }
        Ok(Self { bytes, design })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StageConfig {
    version: u32,
    profile: String,
    entry: String,
    design: Design,
}

/// Receipt consistency alone does not prove the expected profile or design.
/// Independently compare these values against the submitted snapshot.
fn verify_profile(artifacts: &VerifiedGameArtifacts, design: Design) -> Result<(), String> {
    let bytes = artifacts.asset("config.json").ok_or("Missing game config")?;
    if bytes.len() > MAX_CONFIG { return Err("Game config exceeds budget".into()); }
    let config: StageConfig = serde_json::from_slice(bytes).map_err(|_| "Invalid managed game config")?;
    if config.version != 1 || config.profile != PROFILE || config.design != design {
        return Err("Managed game profile or design mismatch".into());
    }
    let entry = config.entry.strip_prefix('/').ok_or("Invalid game module entry")?;
    if !entry.starts_with("engine/") || !(entry.ends_with(".js") || entry.ends_with(".mjs"))
        || !artifacts.asset(entry).is_some_and(|bytes| !bytes.is_empty()) {
        return Err("Missing or invalid compiled game module entry".into());
    }
    Ok(())
}

/// Explicit trusted host paths, never selected by project data or PATH.
/// Contract equality is compatibility checking, not executable attestation.
#[derive(Clone)]
pub struct TrustedGameStage {
    node: PathBuf,
    engine: PathBuf,
}

impl TrustedGameStage {
    pub fn new(node: PathBuf, engine: PathBuf) -> Result<Self, String> {
        if !node.is_absolute() || !engine.is_absolute() {
            return Err("Managed game stage requires absolute trusted Node and Engine paths".into());
        }
        Ok(Self { node, engine })
    }

    pub fn from_host_environment() -> Result<Self, String> {
        let required = |name: &str| std::env::var_os(name).map(PathBuf::from)
            .ok_or_else(|| format!("Configure {name} with an absolute trusted host path"));
        Self::new(required("COCOS_MANAGED_GAME_NODE")?, required("COCOS_MANAGED_GAME_ENGINE")?)
    }

    fn check_tools(&self) -> Result<PathBuf, String> {
        let script = self.engine.join("scripts/managed-game/stage.mjs");
        if !self.node.is_file() || !self.engine.is_dir() || !script.is_file() {
            return Err("Missing trusted managed game Node, Engine or stage script".into());
        }
        let actual = read_plain(&self.engine.join("docs/contracts/managed-game-stage-v1.md"), 16 * 1024)
            .map_err(|_| "Missing compatible managed game stage contract")?;
        let actual = std::str::from_utf8(&actual).map_err(|_| "Invalid managed game stage contract")?;
        if actual.replace("\r\n", "\n") != CONTRACT.replace("\r\n", "\n") {
            return Err("Incompatible managed game stage contract".into());
        }
        Ok(script)
    }

    /// No project build directory or published output is touched by this
    /// adapter. Trusted compiler runs with separate input/logs and fresh
    /// asset output; cancellation remains enabled through verification.
    pub fn prepare(&self, snapshot: &BuildSnapshot, control: &BuildControl) -> Result<VerifiedGameArtifacts, String> {
        control.advance(BuildStage::NativePreflight)?;
        let binding = GameSceneBinding::capture(snapshot)?;
        let script = self.check_tools()?;
        control.checkpoint()?;
        let run = RunDirectory::create()?;
        let root = run.0.canonicalize().map_err(|e| e.to_string())?;
        let scene_path = root.join("native-scene.json");
        fs::write(&scene_path, &binding.bytes).map_err(|e| e.to_string())?;
        let stdout = root.join("stage.stdout");
        let stderr = root.join("stage.stderr");
        control.advance(BuildStage::WritingArtifacts)?;
        let artifacts = prepare_game_artifacts(&binding.bytes, control, |assets| {
            let assets = assets.canonicalize().map_err(|e| e.to_string())?;
            control.checkpoint()?;
            let mut child = Command::new(&self.node)
                .arg(&script).arg(&scene_path).arg(&assets)
                .arg(binding.design.width.to_string()).arg(binding.design.height.to_string())
                .current_dir(&self.engine).stdin(Stdio::null())
                .stdout(File::create(&stdout).map_err(|e| e.to_string())?)
                .stderr(File::create(&stderr).map_err(|e| e.to_string())?)
                .env_remove("NODE_OPTIONS").env_remove("NODE_PATH")
                .spawn().map_err(|e| format!("Start managed game stage: {e}"))?;
            let status = wait_controlled_checked(&mut child, Some(control), TIMEOUT, "Managed game stage", || {
                for path in [&stdout, &stderr] {
                    if fs::metadata(path).map_err(|e| e.to_string())?.len() > MAX_LOG {
                        return Err("Managed game stage diagnostic budget exceeded".into());
                    }
                }
                Ok(())
            }).map_err(|e| format!("{e}; {}", diagnostics(&stderr)))?;
            if !status.success() { return Err(format!("Managed game stage failed: {}", diagnostics(&stderr))); }
            control.checkpoint()
        })?;
        verify_profile(&artifacts, binding.design)?;
        control.checkpoint()?;
        Ok(artifacts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Scene, Component, ComponentId, Vec3};

    fn snapshot() -> BuildSnapshot {
        let mut scene = Scene::new("Managed Game");
        scene.create_node(scene.root, "Player", None).unwrap();
        BuildSnapshot {
            project_name: "game".into(), scene, scene_url: Some("db://assets/main.scene".into()),
            design: (640., 480.), interfaces: Default::default(), implementations: Default::default(),
        }
    }

    #[test]
    fn independent_binding_is_deterministic_and_tracks_authored_graph() {
        let mut snapshot = snapshot();
        let first = GameSceneBinding::capture(&snapshot).unwrap();
        assert_eq!(first.bytes, GameSceneBinding::capture(&snapshot).unwrap().bytes);
        let id = snapshot.scene.nodes().find(|n| n.id != snapshot.scene.root).unwrap().id;
        snapshot.scene.node_mut(id).unwrap().position = Vec3::new(42., 0., 0.);
        assert_ne!(first.bytes, GameSceneBinding::capture(&snapshot).unwrap().bytes);
        assert_eq!(first.design, Design { width: 640, height: 480 });
    }

    #[test]
    fn binding_rejects_unsupported_components_lossy_export_and_dimensions() {
        let mut snapshot = snapshot();
        let id = snapshot.scene.nodes().find(|n| n.id != snapshot.scene.root).unwrap().id;
        let component = ComponentId(snapshot.scene.alloc_id());
        snapshot.scene.node_mut(id).unwrap().components.push(Component {
            id: component, type_id: "game.Player".into(), enabled: true, props: Default::default(),
        });
        assert!(GameSceneBinding::capture(&snapshot).is_err());
        snapshot.scene.node_mut(id).unwrap().components.clear();
        snapshot.scene.node_mut(id).unwrap().tag = "Player".into();
        assert!(GameSceneBinding::capture(&snapshot).is_err());
        snapshot.scene.node_mut(id).unwrap().tag.clear();
        for invalid in [0., 4097., 1.5, f64::NAN, f64::INFINITY] {
            snapshot.design.0 = invalid;
            assert!(GameSceneBinding::capture(&snapshot).is_err());
        }
    }

    #[test]
    fn compatibility_requires_absolute_tools_and_exact_bounded_contract() {
        let run = RunDirectory::create().unwrap();
        let engine = run.0.canonicalize().unwrap();
        let node = engine.join("node");
        let script = engine.join("scripts/managed-game/stage.mjs");
        fs::create_dir_all(script.parent().unwrap()).unwrap();
        fs::write(&script, "// fixture").unwrap();
        fs::write(&node, "fixture").unwrap();
        assert!(TrustedGameStage::new(PathBuf::from("node"), engine.clone()).is_err());
        let stage = TrustedGameStage::new(node, engine.clone()).unwrap();
        let path = engine.join("docs/contracts/managed-game-stage-v1.md");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        assert!(stage.check_tools().is_err());
        fs::write(&path, "wrong contract").unwrap();
        assert!(stage.check_tools().is_err());
        fs::write(&path, vec![b'a'; 16 * 1024 + 1]).unwrap();
        assert!(stage.check_tools().is_err());
        fs::write(&path, CONTRACT.replace("\r\n", "\n").replace("\n", "\r\n")).unwrap();
        assert_eq!(stage.check_tools().unwrap(), script);
        let control = BuildControl::default();
        control.cancel();
        assert!(stage.prepare(&snapshot(), &control).is_err());
    }

    #[test]
    fn profile_verification_rejects_resealed_wrong_design_profile_and_entry() {
        let design = Design { width: 640, height: 480 };
        let scene = b"[]";
        for (profile, width, entry, valid) in [
            (PROFILE, 640, "/engine/cc.js", true),
            ("physics-debug", 640, "/engine/cc.js", false),
            (PROFILE, 320, "/engine/cc.js", false),
            (PROFILE, 640, "/engine/missing.js", false),
            (PROFILE, 640, "/game-entry.mjs", false),
        ] {
            let artifacts = prepare_game_artifacts(scene, &BuildControl::default(), |assets| {
                fs::create_dir(assets.join("engine")).unwrap();
                for (name, bytes) in [("index.html", &b"fixture"[..]), ("game-entry.mjs", &b"fixture"[..]),
                    ("scene.json", &scene[..]), ("engine/cc.js", &b"fixture"[..])] {
                    fs::write(assets.join(name), bytes).unwrap();
                }
                fs::write(assets.join("config.json"), serde_json::to_vec(&serde_json::json!({
                    "version": 1, "profile": profile, "entry": entry,
                    "design": {"width": width, "height": 480},
                })).unwrap()).unwrap();
                Ok(())
            }).unwrap();
            assert_eq!(verify_profile(&artifacts, design).is_ok(), valid);
        }
    }

    #[test]
    #[ignore = "requires actual trusted Engine checkout, locked ccbuild dependencies and Node"]
    fn actual_managed_game_stage_receipt() {
        let snapshot = snapshot();
        let expected = GameSceneBinding::capture(&snapshot).unwrap();
        let stage = TrustedGameStage::from_host_environment().unwrap();
        let artifacts = stage.prepare(&snapshot, &BuildControl::default()).unwrap();
        assert_eq!(artifacts.asset("scene.json"), Some(expected.bytes.as_slice()));
        assert_eq!(artifacts.identity().scene_sha256(), format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(&expected.bytes)));
        verify_profile(&artifacts, expected.design).unwrap();
        let config: StageConfig = serde_json::from_slice(artifacts.asset("config.json").unwrap()).unwrap();
        assert!(artifacts.asset(config.entry.strip_prefix('/').unwrap()).unwrap().len() > 1024);
        assert!(artifacts.asset("game-receipt.json").is_none());
        // Application lifecycle can accept the identity but cannot become
        // Running from compilation evidence alone.
        use crate::application::managed_game_lifecycle::{ManagedGameLifecycle, GameRuntimePhase};
        let mut lifecycle = ManagedGameLifecycle::default();
        let id = lifecycle.begin().unwrap();
        lifecycle.stage_verified(id, artifacts.identity().clone()).unwrap();
        assert_eq!(lifecycle.phase(), Some(GameRuntimePhase::Starting));
        assert!(lifecycle.ready_artifact().is_none());
    }
}
