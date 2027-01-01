//! Build & preview use cases. The pipeline itself is behind the `Builder` port (infrastructure);
//! the editor only decides what goes in: the open scene, defines, and what the scripts declare.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, atomic::{AtomicU8, AtomicU64, Ordering}, mpsc};

use serde::{Deserialize, Serialize};

use crate::domain::Scene;
use super::semantic_generation::{SemanticGenerationService, SemanticGenerator};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum BuildMode {
    #[default]
    Debug,
    Release,
}

/// Explicit source roots for the experimental module-only Web build.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WebModuleBuildOptions {
    pub entries: Vec<String>,
    #[serde(default)]
    pub declarations: Vec<String>,
}

/// Explicit, project-local inputs for the artifact-only Vulkan profile.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShaderArtifactBuildOptions {
    pub request: String,
    pub source_store: String,
}
impl Default for ShaderArtifactBuildOptions {
    fn default() -> Self {
        Self { request: "settings/shaders/request.json".into(), source_store: "settings/shaders/sources".into() }
    }
}
impl ShaderArtifactBuildOptions {
    pub fn validate(&self) -> Result<(), String> {
        fn local_settings_path(s: &str) -> bool {
            s.len() <= 512 && s.starts_with("settings/") && s.split('/').all(|part|
                !part.is_empty() && part != "." && part != ".." && !part.ends_with('.')
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.')))
        }
        if !local_settings_path(&self.request) || !self.request.ends_with(".json")
            || !local_settings_path(&self.source_store) || self.request == self.source_store {
            return Err("Use project-relative settings/ paths for shader request JSON and source store".into());
        }
        Ok(())
    }
}

/// Signed data-only bundle against an archived EV6 production player.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeEventContentBuildOptions {
    pub base:String, pub candidate:String, pub bundle_id:String, pub publisher:String,
    pub channel:String, pub sequence:u64, pub roots:Vec<String>,
    #[serde(default)]pub feature_content:bool,
}
impl Default for NativeEventContentBuildOptions {
    fn default()->Self{Self{base:"build/web-native-base".into(),candidate:"build/web-native-events".into(),
        bundle_id:"content-001".into(),publisher:"game".into(),channel:"stable".into(),sequence:1,roots:vec![],feature_content:false}}
}
impl NativeEventContentBuildOptions {
    pub fn validate(&self)->Result<(),String>{
        fn part(s:&str)->bool{!s.is_empty()&&s.len()<=128&&!s.ends_with('.')&&s.as_bytes()[0].is_ascii_alphanumeric()&&s.bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'|b'.'))&&!matches!(s.split('.').next().unwrap_or("").to_ascii_uppercase().as_str(),"CON"|"PRN"|"AUX"|"NUL"|"COM1"|"COM2"|"COM3"|"COM4"|"COM5"|"COM6"|"COM7"|"COM8"|"COM9"|"LPT1"|"LPT2"|"LPT3"|"LPT4"|"LPT5"|"LPT6"|"LPT7"|"LPT8"|"LPT9")}
        fn path(s:&str)->bool{s.starts_with("build/")&&s.len()<=512&&s.split('/').all(part)}
        let folder=if self.feature_content{"feature-content"}else{"native-event-content"};let out=format!("build/{folder}/{}",self.bundle_id).to_ascii_lowercase();
        let overlap=|s:&str|{let s=s.to_ascii_lowercase();s==out||s.starts_with(&format!("{out}/"))||out.starts_with(&format!("{s}/"))};
        if !path(&self.base)||!path(&self.candidate)||self.base.eq_ignore_ascii_case(&self.candidate)||overlap(&self.base)||overlap(&self.candidate)||![&self.bundle_id,&self.publisher,&self.channel].into_iter().all(|s|part(s))||self.sequence==0||self.sequence>9_007_199_254_740_991||self.roots.is_empty()||self.roots.len()>4096||self.roots.iter().any(|r|r.len()>128||r.trim().is_empty()){
            return Err("Content requires distinct archived build/ package paths, publisher/channel, positive sequence and new root UUIDs".into())
        } Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct NativeEventContentReport {pub out_dir:PathBuf,pub manifest_sha256:String,pub bundle_id:String,pub sequence:u64,pub assets:usize,pub bytes:usize,pub key_id:String}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BuildOptions {
    /// Explicit FC2 clipping intent. Rejected until physical compiler qualification.
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub feature_profile_snapshot:Option<crate::domain::feature_profiles::BuildIntent>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub event_content:Option<NativeEventContentBuildOptions>,
    /// Platform id (`web`).
    pub platform: String,
    pub mode: BuildMode,
    /// A preview build (adds the `PREVIEW` define, goes to its own folder).
    pub preview: bool,
    /// Extra defines for `#if` (besides the ones the mode and platform add).
    pub defines: Vec<String>,
    /// Opt-in strict Cocos 3.8 scene artifact for non-preview builds.
    #[serde(default)]
    pub native_scene: bool,
    /// Explicitly flatten prefab variants and nested snapshots in native outputs.
    #[serde(default)]
    pub native_prefabs: bool,
    /// Opt-in strict project-source metadata validation (not runtime activation).
    #[serde(default)]
    pub semantic_preflight: bool,
    /// Opt-in module-only compilation; no scene export or runtime launch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_modules: Option<WebModuleBuildOptions>,
    /// Opt-in artifact-only compiler profile, never a runnable game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shader_artifacts: Option<ShaderArtifactBuildOptions>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shader_batches: Option<super::shader_batch::ShaderBatchBuildOptions>,
    /// One-shot inspection; never publishes build output.
    #[serde(default)]
    pub shader_discovery_only: bool,
}

impl Default for BuildOptions {
    fn default() -> Self {
        Self { feature_profile_snapshot:None,event_content:None, platform: "web".into(), mode: BuildMode::Debug, preview: false, defines: Vec::new(), native_scene: false, native_prefabs: false, semantic_preflight: false, web_modules: None, shader_artifacts: None, shader_batches: None, shader_discovery_only: false }
    }
}

impl BuildOptions {
    pub fn native_event_production(&self)->bool{
        self.web_modules.is_some()&&self.native_scene&&self.native_prefabs&&self.semantic_preflight
    }
    /// Reject unsupported combinations before starting a worker or touching output.
    pub fn validate_module_mode(&self) -> Result<(), String> {
        if let Some(intent)=&self.feature_profile_snapshot{return Err(intent.reject())}
        if let Some(config)=&self.event_content{
            if self.platform!="web"||self.preview||self.web_modules.is_some()||self.native_scene||self.native_prefabs||self.semantic_preflight||self.shader_artifacts.is_some()||self.shader_batches.is_some()||self.shader_discovery_only||!self.defines.is_empty(){return Err("EV6 content-only profile cannot combine with other builds".into())}
            return config.validate()
        }
        if self.shader_discovery_only && self.shader_batches.is_none() {
            return Err("Shader discovery requires the shader batch profile".into());
        }
        if let Some(config) = &self.shader_batches {
            if self.platform != "linux-vulkan" || self.preview || self.web_modules.is_some()
                || self.shader_artifacts.is_some() || self.native_scene || self.native_prefabs
                || self.semantic_preflight || !self.defines.is_empty() {
                return Err("Shader batch build requires Linux Vulkan and no preview, other build modes or extra defines".into());
            }
            return config.validate();
        }
        if let Some(config) = &self.shader_artifacts {
            if self.platform != "linux-vulkan" || self.preview || self.web_modules.is_some()
                || self.native_scene || self.native_prefabs || self.semantic_preflight || !self.defines.is_empty() {
                return Err("Shader artifacts require Linux Vulkan, no Preview, module/native/semantic exports or extra defines; variants come from the request".into());
            }
            return config.validate();
        }
        if self.platform.eq_ignore_ascii_case("shader-delivery") || self.platform.eq_ignore_ascii_case("shader-batches") || self.platform.eq_ignore_ascii_case("prepared-shaders") || self.platform.eq_ignore_ascii_case("shader-artifacts") || self.platform.eq_ignore_ascii_case("linux-vulkan") {
            return Err("Linux Vulkan is reserved for the shader artifact profile, not a playable game build".into());
        }
        let Some(config) = &self.web_modules else { return Ok(()) };
        if self.platform != "web" || self.preview {
            return Err("Semantic module build supports Web Build only, not Browser Preview".into());
        }
        if (self.native_scene || self.native_prefabs || self.semantic_preflight)&&!self.native_event_production() {
            return Err("For EV5 native production enable all three Native scene, Native prefabs and Semantic preflight flags; otherwise turn all off for module-only build".into());
        }
        if (!self.native_event_production()&&config.entries.is_empty()) || config.entries.len() > 2048 || config.entries.iter().any(|s| s.trim().is_empty())
            || config.declarations.len() > 256 || config.declarations.iter().any(|s| s.trim().is_empty()) {
            return Err("Provide explicit entry modules and valid declaration roots".into());
        }
        Ok(())
    }

    /// Defines that are true for this build. `EDITOR` is never one of them.
    pub fn effective_defines(&self) -> BTreeSet<String> {
        let mut d: BTreeSet<String> =
            self.defines.iter().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty() && s != "EDITOR").collect();
        d.insert("BUILD".into());
        d.insert(self.platform.to_uppercase());
        if self.mode == BuildMode::Debug {
            d.insert("DEBUG".into());
        }
        if self.preview {
            d.insert("PREVIEW".into());
        }
        d
    }
}

/// Everything the pipeline needs from the editor.
pub struct BuildInput<'a> {
    pub project_name: String,
    pub scene: &'a Scene,
    pub scene_url: Option<String>,
    pub design: (f64, f64),
    pub interfaces: BTreeSet<String>,
    /// interface -> component classes implementing it.
    pub implementations: BTreeMap<String, Vec<String>>,
}

/// Validated project-source metadata summary, not a target bundle or runtime registry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SemanticPreflightReport {
    pub fingerprint: String,
    pub classes: usize,
    pub managed_candidates: usize,
}

/// Always generate and recheck immediately before the caller's output mutation.
pub fn semantic_preflight(
    project_root: &Path,
    generator: &dyn SemanticGenerator,
) -> Result<SemanticPreflightReport, String> {
    semantic_preflight_controlled(project_root, generator, &BuildControl::default())
}

pub fn semantic_preflight_controlled(
    project_root: &Path,
    generator: &dyn SemanticGenerator,
    control: &BuildControl,
) -> Result<SemanticPreflightReport, String> {
    control.checkpoint()?;
    let mut service = SemanticGenerationService::default();
    service.refresh(project_root, generator)?;
    control.checkpoint()?;
    let snapshot = service.checked_snapshot(project_root, generator)?
        .ok_or_else(|| "Semantic inputs changed; retry build".to_owned())?;
    control.checkpoint()?;
    Ok(SemanticPreflightReport {
        fingerprint: snapshot.fingerprint.clone(),
        classes: snapshot.index.classes().count(),
        managed_candidates: snapshot.index.classes().filter(|class| class.managed_eligible).count(),
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WebModuleOutputReport {
    pub out_dir: PathBuf,
    pub bundle: PathBuf,
    pub source_map: PathBuf,
    pub fingerprint: String,
    pub classes: usize,
    pub entries: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BuildReport {
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub event_content:Option<NativeEventContentReport>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub export:Option<super::export_presets::ExportReport>,
    pub out_dir: PathBuf,
    /// Page to open for a web build/preview.
    pub entry: Option<PathBuf>,
    /// Native scene artifact (not an engine-load guarantee).
    #[serde(default)]
    pub native_scene: Option<PathBuf>,
    /// Standalone native prefab artifacts; source editor assets stay unchanged.
    #[serde(default)]
    pub native_prefabs: Vec<PathBuf>,
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub native_scriptables:Vec<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub semantic_preflight: Option<SemanticPreflightReport>,
    /// Experimental compiled module artifacts, not a runnable game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_modules: Option<WebModuleOutputReport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shader_artifacts: Option<super::shader_compilation::ShaderArtifactReport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shader_batches: Option<super::shader_batch::ShaderBatchReport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shader_inspection: Option<super::shader_batch::ShaderVariantInspection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shader_delivery: Option<super::shader_delivery::ShaderDeliveryReport>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shader_delivery_delta: Option<super::shader_delivery::ShaderDeliveryDelta>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shader_transfer: Option<super::shader_transfer::ShaderTransferPlan>,
    pub files_copied: usize,
    pub scripts: usize,
    pub scenes: usize,
    /// Editor-only folders left out of the build.
    pub editor_folders_skipped: usize,
    pub directive_lines_removed: usize,
    pub editor_blocks_removed: usize,
    pub generic_calls_rewritten: usize,
    pub interface_calls_rewritten: usize,
    pub warnings: Vec<String>,
    pub millis: u128,
    pub defines: Vec<String>,
}

/// Immutable scene and editor metadata captured at job submission.
pub struct BuildSnapshot {
    pub runtime_systems: crate::domain::runtime_systems::Config,
    pub audio_mixer:crate::domain::audio_mixer::Mixer,
    pub project_name: String,
    pub scene: Scene,
    pub scene_url: Option<String>,
    pub design: (f64, f64),
    pub interfaces: BTreeSet<String>,
    pub implementations: BTreeMap<String, Vec<String>>,
}

impl BuildSnapshot {
    pub fn capture(input: &BuildInput<'_>) -> Self {
        Self { audio_mixer:Default::default(), runtime_systems:Default::default(), project_name: input.project_name.clone(), scene: input.scene.clone(),
            scene_url: input.scene_url.clone(), design: input.design, interfaces: input.interfaces.clone(),
            implementations: input.implementations.clone() }
    }
    fn input(&self) -> BuildInput<'_> {
        BuildInput { project_name: self.project_name.clone(), scene: &self.scene,
            scene_url: self.scene_url.clone(), design: self.design, interfaces: self.interfaces.clone(),
            implementations: self.implementations.clone() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BuildStage {
    Queued, Enumerating, NativePreflight, SemanticPreflight, ShaderCompilation, WritingArtifacts, Publishing, Cancelling,
}

impl BuildStage {
    pub fn label(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Enumerating => "Enumerating assets",
            Self::NativePreflight => "Native preflight",
            Self::SemanticPreflight => "Semantic preflight",
            Self::ShaderCompilation => "Compiling and verifying shaders",
            Self::WritingArtifacts => "Writing staged artifacts",
            Self::Publishing => "Publishing output",
            Self::Cancelling => "Cancellation requested",
        }
    }
}

/// A single atomic state linearizes cancellation against the publication boundary.
/// Cancellation is cooperative; adapters may interrupt owned processes, while blocking file I/O must return first.
#[derive(Clone)]
pub struct BuildControl(Arc<AtomicU8>, Arc<AtomicU64>);

impl Default for BuildControl {
    fn default() -> Self { Self(Arc::new(AtomicU8::new(BuildStage::Queued as u8)), Arc::new(AtomicU64::new(0))) }
}

impl BuildControl {
    pub fn stage(&self) -> BuildStage {
        match self.0.load(Ordering::Acquire) {
            0 => BuildStage::Queued, 1 => BuildStage::Enumerating, 2 => BuildStage::NativePreflight,
            3 => BuildStage::SemanticPreflight, 4 => BuildStage::ShaderCompilation,
            5 => BuildStage::WritingArtifacts, 6 => BuildStage::Publishing, _ => BuildStage::Cancelling,
        }
    }
    /// A single packed atomic gives readers a consistent completed/total pair.
    pub fn shader_group_progress(&self) -> Option<(usize,usize)> {
        let value=self.1.load(Ordering::Acquire);
        let total=(value>>32) as usize;
        (total!=0).then_some(((value&0xffff_ffff) as usize,total))
    }
    pub(crate) fn set_shader_group_progress(&self,completed:usize,total:usize) {
        debug_assert!(completed<=total && total<=u32::MAX as usize);
        self.1.store(((total as u64)<<32)|completed as u64,Ordering::Release);
    }
    pub fn is_cancelled(&self) -> bool { self.stage() == BuildStage::Cancelling }
    pub fn checkpoint(&self) -> Result<(), String> {
        if self.is_cancelled() { Err("Build cancelled".into()) } else { Ok(()) }
    }
    pub fn advance(&self, next: BuildStage) -> Result<(), String> {
        loop {
            let current = self.stage();
            if current == BuildStage::Cancelling { return Err("Build cancelled".into()); }
            if current == BuildStage::Publishing || next as u8 <= current as u8 { return Ok(()); }
            if self.0.compare_exchange(current as u8, next as u8, Ordering::AcqRel, Ordering::Acquire).is_ok() {
                return Ok(());
            }
        }
    }
    pub fn cancel(&self) -> bool {
        loop {
            let current = self.stage();
            if matches!(current, BuildStage::Publishing | BuildStage::Cancelling) { return false; }
            if self.0.compare_exchange(current as u8, BuildStage::Cancelling as u8, Ordering::AcqRel, Ordering::Acquire).is_ok() {
                return true;
            }
        }
    }
}

pub trait Builder: Send + Sync {
    fn export_preset(&self,_request:super::export_presets::Request,_control:&BuildControl)->Result<BuildReport,String>{
        Err("Web export presets are unsupported by this builder".into())
    }
    /// Optional machine-local receipt store. Never load from project data.
    fn load_shader_batch_receipt(&self) -> Result<Option<String>, String> { Ok(None) }
    /// Optional explicit incremental build capability. Receipt comes from
    /// a trusted publication or machine-local receipt store, not output.
    fn build_shader_batches_incremental(&self, _opts: &BuildOptions, _receipt: &str,
        _control: &BuildControl) -> Result<BuildReport, String> {
        Err("Incremental shader builds are unsupported by this builder".into())
    }
    /// Separate artifact-only operations; no scene snapshot or build flags.
    fn run_shader_delivery(&self, _action: &super::shader_delivery::ShaderDeliveryAction,
        _control: &BuildControl) -> Result<BuildReport, String> {
        Err("Shader delivery is unsupported by this builder".into())
    }
    fn shader_recipe_store(&self) -> Option<&dyn super::shader_recipe_edit::ShaderRecipeStore> { None }
    fn build(&self, input: &BuildInput, opts: &BuildOptions) -> Result<BuildReport, String>;
    /// Legacy adapters are non-cancellable once execution starts. Staged adapters
    /// override this and advance to Publishing immediately before publication.
    fn build_controlled(&self, input: &BuildInput, opts: &BuildOptions, control: &BuildControl) -> Result<BuildReport, String> {
        control.advance(BuildStage::Publishing)?;
        self.build(input, opts)
    }
}

pub struct BuildJob {
    pub preview: bool,
    pub open_browser: bool,
    pub control: BuildControl,
    result: mpsc::Receiver<Result<BuildReport, String>>,
}

impl BuildJob {
    pub fn start_export(builder:Arc<dyn Builder>, request:super::export_presets::Request)->Result<Self,String>{
        request.preset.validate()?;
        Self::spawn(false,false,move|control|builder.export_preset(request,control))
    }
    pub fn start(builder: Arc<dyn Builder>, snapshot: BuildSnapshot, opts: BuildOptions, open_browser: bool) -> Result<Self, String> {
        Self::start_with_shader_receipt(builder,snapshot,opts,open_browser,None)
    }
    pub fn start_with_shader_receipt(builder: Arc<dyn Builder>, snapshot: BuildSnapshot, opts: BuildOptions,
        open_browser: bool, receipt: Option<String>) -> Result<Self, String> {
        opts.validate_module_mode()?;
        if let Some(sha)=&receipt {
            if opts.shader_batches.is_none()||opts.shader_discovery_only||!super::semantic_generation::valid_fingerprint(sha) {
                return Err("Incremental build requires a valid shader batch receipt and compile profile".into());
            }
        }
        let open_browser = open_browser && opts.event_content.is_none() && opts.web_modules.is_none() && opts.shader_artifacts.is_none() && opts.shader_batches.is_none();
        Self::spawn(opts.preview, open_browser, move |control| match receipt {
            Some(sha)=>builder.build_shader_batches_incremental(&opts,&sha,control),
            None=>builder.build_controlled(&snapshot.input(), &opts, control),
        })
    }

    pub fn start_shader_delivery(builder: Arc<dyn Builder>, action: super::shader_delivery::ShaderDeliveryAction)
        -> Result<Self, String> {
        action.validate()?;
        Self::spawn(false, false, move |control| builder.run_shader_delivery(&action,control))
    }

    fn spawn(preview: bool, open_browser: bool,
        run: impl FnOnce(&BuildControl) -> Result<BuildReport, String> + Send + 'static) -> Result<Self, String> {
        let control = BuildControl::default();
        let worker_control = control.clone();
        let (tx, result) = mpsc::channel();
        std::thread::Builder::new().name("cocos-build".into()).spawn(move || {
            let _ = tx.send(run(&worker_control));
        }).map_err(|e| format!("Cannot start build worker: {e}"))?;
        Ok(Self { preview, open_browser, control, result })
    }
    pub fn poll(&self) -> Option<Result<BuildReport, String>> {
        match self.result.try_recv() {
            Ok(result) => Some(result),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err("Build worker disconnected".into())),
        }
    }
}

impl Drop for BuildJob {
    fn drop(&mut self) { self.control.cancel(); }
}

/// Starts outside programs: the system file viewer, the web browser, the code editor (IDE).
pub trait Launcher {
    /// Open a file or folder with the system.
    fn open(&self, path: &std::path::Path) -> Result<(), String>;
    /// Open a page in `browser` (an executable path), or the system's default web browser when
    /// empty. Returns what was started, for the log.
    fn open_in_browser(&self, page: &std::path::Path, browser: &str, args: &str) -> Result<String, String>;
    /// Open the project folder (and optionally a file) in a code editor: `auto`, `vscode`,
    /// `webstorm` or `custom` (then `ide_path` + `args` with ${project} / ${file}).
    fn open_in_ide(&self, project: &std::path::Path, file: Option<&std::path::Path>, ide: &str, ide_path: &str, args: &str) -> Result<String, String>;
}
