//! Build pipeline over the project folder: copy assets, transform scripts (strip editor code,
//! rewrite `getComponent<T>()`), generate the interface registry and runtime helpers, export the
//! open scene, and write a web page that previews it.

pub mod ts_transform;
mod output;
mod export;
pub(crate) use export::launch;
pub(crate) use export::production_package::{production_matrix,package_production,ProductionPackage};
pub(crate) use export::readiness::inspect_exports;
mod physics_web;
pub use physics_web::{configured_physics_backend, FsCollisionMatrixStore};

/// Reuse the verified solver export without publishing an ordinary Web Build.
pub(super) fn stage_authored_preview_solver(root: &Path, out: &Path, control: &BuildControl)
    -> Result<(String, serde_json::Value), String>
{
    let opts = BuildOptions { native_scene: true, ..Default::default() };
    let export = physics_web::PhysicsWebExport::prepare(root, &opts, control)?
        .ok_or("No explicit Physics Web backend configured")?;
    let expected = export.authored_preview_settings()?;
    export.stage(out, control)?;
    Ok(expected)
}
/// Bounded configuration read only, not verification of solver package.
pub(super) fn current_authored_preview_settings(root: &Path) -> Result<(String, serde_json::Value), String> {
    physics_web::current_authored_preview_settings(root)
}
mod physics_capability;
pub mod web_modules;
mod ev6_content;
mod fc5_content;
mod ev5_production;
pub mod shader_artifacts;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::application::build::{BuildControl, BuildInput, BuildOptions, BuildReport, BuildStage, Builder, SemanticPreflightReport};
use crate::application::semantic_generation::{SemanticGenerator,SemanticGenerationService,GeneratedSemanticSnapshot};
use crate::infrastructure::semantic_generator::NodeSemanticGenerator;
use crate::infrastructure::{web_compiler::NodeWebCompiler, web_compilation::WebCompileOptions};
use crate::infrastructure::fs_repos::ProjectPaths;
use crate::domain::prefab::PrefabFile;
use crate::infrastructure::scene_export::{LinkPolicy, SceneExport, export_scene_with_policy,
    prefab::{PrefabCatalog, export_prefab}, registry::{ProjectRegistry,ExportResolver}};
use output::StagedOutput;
use ts_transform::{TransformContext, TransformReport, interface_registry_ts, transform};

const PREVIEW_RUNTIME_JS: &str = include_str!("../../../data/templates/preview-runtime.js");
const PREVIEW_HTML: &str = include_str!("../../../data/templates/preview.html");

pub struct FsBuilder {
    pub paths: ProjectPaths,
}

impl FsBuilder {
    fn out_dir(&self, opts: &BuildOptions) -> Result<PathBuf, String> {
        // Platform is an identifier, never a caller-supplied filesystem path.
        if opts.platform.is_empty() || !opts.platform.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            return Err("Invalid build platform identifier".into());
        }
        if opts.platform.eq_ignore_ascii_case("web-modules")||opts.platform.eq_ignore_ascii_case("web-native-events") {
            return Err("web-modules and web-native-events are reserved for checked compilation".into());
        }
        let name = if opts.preview { format!("{}-preview", opts.platform) } else { opts.platform.clone() };
        Ok(self.paths.root.join("build").join(name))
    }
}

/// Files to build; editor-only folders (named `editor` or marked) are collected separately.
fn walk(dir: &Path, out: &mut Vec<PathBuf>, editor_dirs: &mut Vec<PathBuf>, control: &BuildControl) -> Result<(), String> {
    control.checkpoint()?;
    let entries = fs::read_dir(dir).map_err(|e| format!("Cannot enumerate {}: {e}", dir.display()))?;
    for entry in entries {
        control.checkpoint()?;
        let entry = entry.map_err(|e| format!("Cannot enumerate {}: {e}", dir.display()))?;
        let p = entry.path();
        let n = entry.file_name().to_string_lossy().to_string();
        if n.starts_with('.') || n.ends_with(".tmp") { continue; }
        let kind = entry.file_type().map_err(|e| format!("{}: {e}", p.display()))?;
        if kind.is_symlink() {
            return Err(format!("Symbolic link in build assets is unsupported: {}", p.display()));
        }
        if kind.is_dir() {
            let marker = p.join(crate::domain::asset::EDITOR_ONLY_MARKER);
            if crate::domain::asset::is_editor_folder_name(&n) || marker.try_exists().map_err(|e| format!("{}: {e}", marker.display()))? {
                editor_dirs.push(p);
            } else {
                walk(&p, out, editor_dirs, control)?;
            }
        } else if kind.is_file() {
            if p.extension().and_then(|s|s.to_str()).is_some_and(|s|s.eq_ignore_ascii_case("tileset")||s.eq_ignore_ascii_case("tilemap")||s.eq_ignore_ascii_case("advancedmesh")){
                return Err(format!("Authoring asset must stay in an Editor-only folder: {}",p.display()));
            }
            out.push(p);
        } else {
            return Err(format!("Unsupported asset file type: {}", p.display()));
        }
    }
    Ok(())
}

/// Relative import specifiers of a script that point into an editor-only folder.
fn imports_into(script: &Path, text: &str, editor_dirs: &[PathBuf]) -> Vec<String> {
    let mut bad = Vec::new();
    for (i, _) in text.match_indices("from ") {
        let rest = text[i + 5..].trim_start();
        let Some(q) = rest.chars().next().filter(|c| *c == '\'' || *c == '"') else { continue };
        let Some(end) = rest[1..].find(q) else { continue };
        let spec = &rest[1..1 + end];
        if !spec.starts_with('.') {
            continue;
        }
        let mut p = script.parent().map(Path::to_path_buf).unwrap_or_default();
        for seg in spec.split('/') {
            match seg {
                "." => {}
                ".." => {
                    p.pop();
                }
                s => p.push(s),
            }
        }
        if editor_dirs.iter().any(|d| p.starts_with(d)) {
            bad.push(spec.to_owned());
        }
    }
    bad
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(d) = path.parent() {
        fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Explicit project mapping is optional for built-in-only scenes. It is never inferred
/// from a URL-derived editor UUID. Only assets in the build walk may be resolved.
fn native_registry(paths: &ProjectPaths, files: &[PathBuf]) -> Result<(ProjectRegistry,PathBuf,Option<String>),String> {
    let config = paths.root.join("settings").join("cocos-export.json");
    let raw=match fs::symlink_metadata(&config){
        Ok(_)=>Some(crate::infrastructure::web_compilation::read_plain(&config,2*1024*1024)?),
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>None,
        Err(e)=>return Err(e.to_string()),
    };
    let mut registry:ProjectRegistry=match &raw{Some(bytes)=>serde_json::from_slice(bytes).map_err(|e|format!("{}: {e}",config.display()))?,None=>Default::default()};
    let identities=crate::infrastructure::asset_identity::Index::load(&paths.root)?;
    registry.restrict_assets(files.iter()
        .filter(|p| !p.extension().and_then(|e|e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("ts") || e.eq_ignore_ascii_case("meta")))
        .map(|p|identities.resolve(&paths.to_url(p))).collect::<Result<_,_>>()?);
    Ok((registry,config,raw.as_ref().map(|b|bytes_hash(b))))
}

#[derive(Default)]
struct NativeArtifacts {
    scene: Option<SceneExport>,
    startup_uuid: Option<String>,
    prefabs: Vec<(PathBuf, SceneExport)>,
    scriptables:Vec<(PathBuf,String,SceneExport)>,
    managed_imports:Vec<(String,Vec<serde_json::Value>)>,
    managed_sources:std::collections::BTreeSet<PathBuf>,
    observed:BTreeMap<PathBuf,Option<String>>,
    host_classes:BTreeMap<String,String>,
}
fn native_managed_marker(bytes:&[u8])->bool{crate::domain::semantic::managed_authoring::reject_payload(bytes).is_err()}
fn authored_data(path:&Path)->bool{path.extension().and_then(|e|e.to_str()).is_some_and(|e|matches!(e.to_ascii_lowercase().as_str(),"scene"|"fire"|"prefab"|"asset"))}
fn native_import_uuid(uuid:&str)->Result<(),String>{
    if !crate::infrastructure::scene_export::managed::native_uuid_valid(uuid){return Err("Invalid canonical native import UUID".into())}Ok(())
}
fn bytes_hash(bytes:&[u8])->String{use sha2::{Digest,Sha256};format!("{:x}",Sha256::digest(bytes))}


fn prepare_native(paths: &ProjectPaths, input: &BuildInput, files: &[PathBuf], opts: &BuildOptions,semantic:Option<&crate::domain::semantic::SemanticIndex>) -> Result<NativeArtifacts,String> {
    let mut artifacts = NativeArtifacts::default();
    if opts.preview || (!opts.native_scene && !opts.native_prefabs) { return Ok(artifacts); }
    crate::domain::signals::retired_admission::reject_scene(input.scene)?;
    for file in files.iter().filter(|p|authored_data(p)){let raw=crate::infrastructure::web_compilation::read_plain(file,16*1024*1024)?;crate::domain::signals::retired_admission::reject_payload(&raw).map_err(|e|format!("{}: {e}",file.display()))?;}
    let (mut registry,registry_path,registry_hash)=native_registry(paths,files)?;
    let mut managed_so=vec![];
    if let Some(semantic)=semantic {
        registry.enable_managed(semantic.clone())?;
        let mut used_host_classes=std::collections::BTreeSet::new();
        for class in semantic.classes().filter(|c|!c.is_abstract){
            let id=if crate::domain::signals::event_authoring::builtin_host(&class.class_id){class.class_id.clone()}else{registry.class(&class.class_id).map(|c|c.class_id.clone()).unwrap_or_else(||class.class_id.clone())};
            if (opts.native_event_production()&&id!=class.class_id)||id.trim().is_empty()||!used_host_classes.insert(id.clone()){return Err("Ambiguous native managed host class mapping".into())}
            artifacts.host_classes.insert(class.class_id.clone(),id);
        }
        let ids=crate::infrastructure::asset_identity::Index::load(&paths.root)?;
        artifacts.observed.insert(registry_path,registry_hash);
        if opts.native_prefabs{for path in files.iter().filter(|p|p.extension().and_then(|e|e.to_str()).is_some_and(|e|e.eq_ignore_ascii_case("prefab"))){registry.register_native_asset(&ids.resolve(&paths.to_url(path))?,"cc.Prefab")?;}}
        if opts.native_event_production(){
            for path in files.iter().filter(|p|p.extension().and_then(|e|e.to_str()).is_some_and(|e|matches!(e.to_ascii_lowercase().as_str(),"scene"|"fire"))){
                let url=paths.to_url(path);let uuid=registry.register_native_asset(&ids.resolve(&url)?,"cc.SceneAsset")?;native_import_uuid(&uuid)?;
                if input.scene_url.as_deref()==Some(url.as_str()){artifacts.startup_uuid=Some(uuid);}
            }
            if artifacts.startup_uuid.is_none(){return Err("EV5 production requires a saved startup scene in the project".into())}
        }else if opts.native_scene{if let Some(url)=&input.scene_url{if files.iter().any(|p|paths.to_url(p)==*url){registry.register_native_asset(&ids.resolve(url)?,"cc.SceneAsset")?;}}}
        for path in files.iter().filter(|p|authored_data(p)){
            let b=crate::infrastructure::web_compilation::read_plain(path,16*1024*1024)?;
            artifacts.observed.insert(path.clone(),Some(bytes_hash(&b)));
            if !native_managed_marker(&b){continue}
            let url=paths.to_url(path);let kind=path.extension().and_then(|e|e.to_str()).unwrap_or("").to_ascii_lowercase();
            match kind.as_str(){
                "asset"=>{
                    let text=std::str::from_utf8(&b).map_err(|e|e.to_string())?;
                    let so=crate::domain::scriptable::ScriptableAsset::from_json(text)?;
                    if !so.props.contains_key(crate::domain::semantic::managed_authoring::SLOT){return Err(format!("{url}: invalid managed ScriptableObject file"))}
                    let editor_id=ids.resolve(&url)?;
                    let uuid=registry.register_native_asset(&editor_id,crate::infrastructure::scene_export::managed::SCRIPTABLE_CARRIER)?;
                    native_import_uuid(&uuid)?;
                    registry.register_scriptable(editor_id.clone(),so.type_id.clone())?;
                    managed_so.push((path.clone(),uuid,editor_id,so));artifacts.managed_sources.insert(path.clone());
                },
                "prefab" if opts.native_prefabs=>{artifacts.managed_sources.insert(path.clone());},
                "scene"|"fire" if opts.native_scene&&(opts.native_event_production()||input.scene_url.as_deref()==Some(url.as_str()))=>{artifacts.managed_sources.insert(path.clone());},
                _=>return Err(format!("{url}: managed source has no corresponding native export; enable the correct export or select the scene")),
            }
        }
        for (path,uuid,editor_id,so) in managed_so{
            let rel=path.strip_prefix(paths.assets_dir()).map_err(|e|e.to_string())?.to_path_buf();
            let name=path.file_stem().and_then(|s|s.to_str()).ok_or("Invalid ScriptableObject file name")?;
            let artifact=crate::infrastructure::scene_export::managed::export_scriptable(&so,name,&editor_id,&registry).map_err(|e|e.to_string())?;
            artifacts.managed_imports.push((uuid.clone(),artifact.table.clone()));artifacts.scriptables.push((rel,uuid,artifact));
        }
    }
    let links = if opts.native_prefabs { LinkPolicy::Flatten } else { LinkPolicy::Reject };
    if opts.native_prefabs {
        let mut catalog = PrefabCatalog::default();
        let identities=crate::infrastructure::asset_identity::Index::load(&paths.root)?;
        catalog.require_stable_identities(identities.migrated());
        let mut source_paths = BTreeMap::new();
        for path in files.iter().filter(|p|p.extension().and_then(|e|e.to_str()).is_some_and(|e|e.eq_ignore_ascii_case("prefab"))) {
            let url = paths.to_url(path);
            let text=if semantic.is_some(){
                let b=crate::infrastructure::web_compilation::read_plain(path,16*1024*1024)?;
                if artifacts.observed.get(path)!=Some(&Some(bytes_hash(&b))){return Err(format!("{url}: native prefab changed during preflight"))}
                String::from_utf8(b).map_err(|e|e.to_string())?
            }else{fs::read_to_string(path).map_err(|e|format!("{url}: {e}"))?};
            let file = PrefabFile::from_json(&text).map_err(|e|format!("{url}: {e}"))?;
            catalog.insert_with_uuid(url.clone(),identities.resolve(&url)?,file).map_err(|e|e.to_string())?;
            source_paths.insert(url,path);
        }
        let resolved = catalog.resolve_all().map_err(|e|format!("Native prefab export: {e}"))?;
        for (url,prefab) in resolved {
            let source = source_paths[&url];
            let name = source.file_stem().and_then(|s|s.to_str()).ok_or_else(||format!("Invalid prefab name {url}"))?;
            let rel = source.strip_prefix(paths.assets_dir()).map_err(|e|e.to_string())?;
            let artifact = export_prefab(&prefab,name,&url,&registry,links)
                .map_err(|e|format!("Native prefab export {url}: {e}"))?;
            if semantic.is_some(){
                let editor_id=identities.resolve(&url)?;
                if let Some(uuid)=registry.asset(&editor_id,"cc.Prefab"){native_import_uuid(uuid)?;artifacts.managed_imports.push((uuid.into(),artifact.table.clone()));}
            }
            artifacts.prefabs.push((rel.to_path_buf(),artifact));
        }
        if opts.native_event_production(){
            for path in files.iter().filter(|p|p.extension().and_then(|e|e.to_str()).is_some_and(|e|matches!(e.to_ascii_lowercase().as_str(),"scene"|"fire"))){
                let b=crate::infrastructure::web_compilation::read_plain(path,16*1024*1024)?;
                if artifacts.observed.get(path)!=Some(&Some(bytes_hash(&b))){return Err("EV5 scene changed during native preflight".into())}
                let scene:crate::domain::Scene=serde_json::from_slice(&b).map_err(|e|format!("{}: {e}",paths.to_url(path)))?;scene.validate_loaded_graph()?;
                for node in scene.nodes(){if let Some(link)=&node.prefab{catalog.validate_link(link).map_err(|e|e.to_string())?;}}
            }
        }
        if opts.native_scene {
            for node in input.scene.nodes() {
                if let Some(link) = &node.prefab {
                    catalog.validate_link(link).map_err(|e|format!("Native scene node {}: {e}",node.id.0))?;
                }
            }
        }
    }
    if opts.native_event_production(){
        let ids=crate::infrastructure::asset_identity::Index::load(&paths.root)?;
        for path in files.iter().filter(|p|p.extension().and_then(|e|e.to_str()).is_some_and(|e|matches!(e.to_ascii_lowercase().as_str(),"scene"|"fire"))){
            let url=paths.to_url(path);let b=crate::infrastructure::web_compilation::read_plain(path,16*1024*1024)?;
            if artifacts.observed.get(path)!=Some(&Some(bytes_hash(&b))){return Err(format!("{url}: EV5 scene changed during preflight"))}
            let scene:crate::domain::Scene=serde_json::from_slice(&b).map_err(|e|format!("{url}: {e}"))?;scene.validate_loaded_graph()?;
            let startup=input.scene_url.as_deref()==Some(url.as_str());
            if startup&&scene!=*input.scene{return Err("EV5 production uses saved scenes; save startup scene and retry".into())}
            let result=export_scene_with_policy(&scene,&url,&registry,links).map_err(|e|format!("EV5 native scene {url}: {e}"))?;
            let uuid=registry.asset(&ids.resolve(&url)?,"cc.SceneAsset").ok_or("Missing EV5 scene UUID")?.to_owned();
            artifacts.managed_imports.push((uuid,result.table.clone()));
            if startup{artifacts.scene=Some(result);}
        }
        if artifacts.scene.is_none(){return Err("EV5 startup scene not exported".into())}
    }else if opts.native_scene {
        let namespace = input.scene_url.clone().unwrap_or_else(||format!("unsaved:{}",input.scene.name));
        artifacts.scene = Some(export_scene_with_policy(input.scene,&namespace,&registry,links)
            .map_err(|e|format!("Native scene export: {e}"))?);
        if semantic.is_some(){if let Some(url)=&input.scene_url{
            let ids=crate::infrastructure::asset_identity::Index::load(&paths.root)?;
            if let Some(uuid)=registry.asset(&ids.resolve(url)?,"cc.SceneAsset"){native_import_uuid(uuid)?;artifacts.managed_imports.push((uuid.into(),artifacts.scene.as_ref().unwrap().table.clone()));}
        }}
    }
    Ok(artifacts)
}

fn managed_bootstrap(snapshot:&GeneratedSemanticSnapshot,host_classes:&BTreeMap<String,String>)->Result<String,String>{
    let mut imports=std::collections::BTreeSet::new();
    let mut interfaces=BTreeMap::<String,Vec<String>>::new();
    for class in snapshot.index.classes(){
        if crate::domain::signals::event_authoring::builtin_host(&class.class_id){continue}
        let file=&class.file;
        if !file.starts_with("assets/")||!file.ends_with(".ts")||file.ends_with(".d.ts")||file.contains(['\\',':'])||file.split('/').any(|p|p.is_empty()||p=="."||p==".."||p.eq_ignore_ascii_case("editor")){return Err(format!("Unsupported managed class source {file}"))}
        imports.insert(format!("../../{}",file.trim_end_matches(".ts")));
        if class.category==crate::domain::semantic::ClassCategory::Component&&!class.is_abstract{
            for id in &class.interfaces{interfaces.entry(id.clone()).or_default().push(class.class_id.clone());}
        }
    }
    let mut source=String::from("// Generated S6 native managed startup. Do not edit.\nimport { installNativeManagedRuntime, registerInterfaces } from 'cc';\nlet ready: Promise<void> | undefined;\nexport function initializeNativeManagedRuntime(): Promise<void> {\n return ready ??= Promise.resolve().then(async () => {\n");
    source.push_str(&format!("registerInterfaces({});\n",serde_json::to_string(&interfaces).map_err(|e|e.to_string())?));
    for spec in imports{source.push_str(&format!("await import({});\n",serde_json::to_string(&spec).map_err(|e|e.to_string())?));}
    source.push_str("const {managedBindings,hostSchemas}=await import('./serialization-bindings');\n");
    source.push_str(&format!("installNativeManagedRuntime(managedBindings,hostSchemas,new Map(Object.entries({})));\n",serde_json::to_string(host_classes).map_err(|e|e.to_string())?));
    if snapshot.index.event_artifacts().is_some(){
        source.push_str("const {createCallableRegistry}=await import('./event-callables');\nconst {installNativeEventRuntime}=await import('cc');\ninstallNativeEventRuntime(createCallableRegistry);\n");
    }
    source.push_str("});\n}\n");
    Ok(source)
}

impl crate::application::shader_recipe_edit::ShaderRecipeStore for FsBuilder {
    fn load(&self,config:&crate::application::shader_batch::ShaderBatchBuildOptions)
        ->Result<crate::application::shader_recipe_edit::ShaderRecipeDocument,String>{
        shader_recipe_store::read_document(&self.paths.root,config)
    }
    fn save(&self,document:&crate::application::shader_recipe_edit::ShaderRecipeDocument)
        ->Result<crate::application::shader_recipe_edit::ShaderRecipeDocument,String>{
        shader_recipe_store::save_document(&self.paths.root,document)
    }
}
impl Builder for FsBuilder {
    fn export_preset(&self,request:crate::application::export_presets::Request,control:&BuildControl)->Result<BuildReport,String>{
        export::run(&self.paths,request,control)
    }
    fn run_shader_delivery(&self, action: &crate::application::shader_delivery::ShaderDeliveryAction,
        control: &BuildControl) -> Result<BuildReport,String> {
        use crate::application::shader_delivery::ShaderDeliveryAction;
        action.validate()?;
        let started=Instant::now();
        match action {
            ShaderDeliveryAction::Package { receipt } => {
                let report=shader_delivery::publish_shader_delivery(&self.paths.root,receipt,control)?;
                Ok(BuildReport { out_dir:report.out_dir.clone(), shader_delivery:Some(report),
                    millis:started.elapsed().as_millis(),
                    warnings:vec!["Shader delivery artifacts only; runtime not qualified.".into()], ..Default::default() })
            }
            ShaderDeliveryAction::Transfer { target_sha256, scope, cache_dir } => {
                control.advance(BuildStage::Enumerating)?;
                let target=std::path::absolute(self.paths.root.join("build/shader-delivery")).map_err(|e|e.to_string())?;
                let plan=shader_transfer::plan_shader_transfer(&target,target_sha256,scope,cache_dir.as_deref(),control)?;
                Ok(BuildReport { shader_transfer:Some(plan), millis:started.elapsed().as_millis(),
                    warnings:vec!["Scoped transfer plan only; cache is read-only and GPU runtime is not qualified.".into()], ..Default::default() })
            }
            ShaderDeliveryAction::Compare { base_dir, base_sha256, target_sha256 } => {
                control.advance(BuildStage::Enumerating)?;
                let target=std::path::absolute(self.paths.root.join("build/shader-delivery")).map_err(|e|e.to_string())?;
                let delta=shader_delivery::compare_shader_delivery(base_dir,base_sha256,&target,target_sha256,control)?;
                control.checkpoint()?;
                Ok(BuildReport { shader_delivery_delta:Some(delta), millis:started.elapsed().as_millis(),
                    warnings:vec!["Delta plan only; assumes a complete verified base store. No files downloaded or deleted.".into()], ..Default::default() })
            }
        }
    }
    fn load_shader_batch_receipt(&self)->Result<Option<String>,String>{
        super::shader_receipt_store::ReceiptStore::machine(&self.paths.root)?.load()
    }
    fn build_shader_batches_incremental(&self,opts:&BuildOptions,receipt:&str,control:&BuildControl)->Result<BuildReport,String>{
        opts.validate_module_mode()?;
        let config=opts.shader_batches.as_ref().filter(|_|!opts.shader_discovery_only)
            .ok_or("Incremental build requires shader batch compilation")?;
        let started=Instant::now();
        let shader=shader_batch_profile::build_from_recipe_incremental(&self.paths,config,Some(receipt),control)?;
        Ok(self.shader_batch_report(shader,started))
    }
    fn shader_recipe_store(&self)->Option<&dyn crate::application::shader_recipe_edit::ShaderRecipeStore>{Some(self)}
    fn build(&self, input: &BuildInput, opts: &BuildOptions) -> Result<BuildReport, String> {
        self.build_controlled(input, opts, &BuildControl::default())
    }

    fn build_controlled(&self, input: &BuildInput, opts: &BuildOptions, control: &BuildControl) -> Result<BuildReport, String> {
        control.checkpoint()?;
        opts.validate_module_mode()?;
        if opts.event_content.is_some() || opts.web_modules.is_some() || opts.shader_artifacts.is_some() || opts.shader_batches.is_some() {
            return self.build_with_control(input, opts, None, control);
        }
        let generator = if opts.semantic_preflight {
            Some(NodeSemanticGenerator::from_host_environment()
                .map_err(|e| format!("Semantic preflight: {e}"))?
                .with_control(control.clone()))
        } else { None };
        self.build_with_control(input, opts, generator.as_ref().map(|g| g as &dyn SemanticGenerator), control)
    }
}

impl FsBuilder {
    /// Persist only the successful publication receipt, after StagedOutput
    /// has committed. A receipt write failure cannot undo a valid build.
    fn shader_batch_report(&self,shader:crate::application::shader_batch::ShaderBatchReport,started:Instant)->BuildReport{
        let mut warnings=vec!["Shader batch artifact-only output: not a playable build, GPU runtime not qualified.".into()];
        if let Err(e)=super::shader_receipt_store::ReceiptStore::machine(&self.paths.root)
            .and_then(|store|store.save(&shader.index_sha256)){
            warnings.push(format!("Shader output published, but machine-local receipt could not be saved: {e}. Session reuse remains available."));
        }
        BuildReport{out_dir:shader.out_dir.clone(),shader_batches:Some(shader),millis:started.elapsed().as_millis(),
            warnings,..Default::default()}
    }

    /// Dependency-injection entry point; production uses the trusted host adapter.
    /// When disabled the generator is never called.
    pub fn build_with_generator(
        &self, input: &BuildInput, opts: &BuildOptions,
        generator: Option<&dyn SemanticGenerator>,
    ) -> Result<BuildReport, String> {
        self.build_with_control(input, opts, generator, &BuildControl::default())
    }

    pub fn build_with_control(
        &self, input: &BuildInput, opts: &BuildOptions,
        generator: Option<&dyn SemanticGenerator>, control: &BuildControl,
    ) -> Result<BuildReport, String> {
        control.checkpoint()?;
        opts.validate_module_mode()?;
        let started = Instant::now();
        if let Some(config)=&opts.event_content{return if config.feature_content{fc5_content::publish(&self.paths.root,config,control)}else{ev6_content::publish(&self.paths.root,config,control)}}
        if let Some(config) = &opts.shader_batches {
            if opts.shader_discovery_only {
                let inspection=shader_batch_profile::inspect_recipe(&self.paths,config,control)?;
                return Ok(BuildReport{
                    shader_inspection:Some(inspection),millis:started.elapsed().as_millis(),
                    warnings:vec!["Discovery only: renderer policies are not compiled or GPU qualified.".into()],
                    ..Default::default()
                });
            }
            let shader=shader_batch_profile::build_from_recipe(&self.paths,config,control)?;
            return Ok(self.shader_batch_report(shader,started));
        }
        if let Some(config) = &opts.shader_artifacts {
            let shader_input = shader_artifacts::load_profile_input(&self.paths.root, config, control)?;
            let compiler = crate::infrastructure::shader_compiler::NodeShaderCompiler::from_host_environment()?;
            let shader = shader_artifacts::publish_shader_artifacts(&self.paths.root, &compiler, &shader_input, control)?;
            return Ok(BuildReport {
                out_dir: shader.out_dir.clone(),
                shader_artifacts: Some(shader),
                millis: started.elapsed().as_millis(),
                warnings: vec!["Shader artifact-only output: not a playable build, GPU runtime not qualified.".into()],
                ..Default::default()
            });
        }
        if opts.native_event_production(){
            let compiler=NodeWebCompiler::from_host_environment()?;
            return ev5_production::publish(self,input,opts,&compiler,control)
        }
        if let Some(config) = &opts.web_modules {
            let compiler = NodeWebCompiler::from_host_environment()?;
            let defines: Vec<_> = opts.effective_defines().into_iter().collect();
            let module = web_modules::publish_web_modules(&self.paths.root, &compiler,
                config.entries.clone(), WebCompileOptions { declarations: config.declarations.clone(), defines: defines.clone(),..Default::default() }, control)?;
            return Ok(BuildReport {
                out_dir: module.out_dir.clone(),
                web_modules: Some(module),
                defines,
                millis: started.elapsed().as_millis(),
                warnings: vec!["Module-only output: no scene, asset packaging, engine loader or runnable preview.".into()],
                ..Default::default()
            });
        }
        crate::domain::signals::retired_admission::reject_scene(input.scene)?;
        let active_managed=crate::domain::semantic::managed_authoring::reject_scene(input.scene).is_err();
        control.advance(BuildStage::Enumerating)?;
        let published = self.out_dir(opts)?;
        let transaction = StagedOutput::begin(&published)?;
        let out = transaction.stage();
        let assets_dir = self.paths.assets_dir();
        let mut files = Vec::new();
        let mut editor_dirs = Vec::new();
        walk(&assets_dir, &mut files, &mut editor_dirs, control)?;
        let mut managed=active_managed;
        for f in files.iter().filter(|p|authored_data(p)){control.checkpoint()?;let raw=crate::infrastructure::web_compilation::read_plain(f,16*1024*1024)?;crate::domain::signals::retired_admission::reject_payload(&raw).map_err(|e|format!("{}: {e}",f.display()))?;managed|=native_managed_marker(&raw);}
        if managed&&(opts.preview||!opts.semantic_preflight||!(opts.native_scene||opts.native_prefabs)||active_managed&&!opts.native_scene){
            return Err("Managed graph requires non-preview Native export + fresh Semantic preflight; legacy/managed Camera player cannot load authored graphs".into());
        }
        control.advance(BuildStage::NativePreflight)?;
        let identities=crate::infrastructure::asset_identity::Index::load(&self.paths.root)?;
        // Validate before generating artifacts. The published output stays untouched.
        let physics = physics_web::PhysicsWebExport::prepare(&self.paths.root, opts, control)?;
        let ordinary_native=if managed{None}else{Some(prepare_native(&self.paths,input,&files,opts,None)?)};
        control.advance(BuildStage::SemanticPreflight)?;
        let snapshot=if opts.semantic_preflight{
            let generator=generator.ok_or("Semantic preflight: no generator configured")?;
            let mut service=SemanticGenerationService::default();
            service.refresh(&self.paths.root,generator).map_err(|e|format!("Semantic preflight: {e}"))?;
            Some(service.checked_snapshot(&self.paths.root,generator).map_err(|e|format!("Semantic preflight: {e}"))?.ok_or("Semantic preflight: inputs changed; retry build")?.clone())
        }else{None};
        let native=match ordinary_native{Some(n)=>n,None=>prepare_native(&self.paths,input,&files,opts,snapshot.as_ref().map(|s|&s.index))?};
        if let Some(physics)=&physics {
            if let Some(scene) = &native.scene {
                physics_capability::validate_box2d_web_matrix(scene, "Native scene",physics.collision_matrix.as_ref())?;
            }
            for (path, prefab) in &native.prefabs {
                physics_capability::validate_box2d_web_matrix(prefab, &format!("Native prefab {}", path.display()),physics.collision_matrix.as_ref())?;
            }
        }
        let semantic=snapshot.as_ref().map(|s|SemanticPreflightReport{fingerprint:s.fingerprint.clone(),classes:s.index.classes().count(),managed_candidates:s.index.classes().filter(|c|c.managed_eligible).count()});
        control.advance(BuildStage::WritingArtifacts)?;
        // Write only into the private stage. Reports refer to the published directory.
        // The semantic report describes authored project source, not the transformed output.
        let defines = opts.effective_defines();
        let mut report = BuildReport { out_dir: published.clone(), defines: defines.iter().cloned().collect(), semantic_preflight: semantic, ..Default::default() };
        let mut tr = TransformReport::default();

        report.editor_folders_skipped = editor_dirs.len();
        let mut asset_urls: BTreeMap<String, String> = BTreeMap::new();

        for f in &files {
            control.checkpoint()?;
            let rel = f.strip_prefix(&assets_dir).unwrap_or(f).to_string_lossy().replace('\\', "/");
            let ext = f.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            if ext == "ts" {
                // Scripts: strip editor code, rewrite getComponent<T>().
                let text = fs::read_to_string(f).map_err(|e| e.to_string())?;
                for spec in imports_into(f, &text, &editor_dirs) {
                    tr.warnings.push(format!("{rel}: imports '{spec}' from an editor-only folder; it isn't in the build"));
                }
                let depth = rel.matches('/').count();
                let up = if depth == 0 { "./".to_owned() } else { "../".repeat(depth) };
                let cx = TransformContext { defines: &defines, interfaces: &input.interfaces, helper_import: format!("{up}__generated__/EngineFeatures") };
                let (code, r) = transform(&text, &rel, &cx);
                crate::infrastructure::event_migration::reject_retired_source_copy(&rel,&code)?;
                tr.add(&r);
                write(&out.join("scripts").join(&rel), &code)?;
                report.scripts += 1;
            } else {
                if native.managed_sources.contains(f){continue;}
                if matches!(ext.as_str(),"scene"|"fire"|"prefab"|"asset"){
                    let raw=crate::infrastructure::web_compilation::read_plain(f,16*1024*1024)?;
                    crate::domain::semantic::managed_authoring::reject_payload(&raw)?;
                }
                let to = out.join("assets").join(&rel);
                if let Some(d) = to.parent() {
                    fs::create_dir_all(d).map_err(|e| e.to_string())?;
                }
                fs::copy(f, &to).map_err(|e| format!("{}: {e}", f.display()))?;
                report.files_copied += 1;
                if ext == "scene" {
                    report.scenes += 1;
                }
            }
            let url = format!("db://assets/{rel}");
            if ext!="meta"{
                let id=identities.resolve(&url)?;
                if asset_urls.insert(id,format!("assets/{rel}")).is_some(){return Err("Duplicate build asset UUID".into());}
            }
        }

        // Runtime helpers the transformed scripts import, and the interface registry.
        let generated = out.join("scripts").join("__generated__");
        // Engine features (also part of a custom engine's 'cc'); scripts' 'cc' imports of them
        // are pointed here so builds work with the built-in engine too.
        for (name, text) in crate::infrastructure::engine::FEATURE_FILES {
            control.checkpoint()?;
            if name.ends_with(".ts") {
                write(&generated.join("engine-features").join(name), text)?;
            }
        }
        write(&generated.join("interfaces.gen.ts"), &interface_registry_ts(&input.implementations))?;
        write(&generated.join("EngineFeatures.ts"), "// Generated by the editor. Engine features + this project's interface registry.\nimport './interfaces.gen';\nexport * from './engine-features/index';\n")?;

        // The open scene as the editor has it now (unsaved changes included).
        let scene_json = serde_json::to_string(input.scene).map_err(|e| e.to_string())?;
        if !managed{write(&out.join("scenes").join("current.scene.json"), &scene_json)?;}
        if let Some(native) = native.scene {
            let path=out.join("scenes").join("current.cocos.scene");
            write(&path,&serde_json::to_string_pretty(&native.table).map_err(|e|e.to_string())?)?;
            report.native_scene=Some(published.join("scenes").join("current.cocos.scene"));
            tr.warnings.extend(native.warnings.iter().map(|w|format!("Native scene: {w}")));
        }

        for (relative,artifact) in native.prefabs {
            control.checkpoint()?;
            let path = out.join("native-prefabs").join(&relative);
            let final_path = published.join("native-prefabs").join(relative);
            write(&path,&serde_json::to_string_pretty(&artifact.table).map_err(|e|e.to_string())?)?;
            tr.warnings.extend(artifact.warnings.iter().map(|w|format!("Native prefab {}: {w}",final_path.display())));
            report.native_prefabs.push(final_path);
        }

        for (relative,_,artifact) in native.scriptables{
            control.checkpoint()?;
            write(&out.join("native-scriptables").join(&relative),&serde_json::to_string_pretty(&artifact.table).map_err(|e|e.to_string())?)?;
            report.native_scriptables.push(published.join("native-scriptables").join(relative));
        }
        if managed{
            let s=snapshot.as_ref().ok_or("Managed native bootstrap requires semantic snapshot")?;
            let mut imports=std::collections::BTreeSet::new();
            for (uuid,table) in native.managed_imports{
                if !imports.insert(uuid.clone()){return Err("Native import UUID collision".into())}
                write(&out.join("native-managed/import").join(&uuid[..2]).join(format!("{uuid}.json")),&serde_json::to_string(&table).map_err(|e|e.to_string())?)?;
            }
            let bootstrap=managed_bootstrap(s,&native.host_classes)?;
            let dir=out.join("native-managed/temp/generated");
            write(&dir.join("serialization-bindings.ts"),&s.bindings_source)?;
            write(&dir.join("native-managed-bootstrap.ts"),&bootstrap)?;
            if let Some(events)=s.index.event_artifacts(){
                write(&dir.join("event-callables.ts"),&events.registry.source)?;
                write(&out.join("native-managed/ev3-overlays.json"),&serde_json::to_string(&events.overlays).map_err(|e|e.to_string())?)?;
                write(&out.join("native-managed/ev3-catalog.json"),&serde_json::to_string_pretty(&events.catalog).map_err(|e|e.to_string())?)?;
                report.warnings.push("EV3 native event artifacts: use the captured source overlays (verify captured compiler-visible source text SHA256) when compiling the generated callable registry; do not edit authored project files. EV5 production module delivery remains separate.".into());
            }
            let mut manifest=serde_json::json!({"version":1,"semanticFingerprint":s.fingerprint,"importUuids":imports,"hostRuntimeClasses":native.host_classes,"bootstrap":"temp/generated/native-managed-bootstrap.ts","entry":"initializeNativeManagedRuntime","nativeArtifactOnly":true});
            if s.index.event_artifacts().is_some(){
                manifest["eventRegistry"]=serde_json::json!("temp/generated/event-callables.ts");
                manifest["eventOverlays"]=serde_json::json!("ev3-overlays.json");
                manifest["eventCatalog"]=serde_json::json!("ev3-catalog.json");
            }
            write(&out.join("native-managed/manifest.json"),&serde_json::to_string_pretty(&manifest).map_err(|e|e.to_string())?)?;
            report.warnings.push("S6 native artifacts only: compile the generated bootstrap with original project/cc declarations (or M3 Web Modules) and await initializeNativeManagedRuntime before loading native assets. Unmapped non-managed Cocos dependencies require the project's native asset library. GD15 and legacy Preview intentionally not activated.".into());
        }

        if opts.platform == "web" && !managed {
            let data = serde_json::json!({
                "project": input.project_name,
                "design": { "width": input.design.0, "height": input.design.1 },
                "scene": serde_json::from_str::<serde_json::Value>(&scene_json).unwrap_or_default(),
                "assets": asset_urls,
                "preview": opts.preview,
                "defines": report.defines,
            });
            // Data is embedded so the page also works from file:// (no fetch needed).
            let html = PREVIEW_HTML
                .replace("{{TITLE}}", &escape_html(&input.project_name))
                .replace("{{DATA}}", &serde_json::to_string(&data).unwrap_or_default().replace("</", "<\\/"));
            write(&out.join("index.html"), &html)?;
            write(&out.join("preview-runtime.js"), PREVIEW_RUNTIME_JS)?;
            report.entry = Some(published.join("index.html"));
        }

        report.directive_lines_removed = tr.directive_lines_removed;
        report.editor_blocks_removed = tr.editor_blocks_removed;
        report.generic_calls_rewritten = tr.generic_calls_rewritten;
        report.interface_calls_rewritten = tr.interface_calls_rewritten;
        report.warnings.extend(tr.warnings);
        if let Some(physics) = physics {
            physics.stage(out, control)?;
            report.warnings.push("Physics package and external player bootstrap exported; legacy preview does not activate physics, compiled player runtime not qualified.".into());
        }
        if report.semantic_preflight.is_some()&&!managed {
            report.warnings.push("Semantic preflight validates authored project source only; generated registry is not activated and target scripts are not compiled.".into());
        }
        report.millis = started.elapsed().as_millis();
        write(&out.join("build-report.json"), &serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?)?;
        control.advance(BuildStage::Publishing)?;
        identities.verify_current()?;
        for (path,hash) in native.observed{
            let current=match fs::symlink_metadata(&path){Ok(_)=>Some(bytes_hash(&crate::infrastructure::web_compilation::read_plain(&path,16*1024*1024)?)),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>None,Err(e)=>return Err(e.to_string())};
            if current!=hash{return Err("Native managed input changed; previous output retained".into())}
        }
        if let Some(s)=snapshot.as_ref().filter(|_|managed){
            if !generator.ok_or("Missing semantic generator")?.is_current(&self.paths.root,&s.fingerprint)?{return Err("Semantic source changed before native publication".into())}
        }
        transaction.publish()?;
        Ok(report)
    }
}

pub mod prepared_shaders;

pub mod shader_batches;

pub mod shader_batch_verifier;

mod shader_batch_profile;

mod shader_recipe_store;

pub mod shader_delivery;

pub mod shader_transfer;

#[cfg(test)]
mod gd6c_build_tests{
    use super::*;
    #[test]
    fn tile_authoring_is_excluded_and_misplaced_asset_rejected(){
        let root=std::env::temp_dir().join(format!("gd6c-build-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir_all(root.join("Editor")).unwrap();
        fs::write(root.join("Editor/Map.tilemap"),"{}").unwrap();
        fs::write(root.join("Editor/Tiles.tileset"),"{}").unwrap();
        fs::write(root.join("Editor/Map.advancedmesh"),"{}").unwrap();
        fs::write(root.join("Runtime.json"),"{}").unwrap();
        let mut files=vec![];let mut dirs=vec![];
        walk(&root,&mut files,&mut dirs,&BuildControl::default()).unwrap();
        assert_eq!(files,vec![root.join("Runtime.json")]);assert_eq!(dirs,vec![root.join("Editor")]);
        fs::write(root.join("Misplaced.tilemap"),"{}").unwrap();
        assert!(walk(&root,&mut vec![],&mut vec![],&BuildControl::default()).unwrap_err().contains("Editor-only"));
        fs::remove_file(root.join("Misplaced.tilemap")).unwrap();
        fs::write(root.join("Misplaced.advancedmesh"),"{}").unwrap();
        assert!(walk(&root,&mut vec![],&mut vec![],&BuildControl::default()).unwrap_err().contains("Editor-only"));
        fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod s6_native_build_tests{
    use super::*;
    use crate::domain::{Component,ComponentId,Value,Scene,semantic::{SemanticIndex,SemanticDocument,managed_authoring::{GraphDraft,SLOT},managed_document::ManagedDocument,managed_prefab}};
    use crate::infrastructure::host_process::RunDirectory;
    struct Metadata(GeneratedSemanticSnapshot);
    impl SemanticGenerator for Metadata{
        fn generate(&self,_:&Path)->Result<GeneratedSemanticSnapshot,String>{Ok(self.0.clone())}
        fn is_current(&self,_:&Path,fingerprint:&str)->Result<bool,String>{Ok(fingerprint==self.0.fingerprint)}
    }
    #[test]
    fn s6_native_build_keeps_previous_output_when_unresolved_and_never_publishes_legacy_page(){
        let root=RunDirectory::create().unwrap();let paths=ProjectPaths{root:root.0.clone()};
        fs::create_dir_all(paths.assets_dir()).unwrap();
        let mut schema:serde_json::Value=serde_json::from_slice(include_bytes!("../../../tools/serialization-runtime/fixtures/managed-editor-schema.json")).unwrap();
        let host=schema["classes"].as_array_mut().unwrap().iter_mut().find(|c|c["classId"]=="Host").unwrap();
        host["fields"].as_array_mut().unwrap().retain(|f|matches!(f["name"].as_str(),Some("primary"|"secondary")));
        let metadata=Metadata(GeneratedSemanticSnapshot{index:SemanticIndex::try_from(serde_json::from_value::<SemanticDocument>(schema).unwrap()).unwrap(),bindings_source:"// Generated test bindings fixture.\n".into(),fingerprint:"a".repeat(64)});
        let mut scene=Scene::new("s6");let n=scene.create_node(scene.root,"Owner",None).unwrap();
        let mut document=ManagedDocument::parse(include_bytes!("../../../tools/serialization-runtime/fixtures/managed-editor-graph.json")).unwrap();
        document.props.retain(|k,_|matches!(k.as_str(),"primary"|"secondary"));
        let mut props=BTreeMap::new();managed_prefab::write(&mut props,&GraphDraft{version:1,host:"Host".into(),source:"assets/host.ts".into(),next_id:3,document}).unwrap();
        let cid=ComponentId(scene.alloc_id());scene.node_mut(n).unwrap().components.push(Component{id:cid,type_id:"Host".into(),enabled:true,props});
        fs::write(paths.assets_dir().join("s6.scene"),serde_json::to_vec(&scene).unwrap()).unwrap();
        let builder=FsBuilder{paths};
        fn input(s:&Scene)->BuildInput<'_>{BuildInput{project_name:"s6".into(),scene:s,scene_url:Some("db://assets/s6.scene".into()),design:(640.,480.),interfaces:Default::default(),implementations:Default::default()}}
        assert!(builder.build_with_control(&input(&scene),&BuildOptions::default(),None,&BuildControl::default()).is_err());
        let opts=BuildOptions{native_scene:true,semantic_preflight:true,..Default::default()};
        let report=builder.build_with_control(&input(&scene),&opts,Some(&metadata),&BuildControl::default()).unwrap();
        assert!(report.entry.is_none()&&!report.out_dir.join("index.html").exists()&&!report.out_dir.join("scenes/current.scene.json").exists());
        let path=report.out_dir.join("native-managed/manifest.json");let before=fs::read(&path).unwrap();
        let before_scene=fs::read(report.native_scene.unwrap()).unwrap();
        let mut bad=scene.clone();let p=&mut bad.node_mut(n).unwrap().component_by_id_mut(cid).unwrap().props;
        p.insert(SLOT.into(),Value::String("invalid envelope".into()));
        assert!(builder.build_with_control(&input(&bad),&opts,Some(&metadata),&BuildControl::default()).is_err());
        assert_eq!(fs::read(path).unwrap(),before);assert_eq!(fs::read(report.out_dir.join("scenes/current.cocos.scene")).unwrap(),before_scene);
    }
    #[test]
    #[ignore="requires exact EV3 generated semantic fixture"]
    fn ev3_native_build_publishes_checked_callable_overlay_and_bootstrap(){
        let fixture=std::path::PathBuf::from(std::env::var_os("COCOS_EV3_FIXTURE").expect("missing generated fixture"));
        let index=SemanticIndex::try_from(serde_json::from_slice::<SemanticDocument>(&fs::read(fixture.join("ev3-semantic.json")).unwrap()).unwrap()).unwrap();
        let metadata=Metadata(GeneratedSemanticSnapshot{index:index.clone(),bindings_source:fs::read_to_string(fixture.join("ev3-bindings.ts.txt")).unwrap(),fingerprint:fs::read_to_string(fixture.join("ev3-fingerprint.txt")).unwrap().trim().to_owned()});
        let root=RunDirectory::create().unwrap();let paths=ProjectPaths{root:root.0.clone()};fs::create_dir_all(paths.assets_dir()).unwrap();
        let mut scene=Scene::new("EV3");let n=scene.create_node(scene.root,"Owner",None).unwrap();
        let d=GraphDraft::initialize(&index,"EV3.Host","assets/events.ts",crate::domain::semantic::managed_document::OwnerScope::Scene,&BTreeMap::new()).unwrap();
        let mut props=BTreeMap::new();managed_prefab::write(&mut props,&d).unwrap();
        let cid=ComponentId(scene.alloc_id());scene.node_mut(n).unwrap().components.push(Component{id:cid,type_id:"EV3.Host".into(),enabled:true,props});
        fs::write(paths.assets_dir().join("ev3.scene"),serde_json::to_vec(&scene).unwrap()).unwrap();
        let builder=FsBuilder{paths};
        let input=BuildInput{project_name:"ev3".into(),scene:&scene,scene_url:Some("db://assets/ev3.scene".into()),design:(640.,480.),interfaces:Default::default(),implementations:Default::default()};
        let opts=BuildOptions{native_scene:true,semantic_preflight:true,..Default::default()};
        let report=builder.build_with_control(&input,&opts,Some(&metadata),&BuildControl::default()).unwrap();
        let dir=report.out_dir.join("native-managed");
        assert!(report.entry.is_none()&&!report.out_dir.join("index.html").exists());
        assert_eq!(fs::read_to_string(dir.join("temp/generated/event-callables.ts")).unwrap(),index.event_artifacts().unwrap().registry.source);
        assert!(fs::read_to_string(dir.join("temp/generated/native-managed-bootstrap.ts")).unwrap().contains("installNativeEventRuntime(createCallableRegistry)"));
        assert!(dir.join("ev3-overlays.json").is_file()&&dir.join("ev3-catalog.json").is_file());
        let native=fs::read_to_string(report.native_scene.unwrap()).unwrap();
        let table:serde_json::Value=serde_json::from_str(&native).unwrap();
        let owner=table.as_array().unwrap().iter().find(|r|r["__type__"]=="EV3.Host").unwrap();
        let envelope:serde_json::Value=serde_json::from_str(owner["_managedGraphDocument"].as_str().unwrap()).unwrap();
        assert_eq!(envelope["document"]["props"]["hit"]["t"],"event");assert!(!native.contains(SLOT));
        let manifest=fs::read(dir.join("manifest.json")).unwrap();
        let mut invalid=scene.clone();let props=&mut invalid.node_mut(n).unwrap().component_by_id_mut(cid).unwrap().props;
        let mut draft=managed_prefab::read(props).unwrap().unwrap();
        if let crate::domain::semantic::managed_document::WireValue::Event(d)=draft.document.props.get_mut("hit").unwrap(){d.declaration.event_id="stale".into();}
        managed_prefab::write(props,&draft).unwrap();
        let bad=BuildInput{project_name:"ev3".into(),scene:&invalid,scene_url:Some("db://assets/ev3.scene".into()),design:(640.,480.),interfaces:Default::default(),implementations:Default::default()};
        assert!(builder.build_with_control(&bad,&opts,Some(&metadata),&BuildControl::default()).is_err());
        assert_eq!(fs::read(dir.join("manifest.json")).unwrap(),manifest);
    }

}

/// FC6 explicit local action: pin the existing archived outer receipt. The
/// worker independently verifies its sealed inventory before applying a cap.
pub(crate) fn pin_size_baseline(root:&std::path::Path,id:&str)->Result<String,String>{
    if !crate::application::export_presets::slug(id){return Err("FC6 invalid baseline id".into())}
    let path=root.join("build/exports").join(id);
    for d in [root.join("build"),root.join("build/exports"),path.clone()]{
        if !std::fs::symlink_metadata(d).is_ok_and(|m|m.is_dir()&&super::asset_identity::plain_asset(&m)){return Err("FC6 baseline archive is missing or not plain".into())}
    }
    super::web_compilation::read_plain(&path.join("export-receipt.json"),2*1024*1024).map(crate::domain::feature_profiles::hash)
}

pub(crate) use export::addressable::{inspect_existing as inspect_addressable_output,preview as preview_addressable_output};

pub(crate) use export::addressable::{retain_version as retain_addressable_version,sign_update as sign_addressable_update,SignedUpdateRequest};

pub(crate) use export::addressable::package_production as package_addressable_production;

pub(crate) use export::addressable::migrate_loose as migrate_addressable_loose;
