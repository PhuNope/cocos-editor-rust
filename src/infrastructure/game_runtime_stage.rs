//! Trusted managed game producer adapter. No browser, runtime-ready event,
//! release publication or physics diagnostic capability. Run off the UI thread.
use std::{fs::{self, File}, path::{Path, PathBuf}, process::{Command, Stdio}, time::Duration};
use serde::Deserialize;
use crate::application::build::{BuildControl, BuildSnapshot, BuildStage};
use crate::domain::Value;
use super::{
    game_runtime_artifacts::{prepare_game_artifacts, VerifiedGameArtifacts},
    host_process::{RunDirectory, diagnostics, wait_controlled_checked},
    game_render_objects, scene_export::registry::ProjectRegistry,
    web_compilation::read_plain,
};

const CONTRACT: &str = include_str!("../../docs/contracts/managed-game-stage-v1.md");
const CAMERA_CONTRACT: &str = include_str!("../../docs/contracts/managed-game-camera-profile-v1.md");

/// Explicit staging capabilities. Plain Camera and component-free stages never widen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ManagedGameProfile {
    #[default]
    ComponentFree,
    SingleCamera,
    SingleSprite,
    SpriteStack,
}

impl ManagedGameProfile {
    fn id(self) -> &'static str {
        match self {
            Self::ComponentFree => "managed-game-webgl-scene-v1",
            Self::SingleCamera => "managed-game-webgl-camera-v1",
            Self::SingleSprite => "managed-game-webgl-camera-sprite-v1",
            Self::SpriteStack => "managed-game-webgl-camera-sprites-v1",
        }
    }

    fn uses_sprites(self) -> bool { matches!(self, Self::SingleSprite | Self::SpriteStack) }

    fn camera_profile(scene: &crate::domain::Scene) -> Self {
        let mut sprites = scene.nodes().filter(|n| n.component("cc.Sprite").is_some());
        let Some(first) = sprites.next() else { return Self::SingleCamera; };
        if first.component("cc.Sorting2D").is_some() || sprites.next().is_some()
            || scene.nodes().any(|n| n.component(game_render_objects::TYPE).is_some()) {
            Self::SpriteStack
        } else { Self::SingleSprite }
    }

    pub(crate) fn validate_scene(self, snapshot: &BuildSnapshot) -> Result<(), String> {
        crate::domain::semantic::managed_authoring::reject_scene(&snapshot.scene)?;
        snapshot.runtime_systems.validate()?;
        let audio=super::game_audio::describe(snapshot,"validate")?;
        if self==Self::ComponentFree&&(audio.is_some()||super::game_audio::present(&snapshot.scene)){return Err("Audio requires managed Camera profile".into())}
        let render_scene=super::game_audio::strip(&snapshot.scene);
        if !snapshot.runtime_systems.is_empty()&&self==Self::ComponentFree{return Err("Runtime systems require managed Camera profile".into())}
        snapshot.scene.runtime_ui.validate(&snapshot.scene)?;
        if !self.uses_sprites()&&!snapshot.scene.runtime_ui.is_empty(){return Err("Managed UI requires Sprite profile".into())}
        if self.uses_sprites() {
            super::game_sprite::validate(&render_scene)?;
            if self != Self::camera_profile(&snapshot.scene) {
                return Err("Sprite count or sorting does not match the selected profile".into());
            }
        }
        if self == Self::SpriteStack { game_render_objects::validate(&snapshot.scene)?; if !snapshot.scene.runtime_ui.controls.is_empty()&&!game_render_objects::selection(&snapshot.scene)?.is_empty(){return Err("Managed UI controls require base Sprite pass".into())} }
        super::game_mesh::selection(&render_scene)?;
        let mut cameras = 0;
        for node in render_scene.nodes() {
            if node.prefab.is_some() {
                return Err("Managed game profiles do not support prefab links".into());
            }
            for component in &node.components {
                if self != Self::ComponentFree && component.type_id == super::game_mesh::TYPE { continue; }
                if self == Self::SpriteStack && component.type_id == game_render_objects::TYPE {
                    continue;
                }
                if self.uses_sprites() && matches!(component.type_id.as_str(), "cc.UITransform" | "cc.Sprite" | "cc.Sorting2D") {
                    continue;
                }
                if self == Self::ComponentFree || component.type_id != "cc.Camera"
                    || !component.enabled || node.id == snapshot.scene.root {
                    return Err("Unsupported component for managed game profile".into());
                }
                cameras += 1;
                if cameras > 1 {
                    return Err("Managed game Camera profile requires exactly one camera".into());
                }
                // The owner and its entire ancestor chain must be active.
                let mut parent = Some(node.id);
                for _ in 0..snapshot.scene.len() {
                    let Some(id) = parent else { break };
                    let ancestor = snapshot.scene.node(id).ok_or("Missing camera ancestor")?;
                    if !ancestor.active { return Err("Camera owner hierarchy must be active".into()); }
                    parent = ancestor.parent;
                }
                if parent.is_some() { return Err("Invalid camera ancestor chain".into()); }
                let get = |name| component.get(name);
                if !matches!(get("projection"), Some(Value::Enum(0 | 1)))
                    || !matches!(get("clearFlags"), Some(Value::Enum(7)))
                    || !matches!(get("clearColor"), Some(Value::Color(_)))
                    || !matches!(get("visibility"), Some(Value::Int(mask)) if u32::try_from(*mask).is_ok()) {
                    return Err("Camera requires explicit projection, solid clear, RGBA and u32 visibility".into());
                }
                match (get("near"), get("far")) {
                    (Some(Value::Float(near)), Some(Value::Float(far)))
                        if near.is_finite() && far.is_finite() && *near > 0. && far > near => {}
                    _ => return Err("Invalid camera clip range".into()),
                }
            }
        }
        if self != Self::ComponentFree && cameras != 1 {
            return Err("Managed game Camera profile requires exactly one camera".into());
        }
        Ok(())
    }
}
const MAX_SCENE: usize = 1024 * 1024;
const MAX_CONFIG: usize = 16 * 1024;
const MAX_LOG: u64 = 4 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(300);

/// Independent authored export; do not reconstruct expected scene bytes
/// from the producer output. Profile selection is explicit and immutable.
struct GameSceneBinding {
    bytes: Vec<u8>,
    design: Design,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Design { width: u32, height: u32 }

impl GameSceneBinding {
    #[cfg(test)]
    fn capture(snapshot: &BuildSnapshot, profile: ManagedGameProfile) -> Result<Self, String> {
        Self::capture_bound(snapshot, profile, None)
    }

    fn capture_bound(snapshot: &BuildSnapshot, profile: ManagedGameProfile, mesh: Option<&super::game_mesh::Source>) -> Result<Self, String> {
        fn dimension(value: f64) -> Result<u32, String> {
            if !value.is_finite() || value.fract() != 0. || !(1. ..=4096.).contains(&value) {
                return Err("Managed game design dimensions must be integers in 1..=4096".into());
            }
            Ok(value as u32)
        }
        let design = Design { width: dimension(snapshot.design.0)?, height: dimension(snapshot.design.1)? };
        profile.validate_scene(snapshot)?;
        let namespace = snapshot.scene_url.clone().unwrap_or_else(|| format!("unsaved:{}", snapshot.scene.name));
        let mut native=super::game_audio::strip(&snapshot.scene);
        let registry = if profile.uses_sprites() {
            super::game_sprite::registry(super::game_sprite::validate(&native)?)
        } else { ProjectRegistry::default() };
        snapshot.scene.animation.validate_targets(&snapshot.scene)?;
        native.animation=Default::default();
        native.runtime_ui=Default::default();
        let mut exported = super::game_mesh::export(&native, &namespace, &registry, mesh)?;
        if !snapshot.scene.animation.is_empty(){
            let mut packet=serde_json::to_value(&snapshot.scene.animation).map_err(|e|e.to_string())?;
            for clip in packet["clips"].as_array_mut().ok_or("Missing animation clips")?{
                for track in clip["tracks"].as_array_mut().ok_or("Missing animation tracks")?{
                    let id=crate::domain::NodeId(track["target"].as_u64().ok_or("Invalid animation target")?);
                    track["target"]=serde_json::json!(crate::domain::asset::runtime_scene_node_uuid(&namespace,id));
                }
            }
            exported.table[0]["animationV1"]=packet;
        }
        if !snapshot.scene.runtime_ui.is_empty(){
            let uuid=|id|crate::domain::asset::runtime_scene_node_uuid(&namespace,id);
            let groups:Vec<_>=snapshot.scene.runtime_ui.groups.iter().map(|g|serde_json::json!({"layout":g.layout,"targets":g.targets.iter().copied().map(uuid).collect::<Vec<_>>()})).collect();
            let slices:Vec<_>=snapshot.scene.runtime_ui.slices.iter().map(|(&id,insets)|serde_json::json!({"target":uuid(id),"insets":insets})).collect();
            let flipbooks:Vec<_>=snapshot.scene.runtime_ui.flipbooks.iter().map(|(&id,atlas)|serde_json::json!({"target":uuid(id),"atlas":atlas})).collect();
            let clips:Vec<_>=snapshot.scene.runtime_ui.clips.iter().map(|(&id,rect)|serde_json::json!({"target":uuid(id),"rect":rect})).collect();
            let controls:Vec<_>=snapshot.scene.runtime_ui.controls.iter().map(|(&id,control)|serde_json::json!({"target":uuid(id),"control":control})).collect();
            let panels:Vec<_>=snapshot.scene.runtime_ui.panels.iter().map(|(&id,panel)|serde_json::json!({"target":uuid(id),"panel":panel})).collect();
            let texts:Vec<_>=snapshot.scene.runtime_ui.texts.iter().map(|(&id,text)|serde_json::json!({"target":uuid(id),"text":text})).collect();
            let switches:Vec<_>=snapshot.scene.runtime_ui.locale_switches.iter().map(|(&id,language)|serde_json::json!({"target":uuid(id),"language":language})).collect();
            let particles:Vec<_>=snapshot.scene.runtime_ui.particles.iter().map(|(&id,p)|serde_json::json!({"target":uuid(id),"emitter":p})).collect();
            let mut packet=serde_json::json!({"version":1,"groups":groups,"slices":slices});
            if !particles.is_empty(){packet["particles"]=serde_json::json!(particles);}
            if !flipbooks.is_empty(){packet["flipbooks"]=serde_json::json!(flipbooks);}
            if !clips.is_empty(){packet["clips"]=serde_json::json!(clips);}
            if !controls.is_empty(){packet["controls"]=serde_json::json!(controls);}
            if !panels.is_empty(){packet["panels"]=serde_json::json!(panels);}
            if !texts.is_empty(){packet["texts"]=serde_json::json!(texts);packet["language"]=serde_json::json!(snapshot.scene.runtime_ui.language.as_deref().unwrap_or("en"));}
            if !switches.is_empty(){packet["locale_switches"]=serde_json::json!(switches);}
            exported.table[0]["uiV1"]=packet;
        }
        if !snapshot.runtime_systems.is_empty(){exported.table[0]["systemsV1"]=serde_json::to_value(&snapshot.runtime_systems).map_err(|e|e.to_string())?;}
        if let Some(audio)=super::game_audio::describe(snapshot,&namespace)?{exported.table[0]["audioV1"]=serde_json::to_value(audio).map_err(|e|e.to_string())?;}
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
fn verify_profile(artifacts: &VerifiedGameArtifacts, design: Design, profile: ManagedGameProfile) -> Result<(), String> {
    let bytes = artifacts.asset("config.json").ok_or("Missing game config")?;
    if bytes.len() > MAX_CONFIG { return Err("Game config exceeds budget".into()); }
    let config: StageConfig = serde_json::from_slice(bytes).map_err(|_| "Invalid managed game config")?;
    if config.version != 1 || config.profile != profile.id() || config.design != design {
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
    mesh: Option<super::game_mesh::Source>,
    sprite: Option<super::game_sprite::SpriteSource>,
    material: Option<super::game_material::MaterialSource>,
    audio:Option<super::game_audio::AudioPacket>,
    renderer_project: Option<(PathBuf, Vec<crate::domain::asset::AssetInfo>)>,
    clipping:Option<crate::domain::feature_profiles::Snapshot>,
    full_baseline:bool,
}

impl TrustedGameStage {
    pub fn new(node: PathBuf, engine: PathBuf) -> Result<Self, String> {
        if !node.is_absolute() || !engine.is_absolute() {
            return Err("Managed game stage requires absolute trusted Node and Engine paths".into());
        }
        Ok(Self { node, engine, mesh: None, sprite: None, material: None, audio:None, renderer_project: None, clipping:None,full_baseline:false })
    }

    pub fn from_host_environment() -> Result<Self, String> {
        let required = |name: &str| std::env::var_os(name).map(PathBuf::from)
            .ok_or_else(|| format!("Configure {name} with an absolute trusted host path"));
        Self::new(required("COCOS_MANAGED_GAME_NODE")?, required("COCOS_MANAGED_GAME_ENGINE")?)
    }

    fn check_tools(&self, profile: ManagedGameProfile) -> Result<PathBuf, String> {
        let script = self.engine.join("scripts/managed-game/stage.mjs");
        if !self.node.is_file() || !self.engine.is_dir() || !script.is_file() {
            return Err("Missing trusted managed game Node, Engine or stage script".into());
        }
        self.check_contract("managed-game-stage-v1.md", CONTRACT)?;
        if profile == ManagedGameProfile::SpriteStack {
            self.check_contract("managed-game-camera-sprites-v1.md",
                include_str!("../../docs/contracts/managed-game-camera-sprites-v1.md"))?;
        }
        if profile.uses_sprites() {
            self.check_contract("managed-game-camera-sprite-v1.md",
                include_str!("../../docs/contracts/managed-game-camera-sprite-v1.md"))?;
        }
        if profile != ManagedGameProfile::ComponentFree {
            self.check_contract("managed-game-camera-profile-v1.md", CAMERA_CONTRACT)?;
        }
        Ok(script)
    }

    fn check_contract(&self, name: &str, expected: &str) -> Result<(), String> {
        let actual = read_plain(&self.engine.join("docs/contracts").join(name), 16 * 1024)
            .map_err(|_| format!("Missing compatible managed game contract: {name}"))?;
        let actual = std::str::from_utf8(&actual).map_err(|_| format!("Invalid managed game contract: {name}"))?;
        if actual.replace("\r\n", "\n") != expected.replace("\r\n", "\n") {
            return Err(format!("Incompatible managed game contract: {name}"));
        }
        Ok(())
    }

    /// No project build directory or published output is touched by this
    /// adapter. Trusted compiler runs with separate input/logs and fresh
    /// asset output; cancellation remains enabled through verification.
    pub fn prepare(&self, snapshot: &BuildSnapshot, control: &BuildControl) -> Result<VerifiedGameArtifacts, String> {
        self.prepare_with_profile(snapshot, control, ManagedGameProfile::ComponentFree)
    }

    pub fn prepare_with_profile(&self, snapshot: &BuildSnapshot, control: &BuildControl, profile: ManagedGameProfile) -> Result<VerifiedGameArtifacts, String> {
        self.prepare_with_profile_mode(snapshot,control,profile,false)
    }
    fn prepare_with_profile_mode(&self,snapshot:&BuildSnapshot,control:&BuildControl,profile:ManagedGameProfile,release:bool)->Result<VerifiedGameArtifacts,String>{
        control.advance(BuildStage::NativePreflight)?;
        let binding = GameSceneBinding::capture_bound(snapshot, profile, self.mesh.as_ref())?;
        let script = self.check_tools(profile)?;
        if self.audio.is_some(){self.check_contract("managed-game-audio-v1.md",include_str!("../../docs/contracts/managed-game-audio-v1.md"))?;}
        if !snapshot.scene.runtime_ui.is_empty(){self.check_contract("managed-game-ui-v1.md",include_str!("../../docs/contracts/managed-game-ui-v1.md"))?;}
        if !snapshot.scene.animation.is_empty(){self.check_contract("managed-game-animation-v1.md",include_str!("../../docs/contracts/managed-game-animation-v1.md"))?;self.check_contract("managed-game-animation-v2.md",include_str!("../../docs/contracts/managed-game-animation-v2.md"))?;}
        control.checkpoint()?;
        let run = RunDirectory::create()?;
        let root = run.0.canonicalize().map_err(|e| e.to_string())?;
        let scene_path = root.join("native-scene.json");
        fs::write(&scene_path, &binding.bytes).map_err(|e| e.to_string())?;
        let render_scene=super::game_audio::strip(&snapshot.scene);
        let audio_path=root.join("audio.wavpack");
        let audio=self.audio.as_ref().map(|a|a.packet(snapshot,control)).transpose()?;
        if audio.is_some()!=super::game_audio::describe(snapshot,"validate")?.is_some(){return Err("Missing managed audio binding".into())}
        if let Some(bytes)=&audio{fs::write(&audio_path,bytes).map_err(|e|e.to_string())?;}
        let material_path = root.join("sprite-material.json");
        let material = self.material.as_ref()
            .map(|source| source.packet(&render_scene, control)).transpose()?;
        if material.is_none() != game_render_objects::selection(&snapshot.scene)?.is_empty() {
            return Err("Render Objects Material binding mismatch".into());
        }
        if let Some(bytes) = &material {
            fs::write(&material_path, bytes).map_err(|e| e.to_string())?;
        }
        let sprite_path = root.join("sprite.rgba");
        let sprite = if profile.uses_sprites() {
            let source = self.sprite.as_ref().ok_or("Missing Sprite asset binding")?;
            let packet = match material.as_deref() {
                Some(data) => source.with_samplers(&render_scene, &super::game_material::texture_ids(data)?, control)?,
                None => source.packet(&render_scene, control)?,
            };
            fs::write(&sprite_path, &packet).map_err(|e| e.to_string())?;
            Some(packet)
        } else { None };
        let feature_path=root.join("fc3-profile.json");
        let feature_ts=if let Some(s)=&self.clipping{
            fs::write(&feature_path,s.raw.as_bytes()).map_err(|e|e.to_string())?;
            let p=PathBuf::from(std::env::var_os("COCOS_SEMANTIC_TYPESCRIPT").ok_or("FC3 requires trusted TypeScript")?);
            if !p.is_absolute()||!p.exists(){return Err("Invalid FC3 trusted TypeScript path".into())}
            Some(p)
        }else{None};
        let stdout = root.join("stage.stdout");
        let stderr = root.join("stage.stderr");
        control.advance(BuildStage::WritingArtifacts)?;
        let artifacts = prepare_game_artifacts(&binding.bytes, control, |assets| {
            let assets = assets.canonicalize().map_err(|e| e.to_string())?;
            control.checkpoint()?;
            let mut command = Command::new(&self.node);
            command.arg(&script).arg(&scene_path).arg(&assets)
                .arg(binding.design.width.to_string()).arg(binding.design.height.to_string());
            if sprite.is_some() {
                let option = if profile == ManagedGameProfile::SpriteStack { "--camera-sprites" } else { "--camera-sprite" };
                command.arg(option).arg(&sprite_path);
                if material.is_some() { command.arg("--material").arg(&material_path); }
            } else if profile == ManagedGameProfile::SingleCamera {
                command.arg("--camera");
            }
            if audio.is_some(){command.arg("--audio").arg(&audio_path);}
            if let Some(ts)=&feature_ts{command.arg("--feature-profile").arg(&feature_path).arg(ts);}
            if self.full_baseline{command.arg("--full-baseline");}
            if release{command.arg("--export-release");}
            let mut child = command.current_dir(&self.engine).stdin(Stdio::null())
                .stdout(File::create(&stdout).map_err(|e| e.to_string())?)
                .stderr(File::create(&stderr).map_err(|e| e.to_string())?)
                .env_remove("NODE_OPTIONS").env_remove("NODE_PATH")
                .spawn().map_err(|e| format!("Start managed game stage: {e}"))?;
            let status = wait_controlled_checked(&mut child, Some(control), if self.clipping.is_some(){Duration::from_secs(600)}else{TIMEOUT}, "Managed game stage", || {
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
        verify_profile(&artifacts, binding.design, profile)?;
        if let Some(s)=&self.clipping{super::feature_physical::verify(&artifacts,s,self.full_baseline)?;}
        else if artifacts.asset("fc3-receipt.json").is_some(){return Err("Unrequested FC3 physical output".into())}
        if artifacts.asset("audio.wavpack")!=audio.as_deref()||artifacts.asset("runtime-audio.mjs").is_some()!=audio.is_some(){return Err("Staged audio packet/module mismatch".into())}
        if artifacts.asset("runtime-systems.mjs").is_some()!=!snapshot.runtime_systems.is_empty(){return Err("Staged runtime systems module mismatch".into())}
        if artifacts.asset("animation.mjs").is_some()!=!snapshot.scene.animation.is_empty(){return Err("Staged animation runtime mismatch".into())}
        if artifacts.asset("sprite-material.json") != material.as_deref()
            || artifacts.asset("sprite-pass.json").is_some() != material.is_some() {
            return Err("Staged Material differs from the verified snapshot".into());
        }
        if artifacts.asset("sprite.rgba") != sprite.as_deref() {
            return Err("Staged Sprite differs from the independently decoded PNG".into());
        }
        control.checkpoint()?;
        Ok(artifacts)
    }
}

#[cfg(all(test, any(target_os = "linux", windows)))]
pub(crate) use tests::generic_camera_snapshot;

#[cfg(any(test, windows, target_os = "linux"))]
impl TrustedGameStage {
    /// Only explicit host configuration may select tools. File checks and
    /// contract reads stay on the worker, never on the egui thread.
    pub(crate) fn editor_tools(snapshot: &BuildSnapshot, root: &Path,
        assets: &[crate::domain::asset::AssetInfo]) -> Result<Self, String> {
        let renderer = super::game_renderer_asset::selection(&snapshot.scene)?;
        let profile = ManagedGameProfile::camera_profile(&snapshot.scene);
        if renderer.is_none() { profile.validate_scene(snapshot)?; }
        let mut stage = Self::from_host_environment()?;
        if renderer.is_some() {
            // Metadata only: the selected file is bound once on the worker.
            stage.renderer_project = Some((root.to_owned(), assets.to_vec()));
        } else {
            stage.capture_inputs(snapshot, profile, root, assets)?;
        }
        let chrome = std::env::var_os("COCOS_MANAGED_GAME_CHROME").map(PathBuf::from)
            .filter(|p| p.is_absolute());
        if chrome.is_none() {
            return Err("Configure COCOS_MANAGED_GAME_CHROME with an absolute Chrome path".into());
        }
        Ok(stage)
    }

    pub(crate) fn prepare_export(snapshot:BuildSnapshot,root:&Path,assets:&[crate::domain::asset::AssetInfo],release:bool,control:&BuildControl)->Result<VerifiedGameArtifacts,String>{
        Self::prepare_export_with_features(snapshot,root,assets,release,control,None,false)
    }
    pub(crate) fn prepare_export_with_features(mut snapshot:BuildSnapshot,root:&Path,assets:&[crate::domain::asset::AssetInfo],release:bool,control:&BuildControl,clipping:Option<crate::domain::feature_profiles::Snapshot>,full_baseline:bool)->Result<VerifiedGameArtifacts,String>{
        let mut stage=Self::from_host_environment()?;
        stage.clipping=clipping;stage.full_baseline=full_baseline;
        if full_baseline&&stage.clipping.is_none(){return Err("FC6 full baseline requires checked clipping profile".into())}
        stage.check_contract("managed-game-export-v1.md",include_str!("../../docs/contracts/managed-game-export-v1.md"))?;
        if !snapshot.runtime_systems.is_empty(){stage.check_contract("managed-game-systems-v1.md",include_str!("../../docs/contracts/managed-game-systems-v1.md"))?;}
        if super::game_renderer_asset::selection(&snapshot.scene)?.is_some(){
            snapshot.scene=super::game_renderer_asset::lower(&snapshot.scene,root,assets)?;
        }
        let profile=ManagedGameProfile::camera_profile(&snapshot.scene);
        profile.validate_scene(&snapshot)?;
        stage.capture_inputs(&snapshot,profile,root,assets)?;
        stage.prepare_with_profile_mode(&snapshot,control,profile,release)
    }

    fn capture_inputs(&mut self, snapshot: &BuildSnapshot, profile: ManagedGameProfile,
        root: &Path, assets: &[crate::domain::asset::AssetInfo]) -> Result<(), String> {
        let render_scene=super::game_audio::strip(&snapshot.scene);
        self.audio=super::game_audio::AudioPacket::resolve(snapshot,root,assets)?;
        self.mesh = super::game_mesh::Source::resolve(&render_scene, root, assets)?;
        if profile.uses_sprites() {
            self.material = super::game_material::MaterialSource::resolve(&render_scene, root, assets)?;
            self.sprite = Some(super::game_sprite::SpriteSource::resolve(&render_scene, root, assets)?);
        }
        Ok(())
    }

    #[cfg(any(target_os = "linux", windows))]
    pub(crate) fn run_editor_camera(self, snapshot: BuildSnapshot,worker:super::managed_game_worker::GameWorkerContext)
        ->Result<crate::application::managed_game_lifecycle::GameShutdownOutcome,crate::application::managed_game_lifecycle::GameFailure>{
        self.run_editor_camera_mode(snapshot,worker,super::game_live_qualification::CameraQualification::EditorCamera)
    }
    #[cfg(any(target_os = "linux", windows))]
    pub(crate) fn run_material_preview(self, snapshot: BuildSnapshot, worker: super::managed_game_worker::GameWorkerContext)
        -> Result<crate::application::managed_game_lifecycle::GameShutdownOutcome, crate::application::managed_game_lifecycle::GameFailure> {
        self.run_editor_camera_mode(snapshot, worker, super::game_live_qualification::CameraQualification::MaterialPreview)
    }
    #[cfg(any(target_os = "linux", windows))]
    pub(crate) fn run_debug_game(self,snapshot:BuildSnapshot,worker:super::managed_game_worker::GameWorkerContext)
        ->Result<crate::application::managed_game_lifecycle::GameShutdownOutcome,crate::application::managed_game_lifecycle::GameFailure>{
        self.run_editor_camera_mode(snapshot,worker,super::game_live_qualification::CameraQualification::GameDebug)
    }
    #[cfg(any(target_os = "linux", windows))]
    pub(crate) fn run_scene_camera(self, snapshot: BuildSnapshot,worker:super::managed_game_worker::GameWorkerContext)
        ->Result<crate::application::managed_game_lifecycle::GameShutdownOutcome,crate::application::managed_game_lifecycle::GameFailure>{
        self.run_editor_camera_mode(snapshot,worker,super::game_live_qualification::CameraQualification::SceneCamera)
    }
    #[cfg(any(target_os = "linux", windows))]
    fn run_editor_camera_mode(mut self, mut snapshot: BuildSnapshot,
        worker: super::managed_game_worker::GameWorkerContext,mode:super::game_live_qualification::CameraQualification)
        -> Result<crate::application::managed_game_lifecycle::GameShutdownOutcome,
            crate::application::managed_game_lifecycle::GameFailure>
    {
        use super::game_live_qualification::LeasePolicy;
        use crate::application::managed_game_lifecycle::{GameFailure, GameShutdownOutcome};
        if worker.cancelled() { return Ok(GameShutdownOutcome::CancelledBeforeLaunch); }
        if mode==super::game_live_qualification::CameraQualification::SceneCamera{snapshot.scene.animation=Default::default();snapshot.scene.runtime_ui.groups.clear();snapshot.scene.runtime_ui.flipbooks.clear();snapshot.scene.runtime_ui.controls.clear();snapshot.scene.runtime_ui.texts.clear();snapshot.scene.runtime_ui.locale_switches.clear();snapshot.scene.runtime_ui.language=None;snapshot.scene.runtime_ui.particles.clear();}
        if let Some((root, assets)) = self.renderer_project.take() {
            snapshot.scene = super::game_renderer_asset::lower(&snapshot.scene, &root, &assets)
                .map_err(|_| GameFailure::RendererAsset)?;
            let profile = ManagedGameProfile::camera_profile(&snapshot.scene);
            profile.validate_scene(&snapshot).map_err(|_| GameFailure::RendererAsset)?;
            self.capture_inputs(&snapshot, profile, &root, &assets).map_err(|_| GameFailure::RendererAsset)?;
        }
        self.check_contract("managed-game-editor-camera-v1.md",
            include_str!("../../docs/contracts/managed-game-editor-camera-v1.md"))
            .map_err(|_| crate::application::managed_game_lifecycle::GameFailure::Protocol)?;
        self.check_contract("managed-game-camera-frame-v1.md",
            include_str!("../../docs/contracts/managed-game-camera-frame-v1.md"))
            .map_err(|_| crate::application::managed_game_lifecycle::GameFailure::Protocol)?;
        self.check_contract("managed-game-camera-stream-v1.md",
            include_str!("../../docs/contracts/managed-game-camera-stream-v1.md"))
            .map_err(|_| crate::application::managed_game_lifecycle::GameFailure::Protocol)?;
        self.check_contract("managed-game-camera-input-v1.md",
            include_str!("../../docs/contracts/managed-game-camera-input-v1.md"))
            .map_err(|_| crate::application::managed_game_lifecycle::GameFailure::Protocol)?;
        self.check_contract("managed-game-camera-pilot-v1.md",
            include_str!("../../docs/contracts/managed-game-camera-pilot-v1.md"))
            .map_err(|_| crate::application::managed_game_lifecycle::GameFailure::Protocol)?;
        if !snapshot.runtime_systems.is_empty(){
            self.check_contract("managed-game-systems-v1.md",include_str!("../../docs/contracts/managed-game-systems-v1.md")).map_err(|_|GameFailure::Protocol)?;
        }
        if mode==super::game_live_qualification::CameraQualification::GameDebug{
            self.check_contract("managed-game-debug-v1.md",include_str!("../../docs/contracts/managed-game-debug-v1.md")).map_err(|_|GameFailure::Protocol)?;
        }
        if mode==super::game_live_qualification::CameraQualification::SceneCamera{
            self.check_contract("managed-game-scene-navigation-v1.md",include_str!("../../docs/contracts/managed-game-scene-navigation-v1.md"))
                .map_err(|_| GameFailure::Protocol)?;
        }
        self.run_camera_qualification(snapshot, worker, |_| {}, mode, LeasePolicy::Maintain)
    }


    /// The real stage and host run off-thread under the same worker session.
    /// Build errors are not converted to cancellation success: the existing
    /// string error does not prove compiler cleanup succeeded.
    fn run_camera_qualification(self, snapshot: BuildSnapshot,
        mut context: super::managed_game_worker::GameWorkerContext,
        before_challenge: impl FnOnce(&super::managed_game_worker::GameWorkerContext),
        mode: super::game_live_qualification::CameraQualification,
        lease_policy: super::game_live_qualification::LeasePolicy)
        -> Result<crate::application::managed_game_lifecycle::GameShutdownOutcome,
            crate::application::managed_game_lifecycle::GameFailure>
    {
        use crate::application::managed_game_lifecycle::{GameFailure, GameShutdownOutcome};
        if context.cancelled() { return Ok(GameShutdownOutcome::CancelledBeforeLaunch); }
        let profile = if self.sprite.is_some() { ManagedGameProfile::camera_profile(&snapshot.scene) } else { ManagedGameProfile::SingleCamera };
        let artifacts = self.prepare_with_profile(&snapshot, context.build_control(), profile)
            .map_err(|_| GameFailure::Build)?;
        if !context.stage_verified(&artifacts)? { return Ok(GameShutdownOutcome::CancelledBeforeLaunch); }
        super::game_live_qualification::run_worker_host(&self.node, &self.engine, &artifacts, &mut context, before_challenge, mode, lease_policy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Scene, Component, ComponentId, Color, Vec3};

    fn snapshot() -> BuildSnapshot {
        let mut scene = Scene::new("Managed Game");
        scene.create_node(scene.root, "Player", None).unwrap();
        BuildSnapshot { audio_mixer:Default::default(), runtime_systems:Default::default(),
            project_name: "game".into(), scene, scene_url: Some("db://assets/main.scene".into()),
            design: (640., 480.), interfaces: Default::default(), implementations: Default::default(),
        }
    }

    #[test]
    fn independent_binding_is_deterministic_and_tracks_authored_graph() {
        let mut snapshot = snapshot();
        let first = GameSceneBinding::capture(&snapshot, ManagedGameProfile::ComponentFree).unwrap();
        assert_eq!(first.bytes, GameSceneBinding::capture(&snapshot, ManagedGameProfile::ComponentFree).unwrap().bytes);
        let id = snapshot.scene.nodes().find(|n| n.id != snapshot.scene.root).unwrap().id;
        snapshot.scene.node_mut(id).unwrap().position = Vec3::new(42., 0., 0.);
        assert_ne!(first.bytes, GameSceneBinding::capture(&snapshot, ManagedGameProfile::ComponentFree).unwrap().bytes);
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
        assert!(GameSceneBinding::capture(&snapshot, ManagedGameProfile::ComponentFree).is_err());
        snapshot.scene.node_mut(id).unwrap().components.clear();
        snapshot.scene.node_mut(id).unwrap().tag = "Player".into();
        assert!(GameSceneBinding::capture(&snapshot, ManagedGameProfile::ComponentFree).is_err());
        snapshot.scene.node_mut(id).unwrap().tag.clear();
        for invalid in [0., 4097., 1.5, f64::NAN, f64::INFINITY] {
            snapshot.design.0 = invalid;
            assert!(GameSceneBinding::capture(&snapshot, ManagedGameProfile::ComponentFree).is_err());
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
        assert!(stage.check_tools(ManagedGameProfile::ComponentFree).is_err());
        fs::write(&path, "wrong contract").unwrap();
        assert!(stage.check_tools(ManagedGameProfile::ComponentFree).is_err());
        fs::write(&path, vec![b'a'; 16 * 1024 + 1]).unwrap();
        assert!(stage.check_tools(ManagedGameProfile::ComponentFree).is_err());
        fs::write(&path, CONTRACT.replace("\r\n", "\n").replace("\n", "\r\n")).unwrap();
        assert_eq!(stage.check_tools(ManagedGameProfile::ComponentFree).unwrap(), script);
        assert!(stage.check_tools(ManagedGameProfile::SingleCamera).is_err());
        let camera_path = engine.join("docs/contracts/managed-game-camera-profile-v1.md");
        fs::write(&camera_path, "wrong camera contract").unwrap();
        assert!(stage.check_tools(ManagedGameProfile::SingleCamera).is_err());
        fs::write(&camera_path, CAMERA_CONTRACT).unwrap();
        assert_eq!(stage.check_tools(ManagedGameProfile::SingleCamera).unwrap(), script);
        let control = BuildControl::default();
        control.cancel();
        assert!(stage.prepare(&snapshot(), &control).is_err());
    }

    #[test]
    fn profile_verification_rejects_resealed_wrong_design_profile_and_entry() {
        let design = Design { width: 640, height: 480 };
        let scene = b"[]";
        for (profile, width, entry, valid) in [
            (ManagedGameProfile::ComponentFree.id(), 640, "/engine/cc.js", true),
            ("physics-debug", 640, "/engine/cc.js", false),
            (ManagedGameProfile::SingleCamera.id(), 640, "/engine/cc.js", false),
            (ManagedGameProfile::ComponentFree.id(), 320, "/engine/cc.js", false),
            (ManagedGameProfile::ComponentFree.id(), 640, "/engine/missing.js", false),
            (ManagedGameProfile::ComponentFree.id(), 640, "/game-entry.mjs", false),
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
            assert_eq!(verify_profile(&artifacts, design, ManagedGameProfile::ComponentFree).is_ok(), valid);
            assert_eq!(verify_profile(&artifacts, design, ManagedGameProfile::SingleCamera).is_ok(),
                profile == ManagedGameProfile::SingleCamera.id());
        }
    }

    fn mesh_sample() -> (BuildSnapshot, PathBuf, Vec<crate::domain::asset::AssetInfo>) {
        use crate::domain::asset::{AssetInfo, uuid_for_url};
        let mut sample = snapshot();
        sample.scene = serde_json::from_str(include_str!("../../sample-project/assets/scenes/runtime-mesh.scene")).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("sample-project");
        let assets = [("crystal.mesh", "model"), ("crystal.mtl", "material")].map(|(name, kind)| {
            let url = format!("db://assets/{name}");
            AssetInfo { uuid: uuid_for_url(&url), url, name: name.into(), asset_type: kind.into(),
                is_dir: false, size: 0, children: Vec::new(), sub_type: None, editor_only: false }
        });
        (sample, root, assets.to_vec())
    }

    #[test]
    fn mesh_capture_binds_only_indexed_runtime_assets_and_preserves_scene() {
        use crate::infrastructure::game_mesh::Source;
        let (mut sample, root, mut assets) = mesh_sample();
        let profile = ManagedGameProfile::SingleCamera;
        let source = Source::resolve(&sample.scene, &root, &assets).unwrap().unwrap();
        let capture = |s: &BuildSnapshot| GameSceneBinding::capture_bound(s, profile, Some(&source));
        let table: serde_json::Value = serde_json::from_slice(&capture(&sample).unwrap().bytes).unwrap();
        let packet = &table[0]["meshV1"];
        assert_eq!(packet["child"], 1);
        assert_eq!(packet["mesh"]["uuid"], assets[0].uuid);
        assert_eq!(packet["material"]["tint"], serde_json::json!([255, 128, 255]));
        assert!(sample.scene.nodes().any(|n| n.component("cc.MeshRenderer").is_some()));
        assert!(GameSceneBinding::capture(&sample, profile).is_err());
        assert!(Source::resolve(&sample.scene, &root, &assets[..1]).is_err());
        assets.push(assets[0].clone());
        assert!(Source::resolve(&sample.scene, &root, &assets).is_err());
        assets.pop();
        let original = assets[1].url.clone();
        assets[1].url = "db://assets/other.mtl".into();
        assert!(Source::resolve(&sample.scene, &root, &assets).is_err());
        assets[1].url = original;
        assets[1].editor_only = true;
        assert!(Source::resolve(&sample.scene, &root, &assets).is_err());
        sample.scene.node_mut(sample.scene.root).unwrap().children.reverse();
        assert!(capture(&sample).is_err());
    }

    #[test]
    #[ignore = "requires paired Engine, Node and Chromium"]
    fn actual_managed_mesh_host() {
        use crate::infrastructure::game_live_qualification::{CameraQualification, qualify_owned_host};
        let (sample, root, assets) = mesh_sample();
        let profile = ManagedGameProfile::SingleCamera;
        let mut stage = TrustedGameStage::from_host_environment().unwrap();
        stage.capture_inputs(&sample, profile, &root, &assets).unwrap();
        let artifacts = stage.prepare_with_profile(&sample, &BuildControl::default(), profile).unwrap();
        assert!(artifacts.asset("camera-mesh.mjs").is_some());
        qualify_owned_host(&stage.node, &stage.engine, &artifacts, CameraQualification::Authored).unwrap();
    }

    fn mixed_sample() -> (BuildSnapshot, PathBuf, Vec<crate::domain::asset::AssetInfo>) {
        use crate::domain::asset::{AssetInfo, uuid_for_url};
        let (mut sample, root, mut assets) = mesh_sample();
        sample.scene = serde_json::from_str(include_str!("../../sample-project/assets/scenes/runtime-mixed-opaque.scene")).unwrap();
        let url = "db://assets/panel.png".to_string();
        assets.push(AssetInfo {
            uuid: uuid_for_url(&url), url, name: "panel.png".into(), asset_type: "texture".into(),
            is_dir: false, size: 0, children: Vec::new(), sub_type: None, editor_only: false,
        });
        (sample, root, assets)
    }

    #[test]
    fn mixed_scene_preserves_mesh_owner_and_authored_stencil_events() {
        let (sample, root, assets) = mixed_sample();
        let profile = ManagedGameProfile::camera_profile(&sample.scene);
        assert_eq!(profile, ManagedGameProfile::SpriteStack);
        let source = crate::infrastructure::game_mesh::Source::resolve(&sample.scene, &root, &assets).unwrap();
        let binding = GameSceneBinding::capture_bound(&sample, profile, source.as_ref()).unwrap();
        let table: Vec<serde_json::Value> = serde_json::from_slice(&binding.bytes).unwrap();
        let child = table[0]["meshV1"]["child"].as_u64().unwrap() as usize;
        let index = table[1]["_children"][child]["__id__"].as_u64().unwrap() as usize;
        assert_eq!(table[index]["_name"], "Crystal");
        assert_eq!(table.iter().filter(|item| item["__type__"] == "cc.Sprite").count(), 3);
        let stack = &table[0]["renderObjectsV2"];
        assert_eq!(stack[0]["event"], "afterOpaque");
        assert_eq!(stack[1]["event"], "beforeOpaque");
        for pass in stack.as_array().unwrap() {
            assert_eq!(pass["settings"]["stencil"], 1);
            assert_eq!(pass["settings"]["writer"], 1 << 30);
        }
    }

    #[test]
    #[ignore = "requires paired Engine, Node and Chromium"]
    fn actual_mixed_camera_pixels() {
        qualify_scene(mixed_sample(), ManagedGameProfile::SpriteStack, "qualify-mixed.mjs");
    }

    fn crystal_sample(scene: &str) -> (BuildSnapshot, PathBuf, Vec<crate::domain::asset::AssetInfo>) {
        use crate::domain::asset::{AssetInfo, uuid_for_url};
        let (mut sample, root, mut assets) = mesh_sample();
        sample.scene = serde_json::from_str(scene).unwrap();
        let url = "db://assets/jade.mtl".to_string();
        assets.push(AssetInfo {
            uuid: uuid_for_url(&url), url, name: "jade.mtl".into(), asset_type: "material".into(),
            is_dir: false, size: 0, children: Vec::new(), sub_type: None, editor_only: false,
        });
        (sample, root, assets)
    }

    fn shared_sample() -> (BuildSnapshot, PathBuf, Vec<crate::domain::asset::AssetInfo>) {
        let (mut sample, root, assets) = crystal_sample(include_str!("../../sample-project/assets/scenes/runtime-shared-mesh.scene"));
        sample.scene_url = Some("db://assets/scenes/runtime-shared-mesh.scene".into());
        (sample, root, assets)
    }

    fn depth_sample() -> (BuildSnapshot, PathBuf, Vec<crate::domain::asset::AssetInfo>) {
        crystal_sample(include_str!("../../sample-project/assets/scenes/runtime-opaque-depth.scene"))
    }

    #[test]
    fn depth_scene_preserves_shared_geometry_materials_and_separated_depths() {
        use crate::infrastructure::game_mesh::Source;
        let (sample, root, assets) = depth_sample();
        let source = Source::resolve(&sample.scene, &root, &assets).unwrap();
        let binding = GameSceneBinding::capture_bound(
            &sample, ManagedGameProfile::SingleCamera, source.as_ref(),
        ).unwrap();
        let table: serde_json::Value = serde_json::from_slice(&binding.bytes).unwrap();
        let packet = &table[0]["meshV2"];
        assert_eq!(packet["meshes"].as_array().unwrap().len(), 1);
        assert_eq!(packet["materials"].as_array().unwrap().len(), 2);
        let bindings = packet["bindings"].as_array().unwrap();
        assert_eq!(bindings.len(), 2);
        let expected = [("Blue", -1.2, 4.0), ("Jade", 1.2, -4.0)];
        for (i, (name, x, z)) in expected.into_iter().enumerate() {
            let item = &bindings[i];
            assert_eq!(item["mesh"], assets[0].uuid);
            assert_eq!(item["material"], assets[i + 1].uuid);
            let child = item["child"].as_u64().unwrap() as usize;
            let index = table[1]["_children"][child]["__id__"].as_u64().unwrap() as usize;
            let owner = &table[index];
            assert_eq!(owner["_name"], name);
            assert!((owner["_lpos"]["x"].as_f64().unwrap() - x).abs() < 1e-5);
            assert_eq!(owner["_lpos"]["z"].as_f64().unwrap(), z);
        }
    }

    #[test]
    #[ignore = "requires paired Engine, Node and Chromium"]
    fn actual_opaque_depth_order() {
        qualify_scene(depth_sample(), ManagedGameProfile::SingleCamera, "qualify-depth.mjs");
    }

    #[test]
    fn shared_scene_exports_unique_assets_in_child_order() {
        use crate::infrastructure::game_mesh::Source;
        let (sample, root, assets) = shared_sample();
        let source = Source::resolve(&sample.scene, &root, &assets).unwrap();
        let binding = GameSceneBinding::capture_bound(&sample, ManagedGameProfile::SingleCamera, source.as_ref()).unwrap();
        let table: serde_json::Value = serde_json::from_slice(&binding.bytes).unwrap();
        assert!(table[0].get("meshV1").is_none());
        let packet = &table[0]["meshV2"];
        assert_eq!(packet["meshes"].as_array().unwrap().len(), 1);
        assert_eq!(packet["materials"].as_array().unwrap().len(), 2);
        let bindings = packet["bindings"].as_array().unwrap();
        assert_eq!(bindings.len(), 3);
        for (i, item) in bindings.iter().enumerate() {
            assert_eq!(item["child"], i + 1);
            assert_eq!(item["mesh"], assets[0].uuid);
            assert_eq!(item["material"], assets[if i == 1 { 2 } else { 1 }].uuid);
        }
        assert!(Source::resolve(&sample.scene, &root, &assets[..2]).is_err());
    }

    #[test]
    fn hierarchical_mesh_packet_preserves_native_path_and_shared_assets(){
        use crate::infrastructure::game_mesh::Source;
        let (mut sample,root,assets)=shared_sample();
        let group=sample.scene.create_node(sample.scene.root,"Group",None).unwrap();
        sample.scene.reparent(crate::domain::NodeId(6),group,0).unwrap();
        let path=sample.scene.root_path(crate::domain::NodeId(6)).unwrap();assert_eq!(path.len(),2);
        let source=Source::resolve(&sample.scene,&root,&assets).unwrap().unwrap();
        let binding=GameSceneBinding::capture_bound(&sample,ManagedGameProfile::SingleCamera,Some(&source)).unwrap();
        let table:serde_json::Value=serde_json::from_slice(&binding.bytes).unwrap();
        let packet=&table[0]["meshV3"];assert_eq!(packet["meshes"].as_array().unwrap().len(),1);
        assert!(table[0].get("meshV2").is_none());assert!(packet["bindings"].as_array().unwrap().iter().any(|b|b["path"]==serde_json::json!(path)));
        sample.scene.node_mut(group).unwrap().active=false;
        assert!(Source::resolve(&sample.scene,&root,&assets).is_err());
    }

    #[test]
    fn shared_scene_layout_identity_matches_saved_asset() {
        use crate::infrastructure::game_mesh::Source;
        let (sample, root, assets) = shared_sample();
        let source = Source::resolve(&sample.scene, &root, &assets).unwrap();
        let binding = GameSceneBinding::capture_bound(&sample, ManagedGameProfile::SingleCamera, source.as_ref()).unwrap();
        let table: serde_json::Value = serde_json::from_slice(&binding.bytes).unwrap();
        assert_eq!(table[1]["_id"], "5e747522-2bfb-b29f-7c7b-68e0816f4e78");
        for (name, uuid) in [
            ("Left", "5e747022-2bfb-aa20-817b-70bf816f56f7"),
            ("Center", "5e747222-2bfb-ad86-837b-73e5816f5a5d"),
            ("Right", "5e747c22-2bfb-be84-757b-5ddb816f4293"),
        ] {
            let item = table.as_array().unwrap().iter().find(|item| item["_name"] == name).unwrap();
            assert_eq!(item["_id"], uuid);
        }
        // Explicit opt-in fixture export to a new file, not a scene save.
        if let Some(path) = std::env::var_os("COCOS_LAYOUT_FIXTURE_OUTPUT") {
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(path).unwrap();
            file.write_all(&binding.bytes).unwrap();
        }
    }

    fn assert_saved_layout_packet(snapshot: &BuildSnapshot, root: &Path,
        assets: &[crate::domain::asset::AssetInfo]) {
        use crate::infrastructure::{game_mesh::Source, layout_save_fixture::OWNERS};
        let source = Source::resolve(&snapshot.scene, root, assets).unwrap();
        let binding = GameSceneBinding::capture_bound(snapshot, ManagedGameProfile::SingleCamera, source.as_ref()).unwrap();
        let table: serde_json::Value = serde_json::from_slice(&binding.bytes).unwrap();
        assert_eq!(table[1]["_id"], "5e747522-2bfb-b29f-7c7b-68e0816f4e78");
        let packet = &table[0]["meshV2"];
        let bindings = packet["bindings"].as_array().unwrap();
        assert_eq!(bindings.len(), 3, "culled owners must still be staged");
        assert_eq!(packet["meshes"].as_array().unwrap().len(), 1);
        assert_eq!(packet["materials"].as_array().unwrap().len(), 2);
        for ((_, name, uuid, pos), binding) in OWNERS.into_iter().zip(bindings) {
            let child = binding["child"].as_u64().unwrap() as usize;
            let index = table[1]["_children"][child]["__id__"].as_u64().unwrap() as usize;
            let node = &table[index];
            assert_eq!(node["_name"], name);
            assert_eq!(node["_id"], uuid);
            for (axis, expected) in [("x", pos.x), ("y", pos.y), ("z", pos.z)] {
                assert_eq!(node["_lpos"][axis].as_f64(), Some(expected));
            }
        }
    }

    #[test]
    fn saved_layout_cold_reopen_preserves_complete_managed_packet() {
        use crate::infrastructure::layout_save_fixture::LayoutSaveFixture;
        let fixture = LayoutSaveFixture::new();
        let mut ctx = fixture.open();
        let (expected, saved) = fixture.apply_and_save(&mut ctx);
        drop(ctx);
        let fresh = fixture.open();
        fixture.assert_reopened(&fresh, &expected);
        assert_saved_layout_packet(&fresh.capture_build_snapshot(), fixture.root(), &fresh.assets);
        fixture.assert_unchanged(&saved);
    }

    #[test]
    #[ignore = "requires paired Engine, Node and Chromium"]
    fn actual_saved_layout_managed_artifact() {
        use crate::infrastructure::layout_save_fixture::LayoutSaveFixture;
        let fixture = LayoutSaveFixture::new();
        let mut ctx = fixture.open();
        let (expected, saved) = fixture.apply_and_save(&mut ctx);
        drop(ctx);
        let fresh = fixture.open();
        fixture.assert_reopened(&fresh, &expected);
        let snapshot = fresh.capture_build_snapshot();
        assert_saved_layout_packet(&snapshot, fixture.root(), &fresh.assets);
        // Use the exact same receipt-producing path as the other Camera fixtures.
        qualify_scene((snapshot, fixture.root().to_owned(), fresh.assets.clone()),
            ManagedGameProfile::SingleCamera, "qualify-saved-layout.mjs");
        fixture.assert_unchanged(&saved);
    }

    fn moved_mesh_layout_fixture()->(crate::infrastructure::layout_save_fixture::LayoutSaveFixture,crate::application::EditorContext,Vec<u8>,Vec<u8>){
        use crate::infrastructure::layout_save_fixture::LayoutSaveFixture;
        let fixture=LayoutSaveFixture::new();
        let mut ctx=fixture.open();
        let (expected,saved)=fixture.apply_and_save(&mut ctx);
        let old_url="db://assets/crystal.mesh";
        let id=ctx.asset(old_url).unwrap().uuid.clone();
        let before=fs::read(fixture.root().join("assets/crystal.mesh")).unwrap();
        ctx.migrate_asset_identities().unwrap();
        ctx.assets_repo().create_folder("db://assets","Geometry").unwrap();
        let moved=ctx.move_asset(old_url,"db://assets/Geometry").unwrap();
        assert_eq!(moved,"db://assets/Geometry/crystal.mesh");
        drop(ctx);
        let fresh=fixture.open();
        assert_eq!(fresh.asset(&id).unwrap().url,moved);
        assert!(fresh.asset(old_url).is_none());
        fixture.assert_reopened(&fresh,&expected);
        assert_eq!(fixture.bytes(),saved);
        assert_eq!(fs::read(fixture.root().join("assets/Geometry/crystal.mesh")).unwrap(),before);
        (fixture,fresh,saved,before)
    }
    #[test]
    fn moved_mesh_identity_cold_reopen_preserves_managed_packet(){
        let(fixture,fresh,saved,before)=moved_mesh_layout_fixture();
        assert_saved_layout_packet(&fresh.capture_build_snapshot(),fixture.root(),&fresh.assets);
        assert_eq!(fixture.bytes(),saved);
        assert_eq!(fs::read(fixture.root().join("assets/Geometry/crystal.mesh")).unwrap(),before);
    }
    #[test]
    #[ignore = "requires paired Engine, Node and Chromium"]
    fn actual_moved_mesh_identity_managed_artifact(){
        let(fixture,fresh,saved,before)=moved_mesh_layout_fixture();
        let snapshot=fresh.capture_build_snapshot();
        assert_saved_layout_packet(&snapshot,fixture.root(),&fresh.assets);
        qualify_scene((snapshot,fixture.root().to_owned(),fresh.assets.clone()),
            ManagedGameProfile::SingleCamera,"qualify-saved-layout.mjs");
        assert_eq!(fixture.bytes(),saved);
        assert_eq!(fs::read(fixture.root().join("assets/Geometry/crystal.mesh")).unwrap(),before);
    }

    #[test]
    #[ignore = "requires paired Engine, Node and Chromium"]
    fn actual_shared_mesh_lifetime() {
        qualify_scene(shared_sample(), ManagedGameProfile::SingleCamera, "qualify-shared.mjs");
    }

    #[test]
    #[ignore = "requires paired Engine, Node and Chromium"]
    fn actual_shared_frustum_reentry() {
        qualify_scene(shared_sample(), ManagedGameProfile::SingleCamera, "qualify-frustum.mjs");
    }

    fn qualify_scene(
        (sample, root, assets): (BuildSnapshot, PathBuf, Vec<crate::domain::asset::AssetInfo>),
        profile: ManagedGameProfile, script: &str,
    ) {
        let mut stage = TrustedGameStage::from_host_environment().unwrap();
        stage.capture_inputs(&sample, profile, &root, &assets).unwrap();
        let artifacts = stage.prepare_with_profile(&sample, &BuildControl::default(), profile).unwrap();
        let run = RunDirectory::create().unwrap();
        let directory = run.0.join("assets");
        for path in artifacts.files() {
            let dest = directory.join(path);
            fs::create_dir_all(dest.parent().unwrap()).unwrap();
            fs::write(dest, artifacts.asset(path).unwrap()).unwrap();
        }
        let mut child = Command::new(&stage.node)
            .arg(stage.engine.join("scripts/managed-game").join(script))
            .arg(directory).arg(artifacts.identity().receipt_sha256()).arg(artifacts.identity().scene_sha256())
            .env_remove("NODE_OPTIONS").env_remove("NODE_PATH").stdin(Stdio::null())
            .spawn().unwrap();
        let status = wait_controlled_checked(&mut child, None, Duration::from_secs(90),
            "Camera scene verification", || Ok(())).unwrap();
        assert!(status.success(), "Camera scene check failed");
    }

    fn camera_snapshot() -> BuildSnapshot {
        let mut snapshot = snapshot();
        let scene = &mut snapshot.scene;
        let id = scene.create_node(scene.root, "RenderCamera", None).unwrap();
        let component = ComponentId(scene.alloc_id());
        let node = scene.node_mut(id).unwrap();
        node.position = Vec3::new(0., 0., 100.);
        node.components.push(Component {
            id: component, type_id: "cc.Camera".into(), enabled: true,
            props: [
                ("projection", Value::Enum(0)), ("priority", Value::Int(0)),
                ("orthoHeight", Value::Float(10.)), ("near", Value::Float(1.)),
                ("far", Value::Float(1000.)), ("clearFlags", Value::Enum(7)),
                ("visibility", Value::Int(1073741824)),
                ("clearColor", Value::Color(Color::rgba(40, 80, 120, 255))),
            ].into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
        });
        snapshot
    }

    #[test]
    fn camera_profile_is_explicit_and_preserves_native_export() {
        let snapshot = camera_snapshot();
        assert!(GameSceneBinding::capture(&snapshot, ManagedGameProfile::ComponentFree).is_err());
        assert!(GameSceneBinding::capture(&self::snapshot(), ManagedGameProfile::SingleCamera).is_err());
        let binding = GameSceneBinding::capture(&snapshot, ManagedGameProfile::SingleCamera).unwrap();
        let table: Vec<serde_json::Value> = serde_json::from_slice(&binding.bytes).unwrap();
        let index = table.iter().position(|record| record["__type__"] == "cc.Camera").unwrap();
        let camera = &table[index];
        let owner = camera["node"]["__id__"].as_u64().unwrap() as usize;
        assert_eq!(table[owner]["_components"], serde_json::json!([{"__id__": index}]));
        assert_eq!(table[owner]["_name"], "RenderCamera");
        assert_eq!(camera["_color"], serde_json::json!({"__type__":"cc.Color","r":40,"g":80,"b":120,"a":255}));
        assert_eq!(camera["_clearFlags"], 7);
        assert_eq!(binding.bytes, GameSceneBinding::capture(&snapshot, ManagedGameProfile::SingleCamera).unwrap().bytes);
    }

    #[test]
    fn camera_profile_rejects_disabled_duplicate_unsupported_and_invalid_settings() {
        let profile = ManagedGameProfile::SingleCamera;
        let mut snapshot = camera_snapshot();
        let id = snapshot.scene.nodes().find(|n| n.name == "RenderCamera").unwrap().id;
        let node = snapshot.scene.node_mut(id).unwrap();
        node.components[0].enabled = false;
        assert!(GameSceneBinding::capture(&snapshot, profile).is_err());
        let node = snapshot.scene.node_mut(id).unwrap();
        node.components[0].enabled = true;
        node.active = false;
        assert!(GameSceneBinding::capture(&snapshot, profile).is_err());
        let node = snapshot.scene.node_mut(id).unwrap();
        node.active = true;
        let mut second = node.components[0].clone();
        second.id = ComponentId(1000);
        node.components.push(second);
        assert!(GameSceneBinding::capture(&snapshot, profile).is_err());
        snapshot.scene.node_mut(id).unwrap().components.pop();
        for (key, value) in [
            ("near", Value::Float(0.)), ("far", Value::Float(0.5)),
            ("clearFlags", Value::Enum(0)), ("visibility", Value::Int(-1)),
            ("projection", Value::Enum(2)), ("targetTexture", Value::Null),
        ] {
            let mut invalid = camera_snapshot();
            let owner = invalid.scene.nodes().find(|n| n.name == "RenderCamera").unwrap().id;
            invalid.scene.node_mut(owner).unwrap().components[0].props.insert(key.into(), value);
            assert!(GameSceneBinding::capture(&invalid, profile).is_err(), "{key}");
        }
        snapshot.scene.node_mut(id).unwrap().components[0].type_id = "game.Camera".into();
        assert!(GameSceneBinding::capture(&snapshot, profile).is_err());
    }

    #[test]
    #[ignore = "requires actual trusted Engine checkout, locked ccbuild dependencies and Node"]
    fn actual_managed_camera_stage_receipt() {
        let snapshot = camera_snapshot();
        let profile = ManagedGameProfile::SingleCamera;
        let expected = GameSceneBinding::capture(&snapshot, profile).unwrap();
        let stage = TrustedGameStage::from_host_environment().unwrap();
        let artifacts = stage.prepare_with_profile(&snapshot, &BuildControl::default(), profile).unwrap();
        assert_eq!(artifacts.asset("scene.json"), Some(expected.bytes.as_slice()));
        assert_eq!(artifacts.identity().scene_sha256(), format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(&expected.bytes)));
        verify_profile(&artifacts, expected.design, profile).unwrap();
        assert!(verify_profile(&artifacts, expected.design, ManagedGameProfile::ComponentFree).is_err());
        assert!(artifacts.asset("game-receipt.json").is_none());
    }

    #[test]
    #[ignore = "requires actual trusted Engine, ccbuild, Node and live Chromium qualification host"]
    fn actual_rust_owned_live_camera_host() {
        let mut snapshot = camera_snapshot();
        snapshot.scene.name = "ManagedBoot".into();
        let player = snapshot.scene.nodes().find(|n| n.name == "Player").unwrap().id;
        let node = snapshot.scene.node_mut(player).unwrap();
        node.name = "BootProbe".into();
        node.position = Vec3::new(42., 7., 0.);
        let profile = ManagedGameProfile::SingleCamera;
        let control = BuildControl::default();
        let expected = GameSceneBinding::capture(&snapshot, profile).unwrap();
        let stage = TrustedGameStage::from_host_environment().unwrap();
        let artifacts = stage.prepare_with_profile(&snapshot, &control, profile).unwrap();
        assert_eq!(artifacts.asset("scene.json"), Some(expected.bytes.as_slice()));
        verify_profile(&artifacts, expected.design, profile).unwrap();
        use crate::infrastructure::game_live_qualification::{CameraQualification, qualify_owned_host};
        qualify_owned_host(&stage.node, &stage.engine, &artifacts, CameraQualification::Fixture).unwrap();
    }

    pub(crate) fn generic_camera_snapshot() -> BuildSnapshot {
        let mut snapshot = camera_snapshot();
        snapshot.scene.name = "Workshop Level".into();
        snapshot.design = (960., 540.);
        let parent = snapshot.scene.nodes().find(|n| n.name == "Player").unwrap().id;
        let camera = snapshot.scene.nodes().find(|n| n.name == "RenderCamera").unwrap().id;
        snapshot.scene.reparent(camera, parent, 0).unwrap();
        let parent_node = snapshot.scene.node_mut(parent).unwrap();
        parent_node.name = "View".into();
        parent_node.position = Vec3::new(4., 8., 0.);
        let owner = snapshot.scene.node_mut(camera).unwrap();
        owner.name = "View".into();
        owner.position = Vec3::new(-12.5, 6.25, 80.);
        owner.components[0].props.insert("clearColor".into(), Value::Color(Color::rgba(83, 101, 149, 255)));
        snapshot
    }

    #[test]
    #[ignore = "requires COCOS_MANAGED_GAME_NODE and COCOS_MANAGED_GAME_ENGINE"]
    fn paired_material_stack_matches_engine_stage() {
        verify_paired_stack(include_str!("../../sample-project/assets/scenes/runtime-material-stack.scene"));
        verify_paired_stack(include_str!("../../sample-project/assets/scenes/runtime-renderer-asset.scene"));
    }

    fn verify_paired_stack(source: &str) {
        use crate::domain::asset::{AssetInfo, uuid_for_url};
        use crate::infrastructure::{game_material, game_sprite};
        let mut snapshot = generic_camera_snapshot();
        snapshot.scene = serde_json::from_str(source).unwrap();
        let profile = ManagedGameProfile::SpriteStack;
        let stage = TrustedGameStage::from_host_environment().unwrap();
        let script = stage.check_tools(profile).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("sample-project");
        let assets = [
            ("aurora.mtl", "material"), ("prism.mtl", "material"),
            ("aurora.effect", "effect"), ("prism.effect", "effect"),
            ("panel.png", "texture"), ("signal.png", "texture"), ("prism.png", "texture"),
            ("mixed-material.renderer", "renderer"),
        ].map(|(name, kind)| {
            let url = format!("db://assets/{name}");
            AssetInfo { uuid: uuid_for_url(&url), url, name: name.into(), asset_type: kind.into(),
                is_dir: false, size: 0, children: Vec::new(), sub_type: None, editor_only: false }
        });
        snapshot.scene = super::super::game_renderer_asset::lower(&snapshot.scene, &root, &assets).unwrap();
        let scene = &snapshot.scene;
        let control = BuildControl::default();
        let materials = game_material::MaterialSource::resolve(scene, &root, &assets).unwrap().unwrap()
            .packet(scene, &control).unwrap();
        let ids = game_material::texture_ids(&materials).unwrap();
        let sprites = game_sprite::SpriteSource::resolve(scene, &root, &assets).unwrap()
            .with_samplers(scene, &ids, &control).unwrap();
        let run = RunDirectory::create().unwrap();
        let dir = run.0.canonicalize().unwrap();
        fs::write(dir.join("scene.json"), GameSceneBinding::capture(&snapshot, profile).unwrap().bytes).unwrap();
        fs::write(dir.join("sprite-material.json"), materials).unwrap();
        fs::write(dir.join("sprite.rgba"), sprites).unwrap();
        let output = Command::new(&stage.node).current_dir(script.parent().unwrap())
            .args(["--input-type=module", "--eval", include_str!("paired_material_stack.mjs")])
            .arg(dir).arg(crate::domain::render_objects::fixture_event_catalog().to_string()).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    }

    #[test]
    fn render_features_export_preserves_order_events_and_source() {
        let mut sample = generic_camera_snapshot();
        sample.scene = serde_json::from_str(include_str!("../../sample-project/assets/scenes/runtime-render-features.scene")).unwrap();
        let profile = ManagedGameProfile::SpriteStack;
        let capture = |s: &BuildSnapshot| {
            let binding = GameSceneBinding::capture(s, profile).unwrap();
            serde_json::from_slice::<Vec<serde_json::Value>>(&binding.bytes).unwrap()
        };
        let original = serde_json::to_value(&sample.scene).unwrap();
        let table = capture(&sample);
        let entries = &table[0]["renderObjectsV2"];
        assert_eq!(entries[0]["name"], "Lime");
        assert_eq!(entries[1]["name"], "Coral");
        assert_eq!(entries[1]["settings"]["color"], serde_json::json!([255,90,78,255]));
        assert!(table[0].get("renderObjectsV1").is_none());
        assert!(!table.iter().any(|c| c["__type__"] == game_render_objects::TYPE));
        assert_eq!(serde_json::to_value(&sample.scene).unwrap(), original);
        let owner = crate::domain::NodeId(2);
        let node = sample.scene.node_mut(owner).unwrap();
        node.components.swap(1, 2);
        node.components[1].props.insert("injectionPoint".into(), Value::Enum(1));
        let table = capture(&sample);
        assert_eq!(table[0]["renderObjectsV2"][0]["name"], "Coral");
        assert_eq!(table[0]["renderObjectsV2"][0]["event"], "beforeTransparent");
        for feature in &mut sample.scene.node_mut(owner).unwrap().components[1..] {
            feature.enabled = false;
        }
        assert_eq!(capture(&sample)[0]["renderObjectsV2"], serde_json::json!([]));
    }

    #[test]
    fn render_features_validate_names_events_and_active_material_pairs() {
        let mut scene: Scene = serde_json::from_str(include_str!("../../sample-project/assets/scenes/runtime-prism.scene")).unwrap();
        let id = scene.nodes().find(|n| n.component(game_render_objects::TYPE).is_some()).unwrap().id;
        let node = scene.node_mut(id).unwrap();
        let mut other = node.component(game_render_objects::TYPE).unwrap().clone();
        other.id = ComponentId(500);
        node.components.push(other);
        game_render_objects::validate(&scene).unwrap();
        let last = |scene: &mut Scene, key: &str, value| {
            scene.node_mut(id).unwrap().components.last_mut().unwrap().props.insert(key.into(), value);
        };
        assert_eq!(game_render_objects::selection(&scene).unwrap().len(), 1);
        last(&mut scene, "passIndex", Value::Int(0));
        game_render_objects::validate(&scene).unwrap();
        let pairs = game_render_objects::selection(&scene).unwrap();
        assert_eq!((pairs[0].1, pairs[1].1), (1, 0));
        scene.node_mut(id).unwrap().components[1].enabled = false;
        assert_eq!(game_render_objects::selection(&scene).unwrap()[0].1, 0);
        for invalid in [" ".to_string(), "🌈".repeat(33)] {
            last(&mut scene, "featureName", Value::String(invalid));
            assert!(game_render_objects::validate(&scene).is_err());
        }
        last(&mut scene, "featureName", Value::String("🌈".repeat(32)));
        game_render_objects::validate(&scene).unwrap();
        for index in [2, 3] {
            last(&mut scene, "injectionPoint", Value::Enum(index));
            game_render_objects::validate(&scene).unwrap();
        }
        last(&mut scene, "injectionPoint", Value::Enum(4));
        assert!(game_render_objects::validate(&scene).is_err());
    }

    #[test]
    fn render_objects_is_scoped_to_camera_and_validated_before_staging() {
        let mut sample = generic_camera_snapshot();
        sample.scene = serde_json::from_str(include_str!("../../sample-project/assets/scenes/runtime-render-objects.scene")).unwrap();
        let profile = ManagedGameProfile::SpriteStack;
        let capture = |s: &BuildSnapshot| {
            let binding = GameSceneBinding::capture(s, profile).unwrap();
            serde_json::from_slice::<Vec<serde_json::Value>>(&binding.bytes).unwrap()
        };
        let table = capture(&sample);
        assert_eq!(table[0]["renderObjectsV1"], serde_json::json!({
            "filter": 8388608, "writer": 1073741824, "stencil": 1, "material": 1, "color": [130,255,67,255]
        }));
        assert!(!table.iter().any(|c| c["__type__"] == game_render_objects::TYPE));
        let id = sample.scene.nodes().find(|n| n.component("cc.Camera").is_some()).unwrap().id;
        let mut invalid = generic_camera_snapshot();
        invalid.scene = sample.scene.clone();
        invalid.scene.node_mut(id).unwrap().components[1].props.insert("filterLayers".into(), Value::Int(-1));
        assert!(profile.validate_scene(&invalid).is_err());
        let node = sample.scene.node_mut(id).unwrap();
        node.components[1].enabled = false;
        assert!(capture(&sample)[0].get("renderObjectsV1").is_none());
        let node = sample.scene.node_mut(id).unwrap();
        node.components.push(node.components[1].clone());
        assert!(profile.validate_scene(&sample).is_err());
    }

    #[test]
    fn layer_sample_keeps_authored_sorting_and_cannot_enter_single_sprite_profile() {
        let mut sample = generic_camera_snapshot();
        sample.scene = serde_json::from_str(include_str!("../../sample-project/assets/scenes/runtime-sprite-layers.scene")).unwrap();
        let profile = ManagedGameProfile::camera_profile(&sample.scene);
        assert_eq!(profile, ManagedGameProfile::SpriteStack);
        assert!(ManagedGameProfile::SingleSprite.validate_scene(&sample).is_err());
        let binding = GameSceneBinding::capture(&sample, profile).unwrap();
        let table: Vec<serde_json::Value> = serde_json::from_slice(&binding.bytes).unwrap();
        let sort: Vec<_> = table.iter().filter(|c| c["__type__"] == "cc.Sorting2D").collect();
        assert_eq!(sort.len(), 4);
        assert!(sort.iter().any(|c| c["_sortingLayer"] == 2 && c["_sortingOrder"] == -10));
        assert!(sort.iter().any(|c| c["_sortingLayer"] == 1 && c["_sortingOrder"] == 100));
    }

    #[test]
    fn generic_camera_native_export_preserves_nested_duplicate_names_and_values() {
        let snapshot = generic_camera_snapshot();
        let binding = GameSceneBinding::capture(&snapshot, ManagedGameProfile::SingleCamera).unwrap();
        assert_eq!(binding.design, Design { width: 960, height: 540 });
        let table: Vec<serde_json::Value> = serde_json::from_slice(&binding.bytes).unwrap();
        let camera = table.iter().find(|record| record["__type__"] == "cc.Camera").unwrap();
        let owner_id = camera["node"]["__id__"].as_u64().unwrap() as usize;
        let owner = &table[owner_id];
        let parent = &table[owner["_parent"]["__id__"].as_u64().unwrap() as usize];
        assert_eq!(owner["_name"], "View");
        assert_eq!(parent["_name"], "View");
        assert_eq!(parent["_children"][0]["__id__"].as_u64(), Some(owner_id as u64));
        assert_eq!(owner["_lpos"]["x"].as_f64(), Some(-12.5));
        assert_eq!(owner["_lpos"]["y"].as_f64(), Some(6.25));
        assert_eq!(camera["_color"], serde_json::json!({"__type__":"cc.Color","r":83,"g":101,"b":149,"a":255}));
    }

    #[test]
    #[ignore = "requires actual trusted Engine, ccbuild, Node and generic live Chromium qualification host"]
    fn actual_rust_owned_generic_camera_host() {
        use crate::infrastructure::game_live_qualification::{CameraQualification, qualify_owned_host};
        let snapshot = generic_camera_snapshot();
        let profile = ManagedGameProfile::SingleCamera;
        let expected = GameSceneBinding::capture(&snapshot, profile).unwrap();
        let stage = TrustedGameStage::from_host_environment().unwrap();
        let artifacts = stage.prepare_with_profile(&snapshot, &BuildControl::default(), profile).unwrap();
        assert_eq!(artifacts.asset("scene.json"), Some(expected.bytes.as_slice()));
        verify_profile(&artifacts, expected.design, profile).unwrap();
        qualify_owned_host(&stage.node, &stage.engine, &artifacts, CameraQualification::Authored).unwrap();
    }

    #[test]
    #[ignore = "requires actual trusted Engine, ccbuild, Node and generic live Chromium qualification host"]
    fn actual_managed_camera_worker_stop_join() {
        use crate::application::managed_game_lifecycle::{GameRuntimePhase, GameSessionError, GameShutdownOutcome, GameTerminal};
        use crate::infrastructure::managed_game_worker::{ManagedGameWorkerOwner, WorkerStartError};
        use std::{thread, time::Instant};

        let stage = TrustedGameStage::from_host_environment().unwrap();
        let snapshot = generic_camera_snapshot();
        let expected = GameSceneBinding::capture(&snapshot, ManagedGameProfile::SingleCamera).unwrap();
        let expected_scene = format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(&expected.bytes));
        let mut owner = ManagedGameWorkerOwner::default();
        let id = owner.start(move |context| stage.run_camera_qualification(snapshot, context, |_| {},
            crate::infrastructure::game_live_qualification::CameraQualification::CancellableAuthored,
            crate::infrastructure::game_live_qualification::LeasePolicy::Maintain)).unwrap();
        let start = Instant::now();
        loop {
            assert!(start.elapsed() < Duration::from_secs(390), "Worker readiness deadline");
            if let Some(terminal) = owner.poll() { panic!("Worker ended before readiness: {terminal:?}"); }
            if owner.phase() == Some(GameRuntimePhase::Running) { break; }
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(owner.ready_artifact().unwrap().scene_sha256(), expected_scene);
        assert_eq!(owner.session(), Some(id));
        assert_eq!(owner.start(|_| unreachable!()), Err(WorkerStartError::Session(GameSessionError::Busy)));
        // The qualification host requires >=3 post-ready frames. Allow its
        // existing oracle to demonstrate actual progress before requesting Stop.
        let ready = Instant::now();
        while ready.elapsed() < Duration::from_secs(1) {
            assert!(owner.poll().is_none(), "Worker exited after readiness");
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(owner.request_stop(id), Ok(true));
        assert!(owner.ready_artifact().is_none());
        assert_eq!(owner.phase(), Some(GameRuntimePhase::Stopping));
        assert_eq!(owner.start(|_| unreachable!()), Err(WorkerStartError::Session(GameSessionError::Busy)));
        let stopping = Instant::now();
        loop {
            assert!(stopping.elapsed() < Duration::from_secs(20), "Worker Stop/Join deadline");
            if let Some(terminal) = owner.poll() {
                assert_eq!(terminal, GameTerminal::Stopped(GameShutdownOutcome::ImmediateStopped));
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(owner.session().is_none());
        assert_eq!(owner.last_terminal(), Some((id, GameTerminal::Stopped(GameShutdownOutcome::ImmediateStopped))));
    }

    #[test]
    #[ignore = "requires actual trusted Engine, ccbuild, Node and generic live Chromium qualification host"]
    fn actual_managed_camera_persistent_worker_stop_join() {
        verify_persistent_worker_stop(crate::infrastructure::game_live_qualification::CameraQualification::PersistentAuthored);
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires actual trusted Engine, Node, Chromium and Windows Job Object"]
    fn actual_managed_camera_windows_job_worker_stop_join() {
        verify_persistent_worker_stop(crate::infrastructure::game_live_qualification::CameraQualification::WindowsJobPersistent);
    }

    fn start_persistent_worker(
        stage: TrustedGameStage,
        mode: crate::infrastructure::game_live_qualification::CameraQualification,
    ) -> (crate::infrastructure::managed_game_worker::ManagedGameWorkerOwner,
          crate::application::managed_game_lifecycle::GameSessionId) {
        let mut owner = crate::infrastructure::managed_game_worker::ManagedGameWorkerOwner::default();
        let id = start_camera_worker(&mut owner, stage, generic_camera_snapshot(), mode,
            crate::infrastructure::game_live_qualification::LeasePolicy::Maintain);
        (owner, id)
    }

    fn start_camera_worker(
        owner: &mut crate::infrastructure::managed_game_worker::ManagedGameWorkerOwner,
        stage: TrustedGameStage,
        snapshot: BuildSnapshot,
        mode: crate::infrastructure::game_live_qualification::CameraQualification,
        policy: crate::infrastructure::game_live_qualification::LeasePolicy,
    ) -> crate::application::managed_game_lifecycle::GameSessionId {
        use crate::application::managed_game_lifecycle::{GameRuntimePhase, GameSessionError};
        use crate::infrastructure::managed_game_worker::WorkerStartError;
        use std::{thread, time::Instant};

        let expected = GameSceneBinding::capture(&snapshot, ManagedGameProfile::SingleCamera).unwrap();
        let expected_scene = format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(&expected.bytes));
        let id = owner.start(move |context| stage.run_camera_qualification(snapshot, context, |_| {},
            mode, policy)).unwrap();
        assert_eq!(owner.phase(), Some(GameRuntimePhase::Building));
        assert!(owner.ready_artifact().is_none());
        assert!(owner.last_terminal().is_none());
        let start = Instant::now();
        loop {
            assert!(start.elapsed() < Duration::from_secs(390), "Worker readiness deadline");
            if let Some(terminal) = owner.poll() {
                panic!("Worker ended before readiness: {terminal:?}; quarantine={:?}", owner.quarantine());
            }
            if owner.phase() == Some(GameRuntimePhase::Running) { break; }
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(owner.ready_artifact().unwrap().scene_sha256(), expected_scene);
        assert_eq!(owner.session(), Some(id));
        assert!(owner.quarantine().is_none());
        assert_eq!(owner.start(|_| unreachable!()), Err(WorkerStartError::Session(GameSessionError::Busy)));
        id
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "internal Camera worker for the Windows Rust owner-death observer"]
    fn windows_camera_owner_fixture() {
        use crate::application::managed_game_lifecycle::GameRuntimePhase;
        use crate::infrastructure::{game_live_qualification::CameraQualification,
            game_windows_job::owner_death::OwnerSignal};
        use std::{thread, time::Instant};

        let ready = OwnerSignal::from_fixture();
        let stage = TrustedGameStage::from_host_environment().unwrap();
        stage.check_contract("managed-game-windows-owner-death-v1.md",
            include_str!("../../docs/contracts/managed-game-windows-owner-death-v1.md")).unwrap();
        let (mut owner, id) = start_persistent_worker(stage, CameraQualification::WindowsJobPersistent);
        let identity = owner.ready_artifact().unwrap().clone();
        ready.publish();
        let start = Instant::now();
        loop {
            assert!(start.elapsed() < Duration::from_secs(20), "Observer missed Rust owner death");
            assert!(owner.poll().is_none(), "Runtime ended before Rust owner death");
            assert_eq!(owner.phase(), Some(GameRuntimePhase::Running));
            assert_eq!(owner.session(), Some(id));
            assert_eq!(owner.ready_artifact(), Some(&identity));
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn verify_persistent_worker_stop(mode: crate::infrastructure::game_live_qualification::CameraQualification) {
        use std::{thread, time::Instant};

        let stage = TrustedGameStage::from_host_environment().unwrap();
        let (mut owner, id) = start_persistent_worker(stage, mode);
        // Exceed the old 20s qualification lifetime while Rust owns the lease.
        let ready = Instant::now();
        while ready.elapsed() < Duration::from_secs(23) {
            assert!(owner.poll().is_none(), "Worker exited after readiness");
            thread::sleep(Duration::from_millis(20));
        }
        stop_persistent_worker(&mut owner, id);
    }

    fn stop_persistent_worker(
        owner: &mut crate::infrastructure::managed_game_worker::ManagedGameWorkerOwner,
        id: crate::application::managed_game_lifecycle::GameSessionId,
    ) {
        use crate::application::managed_game_lifecycle::{GameRuntimePhase, GameSessionError, GameShutdownOutcome, GameTerminal};
        use crate::infrastructure::managed_game_worker::WorkerStartError;
        use std::{thread, time::Instant};

        assert_eq!(owner.request_stop(id), Ok(true));
        assert!(owner.ready_artifact().is_none());
        assert_eq!(owner.phase(), Some(GameRuntimePhase::Stopping));
        assert_eq!(owner.start(|_| unreachable!()), Err(WorkerStartError::Session(GameSessionError::Busy)));
        let stopping = Instant::now();
        loop {
            assert!(stopping.elapsed() < Duration::from_secs(20), "Worker Stop/Join deadline");
            if let Some(terminal) = owner.poll() {
                assert_eq!(terminal, GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed));
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(owner.session().is_none());
        assert_eq!(owner.last_terminal(), Some((id, GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))));
    }

    #[test]
    #[ignore = "requires actual trusted Engine, ccbuild, Node and persistent live Chromium host"]
    fn actual_managed_camera_persistent_worker_lease_loss() {
        use crate::application::managed_game_lifecycle::{GameFailure, GameRuntimePhase, GameTerminal};
        use crate::infrastructure::{game_live_qualification::{CameraQualification, LeasePolicy},
            managed_game_worker::ManagedGameWorkerOwner};
        use std::{thread, time::Instant};

        let stage = TrustedGameStage::from_host_environment().unwrap();
        let snapshot = generic_camera_snapshot();
        let mut owner = ManagedGameWorkerOwner::default();
        let id = owner.start(move |context| stage.run_camera_qualification(snapshot, context, |_| {},
            CameraQualification::PersistentAuthored, LeasePolicy::AbandonAfterFirstPulse)).unwrap();
        let start = Instant::now();
        loop {
            assert!(start.elapsed() < Duration::from_secs(390), "Worker readiness deadline");
            if let Some(terminal) = owner.poll() { panic!("Worker ended before readiness: {terminal:?}"); }
            if owner.phase() == Some(GameRuntimePhase::Running) { break; }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(owner.ready_artifact().is_some());
        let ready = Instant::now();
        loop {
            assert!(ready.elapsed() < Duration::from_secs(25), "Lease loss deadline");
            if let Some(terminal) = owner.poll() {
                assert_eq!(terminal, GameTerminal::Failed(GameFailure::OwnerLeaseExpired));
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(owner.ready_artifact().is_none());
        assert!(owner.session().is_none());
        assert_eq!(owner.last_terminal(), Some((id, GameTerminal::Failed(GameFailure::OwnerLeaseExpired))));
        let next = owner.start(|_| Err(GameFailure::Build)).unwrap();
        assert_ne!(id, next);
        let deadline = Instant::now();
        while owner.poll().is_none() {
            assert!(deadline.elapsed() < Duration::from_secs(3));
            thread::sleep(Duration::from_millis(20));
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requires actual trusted Engine, ccbuild, Node and Chromium crash probe"]
    fn actual_managed_camera_worker_browser_crash_quarantine() {
        verify_actual_runtime_failure(crate::infrastructure::game_live_qualification::CameraQualification::CrashProbeAuthored);
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requires actual trusted Engine, ccbuild, Node and delegated Linux cgroup v2"]
    fn actual_managed_camera_worker_scoped_crash_cleanup() {
        verify_actual_runtime_failure(crate::infrastructure::game_live_qualification::CameraQualification::ScopedCrashProbeAuthored);
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "requires actual trusted Engine, ccbuild, Node, Chromium and delegated Linux cgroup v2"]
    fn actual_managed_camera_worker_outer_scope_host_death() {
        verify_actual_runtime_failure(crate::infrastructure::game_live_qualification::CameraQualification::OuterScopeHostDeath);
    }

    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "destructive self-death fixture; requires external delegated systemd supervisor"]
    fn actual_managed_camera_worker_supervisor_owner_death() {
        use crate::application::managed_game_lifecycle::{GameRuntimePhase, GameSessionError};
        use crate::infrastructure::{game_live_qualification::{CameraQualification, LeasePolicy},
            managed_game_worker::{ManagedGameWorkerOwner, WorkerStartError}};
        use std::{sync::{Arc, atomic::AtomicBool}, thread, time::Instant};

        // This ignored fixture may run ONLY under the explicitly configured
        // external supervisor. All destructive intent is private and local.
        let control = PathBuf::from(std::env::var_os("COCOS_TEST_OWNER_DEATH_CONTROL")
            .expect("External supervisor control directory required"));
        let temporary = PathBuf::from(std::env::var_os("TMPDIR").expect("Private supervisor TMPDIR required"));
        assert!(control.is_absolute() && temporary.is_absolute());
        assert!(fs::symlink_metadata(&control).unwrap().file_type().is_dir());
        assert!(fs::symlink_metadata(&temporary).unwrap().file_type().is_dir());
        let control = control.canonicalize().unwrap();
        let temporary = temporary.canonicalize().unwrap();
        assert_ne!(control, temporary);
        assert_eq!(control.parent(), temporary.parent());
        assert!(fs::read_dir(&control).unwrap().next().is_none());
        assert!(fs::read_dir(&temporary).unwrap().next().is_none());
        let stage = TrustedGameStage::from_host_environment().unwrap();
        stage.check_contract("managed-game-linux-supervisor-v1.md",
            include_str!("../../docs/contracts/managed-game-linux-supervisor-v1.md")).unwrap();
        stage.check_contract("managed-game-linux-supervisor-rust-v1.md",
            include_str!("../../docs/contracts/managed-game-linux-supervisor-rust-v1.md")).unwrap();

        let snapshot = generic_camera_snapshot();
        let expected = GameSceneBinding::capture(&snapshot, ManagedGameProfile::SingleCamera).unwrap();
        let expected_scene = format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(&expected.bytes));
        let mut owner = ManagedGameWorkerOwner::default();
        // Keep lease pulses and the actual scoped host running. The host
        // death request is never triggered; this fixture kills the OWNER.
        let id = owner.start(move |context| stage.run_camera_qualification(snapshot, context, |_| {},
            CameraQualification::OuterScopeHostDeath,
            LeasePolicy::HostDeathOnRequest(Arc::new(AtomicBool::new(false))))).unwrap();
        let start = Instant::now();
        loop {
            assert!(start.elapsed() < Duration::from_secs(390), "Supervisor fixture readiness deadline");
            if let Some(terminal) = owner.poll() {
                panic!("Owner fixture ended before readiness: {terminal:?}; quarantine={:?}", owner.quarantine());
            }
            if owner.phase() == Some(GameRuntimePhase::Running) { break; }
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(owner.ready_artifact().unwrap().scene_sha256(), expected_scene);
        assert_eq!(owner.session(), Some(id));
        assert!(owner.quarantine().is_none());
        assert_eq!(owner.start(|_| unreachable!()), Err(WorkerStartError::Session(GameSessionError::Busy)));
        fs::OpenOptions::new().write(true).create_new(true).open(control.join("owner-ready")).unwrap();

        let start = Instant::now();
        loop {
            assert!(start.elapsed() < Duration::from_secs(20), "External supervisor trigger deadline");
            assert!(owner.poll().is_none(), "Runtime ended before owner death injection");
            assert_eq!(owner.phase(), Some(GameRuntimePhase::Running));
            assert_eq!(owner.session(), Some(id));
            assert_eq!(owner.ready_artifact().unwrap().scene_sha256(), expected_scene);
            match fs::symlink_metadata(control.join("terminate-owner")) {
                Ok(info) => {
                    assert!(info.file_type().is_file() && info.len() == 0, "Invalid owner-death trigger");
                    break;
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => panic!("Cannot inspect owner-death trigger: {error}"),
            }
            thread::sleep(Duration::from_millis(20));
        }

        // Fixed system executable, signal and our own process ID only.
        // SIGKILL deliberately prevents Rust Drop/worker cleanup; the
        // external supervisor independently observes and cleans the scope.
        let result = std::process::Command::new("/bin/kill")
            .arg("-KILL").arg(std::process::id().to_string()).status();
        panic!("Owner death injection returned unexpectedly: {result:?}");
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "requires actual trusted Engine, Node, Chromium and Windows Job Object"]
    fn actual_managed_camera_worker_windows_job_host_death() {
        verify_actual_runtime_failure(crate::infrastructure::game_live_qualification::CameraQualification::WindowsJobHostDeath);
    }

    #[cfg(any(target_os = "linux", windows))]
    fn verify_actual_runtime_failure(mode: crate::infrastructure::game_live_qualification::CameraQualification) {
        use crate::application::managed_game_lifecycle::{GameFailure, GameTerminal};
        use crate::infrastructure::game_live_qualification::CameraQualification;
        use std::{thread, time::Instant};

        let (mut owner, id, _) = run_camera_failure(TrustedGameStage::from_host_environment().unwrap(), mode);
        if mode != CameraQualification::CrashProbeAuthored {
            let next = owner.start(|_| Err(GameFailure::Build)).unwrap();
            assert_ne!(id, next);
            let deadline = Instant::now();
            while owner.poll().is_none() {
                assert!(deadline.elapsed() < Duration::from_secs(3));
                thread::sleep(Duration::from_millis(20));
            }
            assert_eq!(owner.last_terminal(), Some((next, GameTerminal::Failed(GameFailure::Build))));
        }
    }

    #[cfg(any(target_os = "linux", windows))]
    fn run_camera_failure(
        stage: TrustedGameStage,
        mode: crate::infrastructure::game_live_qualification::CameraQualification,
    ) -> (
        crate::infrastructure::managed_game_worker::ManagedGameWorkerOwner,
        crate::application::managed_game_lifecycle::GameSessionId,
        crate::application::managed_game_lifecycle::GameArtifactIdentity,
    ) {
        use crate::application::managed_game_lifecycle::{
            GameCleanupQuarantine, GameFailure, GameRuntimePhase, GameSessionError, GameTerminal,
        };
        use crate::infrastructure::{game_live_qualification::{CameraQualification, LeasePolicy},
            managed_game_worker::{ManagedGameWorkerOwner, WorkerStartError}};
        use std::{sync::{Arc, atomic::{AtomicBool, Ordering}}, thread, time::Instant};

        let request = Arc::new(AtomicBool::new(false));
        let worker_request = Arc::clone(&request);
        let mut owner = ManagedGameWorkerOwner::default();
        let recoverable = mode != CameraQualification::CrashProbeAuthored;
        let policy = if matches!(mode, CameraQualification::OuterScopeHostDeath | CameraQualification::WindowsJobHostDeath) {
            LeasePolicy::HostDeathOnRequest(worker_request)
        } else { LeasePolicy::CrashOnRequest(worker_request) };
        let id = start_camera_worker(&mut owner, stage, generic_camera_snapshot(), mode, policy);
        let admitted = owner.ready_artifact().unwrap().clone();
        let expected_failure = if recoverable { GameFailure::UnexpectedExit } else { GameFailure::Cleanup };
        // Only the test owner, after observing actual Running, may inject.
        request.store(true, Ordering::Release);
        let started = Instant::now();
        loop {
            assert!(started.elapsed() < Duration::from_secs(35), "Runtime failure/Join deadline");
            if let Some(terminal) = owner.poll() {
                assert_eq!(terminal, GameTerminal::Failed(expected_failure));
                break;
            }
            if owner.phase() == Some(GameRuntimePhase::Stopping) {
                assert!(owner.ready_artifact().is_none());
                assert_eq!(owner.start(|_| unreachable!()), Err(WorkerStartError::Session(GameSessionError::Busy)));
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(owner.ready_artifact().is_none());
        assert!(owner.session().is_none());
        // Recoverable UnexpectedExit requires the selected injected failure
        // and explicit containment cleanup, never a successful Stop/ACK.
        assert_eq!(owner.last_terminal(), Some((id, GameTerminal::Failed(expected_failure))));
        assert_eq!(owner.request_stop(id), Err(GameSessionError::StaleSession));
        if recoverable {
            assert_eq!(owner.quarantine(), None);
        } else {
            assert_eq!(owner.quarantine(), Some(GameCleanupQuarantine {
                session: id, reason: GameFailure::Cleanup, initial_failure: Some(GameFailure::UnexpectedExit),
            }));
            assert_eq!(owner.start(|_| unreachable!()), Err(WorkerStartError::Session(GameSessionError::Quarantined)));
        }
        (owner, id, admitted)
    }

    #[cfg(any(target_os = "linux", windows))]
    #[test]
    #[ignore = "requires trusted Engine, Chromium and a delegated Linux cgroup or Windows Job"]
    fn actual_managed_camera_restart_after_host_death() {
        use crate::application::managed_game_lifecycle::{GameRuntimePhase, GameSessionError};
        use crate::infrastructure::game_live_qualification::{CameraQualification, LeasePolicy};
        use std::{thread, time::Instant};

        #[cfg(target_os = "linux")]
        let (fault, restart) = (CameraQualification::OuterScopeHostDeath, CameraQualification::OuterScopePersistent);
        #[cfg(windows)]
        let (fault, restart) = (CameraQualification::WindowsJobHostDeath, CameraQualification::WindowsJobPersistent);

        let stage = TrustedGameStage::from_host_environment().unwrap();
        stage.check_contract("managed-game-host-restart-v1.md",
            include_str!("../../docs/contracts/managed-game-host-restart-v1.md")).unwrap();
        let (mut owner, previous, first) = run_camera_failure(stage.clone(), fault);

        // Keep the same owner. Change both the scene and a value independently
        // checked by the Engine camera oracle to reject stale browser content.
        let mut snapshot = generic_camera_snapshot();
        snapshot.scene.name = "Workshop Restart".into();
        let camera = snapshot.scene.nodes()
            .find(|node| node.components.iter().any(|component| component.type_id == "cc.Camera"))
            .unwrap().id;
        snapshot.scene.node_mut(camera).unwrap().position = Vec3::new(26., -11., 120.);
        let current = start_camera_worker(&mut owner, stage, snapshot, restart, LeasePolicy::Maintain);
        assert_ne!(current, previous);
        let replacement = owner.ready_artifact().unwrap().clone();
        assert_ne!(first.scene_sha256(), replacement.scene_sha256());
        assert_ne!(first.receipt_sha256(), replacement.receipt_sha256());
        assert_eq!(owner.request_stop(previous), Err(GameSessionError::StaleSession));

        // The stale request must not reach the new cancellation token.
        let ready = Instant::now();
        while ready.elapsed() < Duration::from_secs(1) {
            assert!(owner.poll().is_none());
            assert_eq!(owner.phase(), Some(GameRuntimePhase::Running));
            assert_eq!(owner.session(), Some(current));
            assert_eq!(owner.ready_artifact(), Some(&replacement));
            thread::sleep(Duration::from_millis(20));
        }
        stop_persistent_worker(&mut owner, current);
        assert!(owner.quarantine().is_none());
        assert!(owner.ready_artifact().is_none());
    }

    #[test]
    #[ignore = "requires actual trusted Engine, ccbuild, Node and cancellable live Chromium host"]
    fn actual_managed_camera_worker_cancel_before_ready() {
        use crate::application::managed_game_lifecycle::{GameRuntimePhase, GameSessionError, GameShutdownOutcome, GameTerminal};
        use crate::infrastructure::managed_game_worker::{ManagedGameWorkerOwner, WorkerStartError};
        use std::{sync::mpsc, thread, time::Instant};

        let stage = TrustedGameStage::from_host_environment().unwrap();
        let snapshot = generic_camera_snapshot();
        let (booted, observed) = mpsc::sync_channel(1);
        let mut owner = ManagedGameWorkerOwner::default();
        let id = owner.start(move |context| stage.run_camera_qualification(snapshot, context, |context| {
            // Rendezvous after actual boot-qualified and before challenge.
            booted.send(()).unwrap();
            let wait = Instant::now();
            while !context.cancelled() {
                assert!(wait.elapsed() < Duration::from_secs(3), "Owner did not request early Stop");
                thread::sleep(Duration::from_millis(10));
            }
        }, crate::infrastructure::game_live_qualification::CameraQualification::CancellableAuthored,
            crate::infrastructure::game_live_qualification::LeasePolicy::Maintain)).unwrap();
        let start = Instant::now();
        loop {
            assert!(start.elapsed() < Duration::from_secs(390), "Actual boot marker deadline");
            assert!(owner.poll().is_none(), "Worker ended before cancellation rendezvous");
            match observed.try_recv() {
                Ok(()) => break,
                Err(mpsc::TryRecvError::Empty) => thread::sleep(Duration::from_millis(10)),
                Err(mpsc::TryRecvError::Disconnected) => panic!("Boot rendezvous disconnected"),
            }
        }
        assert!(owner.poll().is_none());
        assert_eq!(owner.phase(), Some(GameRuntimePhase::Starting));
        assert!(owner.ready_artifact().is_none());
        assert_eq!(owner.request_stop(id), Ok(true));
        assert_eq!(owner.phase(), Some(GameRuntimePhase::Stopping));
        assert_eq!(owner.start(|_| unreachable!()), Err(WorkerStartError::Session(GameSessionError::Busy)));
        let stopping = Instant::now();
        loop {
            assert!(stopping.elapsed() < Duration::from_secs(20), "Early Stop/Join deadline");
            assert!(owner.ready_artifact().is_none());
            if let Some(terminal) = owner.poll() {
                assert_eq!(terminal, GameTerminal::Stopped(GameShutdownOutcome::ImmediateStopped));
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(owner.session().is_none());
        assert_eq!(owner.last_terminal(), Some((id, GameTerminal::Stopped(GameShutdownOutcome::ImmediateStopped))));
    }

    #[test]
    #[ignore = "requires actual trusted Engine, ccbuild, Node and Chromium boot oracle"]
    fn actual_managed_camera_artifact_boot() {
        // Independently authored fixture, with the same observable values as
        // the Engine's native fixture. No native JSON copied or modified.
        let mut snapshot = camera_snapshot();
        snapshot.scene.name = "ManagedBoot".into();
        let player = snapshot.scene.nodes().find(|n| n.name == "Player").unwrap().id;
        let node = snapshot.scene.node_mut(player).unwrap();
        node.name = "BootProbe".into();
        node.position = Vec3::new(42., 7., 0.);
        let profile = ManagedGameProfile::SingleCamera;
        let control = BuildControl::default();
        let expected = GameSceneBinding::capture(&snapshot, profile).unwrap();
        let stage = TrustedGameStage::from_host_environment().unwrap();
        let artifacts = stage.prepare_with_profile(&snapshot, &control, profile).unwrap();
        assert_eq!(artifacts.asset("scene.json"), Some(expected.bytes.as_slice()));
        verify_profile(&artifacts, expected.design, profile).unwrap();

        // Test-only bridge: copy detached verified bytes into a new private
        // tree. The original producer stage has already been destroyed.
        let run = RunDirectory::create().unwrap();
        let root = run.0.canonicalize().unwrap();
        let assets = root.join("assets");
        fs::create_dir(&assets).unwrap();
        for path in artifacts.files() {
            let dest = assets.join(path);
            fs::create_dir_all(dest.parent().unwrap()).unwrap();
            fs::write(dest, artifacts.asset(path).unwrap()).unwrap();
        }
        assert!(!assets.join("game-receipt.json").exists());
        let script = stage.engine.join("scripts/managed-game/boot-authored.actual.test.mjs");
        assert!(script.is_file(), "Missing actual authored game boot oracle");
        let stdout = root.join("boot.stdout");
        let stderr = root.join("boot.stderr");
        let mut child = Command::new(&stage.node)
            .arg("--test").arg(&script)
            .current_dir(&stage.engine).stdin(Stdio::null())
            .stdout(File::create(&stdout).unwrap())
            .stderr(File::create(&stderr).unwrap())
            .env_remove("NODE_OPTIONS").env_remove("NODE_PATH")
            .env("COCOS_AUTHORED_CAMERA_ASSETS", &assets)
            .env("COCOS_AUTHORED_CAMERA_SCENE_SHA256", artifacts.identity().scene_sha256())
            .spawn().unwrap();
        let status = wait_controlled_checked(&mut child, None, Duration::from_secs(90),
            "Actual authored Camera boot", || {
                for path in [&stdout, &stderr] {
                    if fs::metadata(path).map_err(|e| e.to_string())?.len() > MAX_LOG {
                        return Err("Authored Camera boot diagnostic budget exceeded".into());
                    }
                }
                Ok(())
            });
        assert!(status.is_ok_and(|status| status.success()),
            "Authored Camera boot failed: {}; {}", diagnostics(&stdout), diagnostics(&stderr));
        // Test success is not a production ready event or a session binding.
    }

    #[test]
    #[ignore = "requires actual trusted Engine checkout, locked ccbuild dependencies and Node"]
    fn actual_managed_game_stage_receipt() {
        let snapshot = snapshot();
        let expected = GameSceneBinding::capture(&snapshot, ManagedGameProfile::ComponentFree).unwrap();
        let stage = TrustedGameStage::from_host_environment().unwrap();
        let artifacts = stage.prepare(&snapshot, &BuildControl::default()).unwrap();
        assert_eq!(artifacts.asset("scene.json"), Some(expected.bytes.as_slice()));
        assert_eq!(artifacts.identity().scene_sha256(), format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(&expected.bytes)));
        verify_profile(&artifacts, expected.design, ManagedGameProfile::ComponentFree).unwrap();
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
