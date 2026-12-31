//! Build pipeline over the project folder: copy assets, transform scripts (strip editor code,
//! rewrite `getComponent<T>()`), generate the interface registry and runtime helpers, export the
//! open scene, and write a web page that previews it.

pub mod ts_transform;
mod output;
mod export;
pub(crate) use export::launch;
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
pub mod shader_artifacts;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::application::build::{BuildControl, BuildInput, BuildOptions, BuildReport, BuildStage, Builder, semantic_preflight_controlled};
use crate::application::semantic_generation::SemanticGenerator;
use crate::infrastructure::semantic_generator::NodeSemanticGenerator;
use crate::infrastructure::{web_compiler::NodeWebCompiler, web_compilation::WebCompileOptions};
use crate::infrastructure::fs_repos::ProjectPaths;
use crate::domain::prefab::PrefabFile;
use crate::infrastructure::scene_export::{LinkPolicy, SceneExport, export_scene_with_policy,
    prefab::{PrefabCatalog, export_prefab}, registry::ProjectRegistry};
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
        if opts.platform.eq_ignore_ascii_case("web-modules") {
            return Err("web-modules is reserved for the semantic module pipeline".into());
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
fn native_registry(paths: &ProjectPaths, files: &[PathBuf]) -> Result<ProjectRegistry,String> {
    let config = paths.root.join("settings").join("cocos-export.json");
    let mut registry: ProjectRegistry = match fs::read_to_string(&config) {
        Ok(text) => serde_json::from_str(&text).map_err(|e|format!("{}: {e}",config.display()))?,
        Err(e) if e.kind()==std::io::ErrorKind::NotFound => ProjectRegistry::default(),
        Err(e) => return Err(format!("{}: {e}",config.display())),
    };
    let identities=crate::infrastructure::asset_identity::Index::load(&paths.root)?;
    registry.restrict_assets(files.iter()
        .filter(|p| !p.extension().and_then(|e|e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("ts") || e.eq_ignore_ascii_case("meta")))
        .map(|p|identities.resolve(&paths.to_url(p))).collect::<Result<_,_>>()?);
    Ok(registry)
}

#[derive(Default)]
struct NativeArtifacts {
    scene: Option<SceneExport>,
    prefabs: Vec<(PathBuf, SceneExport)>,
}

fn prepare_native(paths: &ProjectPaths, input: &BuildInput, files: &[PathBuf], opts: &BuildOptions) -> Result<NativeArtifacts,String> {
    let mut artifacts = NativeArtifacts::default();
    if opts.preview || (!opts.native_scene && !opts.native_prefabs) { return Ok(artifacts); }
    let registry = native_registry(paths,files)?;
    let links = if opts.native_prefabs { LinkPolicy::Flatten } else { LinkPolicy::Reject };
    if opts.native_prefabs {
        let mut catalog = PrefabCatalog::default();
        let identities=crate::infrastructure::asset_identity::Index::load(&paths.root)?;
        catalog.require_stable_identities(identities.migrated());
        let mut source_paths = BTreeMap::new();
        for path in files.iter().filter(|p|p.extension().and_then(|e|e.to_str()).is_some_and(|e|e.eq_ignore_ascii_case("prefab"))) {
            let url = paths.to_url(path);
            let text = fs::read_to_string(path).map_err(|e|format!("{url}: {e}"))?;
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
            artifacts.prefabs.push((rel.to_path_buf(),artifact));
        }
        if opts.native_scene {
            for node in input.scene.nodes() {
                if let Some(link) = &node.prefab {
                    catalog.validate_link(link).map_err(|e|format!("Native scene node {}: {e}",node.id.0))?;
                }
            }
        }
    }
    if opts.native_scene {
        let namespace = input.scene_url.clone().unwrap_or_else(||format!("unsaved:{}",input.scene.name));
        artifacts.scene = Some(export_scene_with_policy(input.scene,&namespace,&registry,links)
            .map_err(|e|format!("Native scene export: {e}"))?);
    }
    Ok(artifacts)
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
        if opts.web_modules.is_some() || opts.shader_artifacts.is_some() || opts.shader_batches.is_some() {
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
        if let Some(config) = &opts.web_modules {
            let compiler = NodeWebCompiler::from_host_environment()?;
            let defines: Vec<_> = opts.effective_defines().into_iter().collect();
            let module = web_modules::publish_web_modules(&self.paths.root, &compiler,
                config.entries.clone(), WebCompileOptions { declarations: config.declarations.clone(), defines: defines.clone() }, control)?;
            return Ok(BuildReport {
                out_dir: module.out_dir.clone(),
                web_modules: Some(module),
                defines,
                millis: started.elapsed().as_millis(),
                warnings: vec!["Module-only output: no scene, asset packaging, engine loader or runnable preview.".into()],
                ..Default::default()
            });
        }
        crate::domain::semantic::managed_authoring::reject_scene(input.scene)?;
        control.advance(BuildStage::Enumerating)?;
        let published = self.out_dir(opts)?;
        let transaction = StagedOutput::begin(&published)?;
        let out = transaction.stage();
        let assets_dir = self.paths.assets_dir();
        let mut files = Vec::new();
        let mut editor_dirs = Vec::new();
        walk(&assets_dir, &mut files, &mut editor_dirs, control)?;
        control.advance(BuildStage::NativePreflight)?;
        let identities=crate::infrastructure::asset_identity::Index::load(&self.paths.root)?;
        // Validate before generating artifacts. The published output stays untouched.
        let physics = physics_web::PhysicsWebExport::prepare(&self.paths.root, opts, control)?;
        let native = prepare_native(&self.paths,input,&files,opts)?;
        if let Some(physics)=&physics {
            if let Some(scene) = &native.scene {
                physics_capability::validate_box2d_web_matrix(scene, "Native scene",physics.collision_matrix.as_ref())?;
            }
            for (path, prefab) in &native.prefabs {
                physics_capability::validate_box2d_web_matrix(prefab, &format!("Native prefab {}", path.display()),physics.collision_matrix.as_ref())?;
            }
        }
        control.advance(BuildStage::SemanticPreflight)?;
        let semantic = if opts.semantic_preflight {
            let generator = generator.ok_or("Semantic preflight: no generator configured")?;
            Some(semantic_preflight_controlled(&self.paths.root, generator, control)
                .map_err(|e| format!("Semantic preflight: {e}"))?)
        } else { None };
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
                tr.add(&r);
                write(&out.join("scripts").join(&rel), &code)?;
                report.scripts += 1;
            } else {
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
        write(&out.join("scenes").join("current.scene.json"), &scene_json)?;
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

        if opts.platform == "web" {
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
        report.warnings = tr.warnings;
        if let Some(physics) = physics {
            physics.stage(out, control)?;
            report.warnings.push("Physics package and external player bootstrap exported; legacy preview does not activate physics, compiled player runtime not qualified.".into());
        }
        if report.semantic_preflight.is_some() {
            report.warnings.push("Semantic preflight validates authored project source only; generated registry is not activated and target scripts are not compiled.".into());
        }
        report.millis = started.elapsed().as_millis();
        write(&out.join("build-report.json"), &serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?)?;
        control.advance(BuildStage::Publishing)?;
        identities.verify_current()?;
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
