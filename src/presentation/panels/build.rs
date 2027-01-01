//! Build window: platform, mode, defines, then Build / Preview in Browser, and the last report
//! (what was stripped and rewritten, warnings, where the output went).

use egui::{RichText, Ui};

mod shader_context;
mod export_presets;
mod shader_delivery;

use crate::application::build::{BuildMode, ShaderArtifactBuildOptions, WebModuleBuildOptions};
use crate::application::shader_batch::ShaderBatchBuildOptions;
use crate::extension::api::{Panel, PanelEnv};
use crate::presentation::theme;

#[derive(Default)]
pub struct BuildPanel {
    export_panel:export_presets::ExportPanel,
    defines_text: Option<String>,
    package_name: String,
    package_version: String,
    variant_filter:String,
    missing_policy_only:bool,
    variant_page:usize,
    skipped_page:usize,
    recipe_editor:RecipeEditor,
    delivery_panel:shader_delivery::DeliveryPanel,
}

fn edit_roots(ui: &mut Ui, values: &mut Vec<String>, hint: &str, max: usize) {
    ui.vertical(|ui| {
        let mut remove = None;
        for (i, value) in values.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(240.0));
                if ui.small_button("Remove").clicked() { remove = Some(i); }
            });
        }
        if let Some(i) = remove { values.remove(i); }
        if ui.add_enabled(values.len() < max, egui::Button::new("Add path")).clicked() {
            values.push(String::new());
        }
    });
}

impl Panel for BuildPanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        ui.horizontal_wrapped(|ui|{
            if ui.button("FC2/FC3 · Feature Build Profiles").clicked(){env.ctx.ui_requests.push(crate::application::UiRequest::OpenPanel("feature-build-profiles".into()));}
            if let Some(intent)=&env.ctx.build_options.feature_profile_snapshot{ui.label(format!("Clipping intent: {}",intent.profile_id));}
        });
        if let Some(intent)=&env.ctx.build_options.feature_profile_snapshot{
            ui.colored_label(egui::Color32::YELLOW,intent.reject());
            if ui.button("Clear clipping intent / return to independent Build").clicked(){env.ctx.build_options.feature_profile_snapshot=None;}
            else{self.export_panel.show(ui,env.ctx);return}
        }
        self.export_panel.show(ui,env.ctx);
        ui.separator();
        let pal = theme::palette(ui);
        let build_busy = env.ctx.build_busy();
        let package_busy = env.ctx.packages_busy();
        let o = &mut env.ctx.build_options;
        let defines_text = self.defines_text.get_or_insert_with(|| o.defines.join(", "));
        ui.add_enabled_ui(!build_busy && !package_busy, |ui| {
        egui::Grid::new("build-opts").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
            ui.label("EV6 / FC5 Content");
            let mut content_mode=o.event_content.is_some();
            if ui.checkbox(&mut content_mode,"Signed data-only content bundle").changed(){
                if content_mode {*o=crate::application::build::BuildOptions{event_content:Some(Default::default()),..Default::default()};defines_text.clear();}
                else{o.event_content=None;}
            }
            ui.end_row();
            if let Some(c)=&mut o.event_content{
                ui.label("Clipped WebGL2 patch");
                if ui.checkbox(&mut c.feature_content,"FC5 installed ABI / resource objects").changed(){
                    if c.feature_content{c.base="build/exports/base".into();c.candidate="build/exports/candidate".into();}
                    else{c.base="build/web-native-base".into();c.candidate="build/web-native-events".into();}
                }ui.end_row();
                for (label,value) in [("Archived base",&mut c.base),("Candidate",&mut c.candidate),("Bundle ID",&mut c.bundle_id),("Publisher",&mut c.publisher),("Channel",&mut c.channel)]{
                    ui.label(label);ui.text_edit_singleline(value);ui.end_row();
                }
                ui.label("Sequence");ui.add(egui::DragValue::new(&mut c.sequence).range(1..=9_007_199_254_740_991u64));ui.end_row();
                ui.label("New asset root UUIDs");edit_roots(ui,&mut c.roots,if c.feature_content{"new resource UUID"}else{"scene/prefab/SO UUID"},4096);ui.end_row();
                return;
            }
            ui.label("Platform");
            let mut shader_mode = o.shader_artifacts.is_some();
            if ui.checkbox(&mut shader_mode, "Shader artifacts (Linux Vulkan)").changed() {
                o.shader_artifacts = shader_mode.then(ShaderArtifactBuildOptions::default);
                if shader_mode { o.shader_batches=None; }
                o.platform = if shader_mode { "linux-vulkan".into() } else { "web".into() };
            }
            ui.end_row();
            ui.label("Shader pre-compilation");
            let mut batch_mode=o.shader_batches.is_some();
            if ui.checkbox(&mut batch_mode,"Compile shader batches (Linux Vulkan)").changed(){
                o.shader_batches=batch_mode.then(ShaderBatchBuildOptions::default);
                if batch_mode {o.shader_artifacts=None;o.platform="linux-vulkan".into();}
                else {o.platform="web".into();}
            }
            ui.end_row();
            if let Some(config)=&mut o.shader_batches{
                ui.label("Build recipe");
                ui.add(egui::TextEdit::singleline(&mut config.recipe).desired_width(240.0));
                ui.end_row();
                ui.label("Target");
                ui.label("Linux Vulkan · automatic asset catalog");
                ui.end_row();
            } else if let Some(config) = &mut o.shader_artifacts {
                ui.label("Shader request");
                ui.add(egui::TextEdit::singleline(&mut config.request).desired_width(240.0));
                ui.end_row();
                ui.label("Source store");
                ui.add(egui::TextEdit::singleline(&mut config.source_store).desired_width(240.0));
                ui.end_row();
                ui.label("Target");
                ui.label("Linux Vulkan · SPIR-V 1.1");
                ui.end_row();
                ui.label("Shader variants");
                ui.label("Explicit request; no scene scan or automatic discovery");
                ui.end_row();
            } else {
                ui.label("Target");
                ui.label("Web");
                ui.end_row();
            }
            // Existing flags remain editable so the user can resolve conflicts
            // explicitly, rather than silently losing saved build options.
            ui.label("Mode");
            ui.horizontal(|ui| {
                ui.radio_value(&mut o.mode, BuildMode::Debug, "Debug");
                ui.radio_value(&mut o.mode, BuildMode::Release, "Release");
            });
            ui.end_row();
            ui.label("Compilation");
            let mut module_mode = o.web_modules.is_some();
            if ui.checkbox(&mut module_mode, "Semantic module build (experimental)").changed() {
                o.web_modules = module_mode.then(|| WebModuleBuildOptions {
                    entries: vec!["assets/main.ts".into()],
                    declarations: Vec::new(),
                });
            }
            ui.end_row();
            if ui.button("EV5 Native Event Production").on_hover_text("Build minified Release bundle + checked Scene/Prefab/SO native import package (existing compiled Cocos host required)").clicked(){
                o.platform="web".into();o.mode=BuildMode::Release;o.preview=false;
                o.native_scene=true;o.native_prefabs=true;o.semantic_preflight=true;
                o.shader_artifacts=None;o.shader_batches=None;o.shader_discovery_only=false;
                if o.web_modules.is_none(){o.web_modules=Some(WebModuleBuildOptions{entries:vec![],declarations:vec![]});}
            }
            ui.end_row();
            if let Some(config) = &mut o.web_modules {
                ui.label("Entry modules");
                edit_roots(ui, &mut config.entries, "assets/main.ts", 2048);
                ui.end_row();
                ui.label("Declaration roots");
                edit_roots(ui, &mut config.declarations, "types/cc.d.ts", 256);
                ui.end_row();
            }
            ui.label("Native scene");
            ui.checkbox(&mut o.native_scene, "Export Cocos 3.8 .scene")
                .on_hover_text("Strict export for Build only; Preview keeps its existing format. Runtime class/asset IDs: settings/cocos-export.json.");
            ui.end_row();
            ui.label("Native prefabs");
            ui.checkbox(&mut o.native_prefabs, "Export flattened prefabs")
                .on_hover_text("Build only: export plain native prefabs, flatten variants/nested snapshots and allow flattening scene instances when Native scene is enabled. Editor sources stay unchanged.");
            ui.end_row();
            ui.label("Semantic preflight");
            ui.checkbox(&mut o.semantic_preflight, "Validate project TypeScript (experimental)")
                .on_hover_text("Build and Browser Preview only. Requires strict TS project and trusted host tool paths. Runs on a background worker. Cancellation waits for the current operation. For S6 managed graph native artifacts, enable Native scene/prefabs as applicable. Generates exact registry startup; use compiled native host, not legacy Preview.");
            ui.end_row();
            ui.label("Extra defines").on_hover_text("For // #if NAME ... // #endif in scripts. EDITOR is always off in builds.");
            if ui.text_edit_singleline(defines_text).changed() {
                o.defines = defines_text.split([',', ' ']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect();
            }
            ui.end_row();
            ui.label("Active defines");
            let d: Vec<String> = o.effective_defines().into_iter().collect();
            ui.label(RichText::new(d.join(", ")).monospace().small());
            ui.end_row();
        });
        });
        let batch_mode=o.shader_batches.is_some();
        let shader_mode = o.shader_artifacts.is_some() || batch_mode;
        let content_mode=o.event_content.is_some();
        let module_mode = o.web_modules.is_some();
        let module_error = o.validate_module_mode().err();
        let mut inspect_options=o.clone();
        inspect_options.shader_discovery_only=true;
        if content_mode {
            ui.label(RichText::new(if o.event_content.as_ref().is_some_and(|c|c.feature_content){"FC5: archived clipped base + candidate; new immutable data UUIDs only. Preserve remote-content in base. Configure trusted Engine/Node and COCOS_FC5_SIGNING_KEY outside project. No deploy."}else{"EV6: immutable new UUIDs; verified dependencies and compiled base registry. Configure COCOS_SEMANTIC_NODE, COCOS_EV6_SIGN_TOOL, COCOS_EV6_SIGNING_KEY on trusted host."}).small().color(pal.text_weak));
            if let Some(error)=&module_error{ui.colored_label(pal.warn,error);}
        } else if batch_mode {
            ui.label(RichText::new("Scan project assets, discover variants and compile all groups using the recipe. Output: build/shader-batches. Trusted host compiler required. Artifact-only; no playable game.").small().color(pal.text_weak));
            if let Some(error)=&module_error{ui.colored_label(pal.warn,error);}
        } else if shader_mode {
            ui.label(RichText::new("Compiles one explicit Effect request to build/shader-artifacts. Set COCOS_SHADER_NODE, COCOS_SHADER_CLI and COCOS_SHADER_HOST_OPTIONS on the trusted host. Artifact-only; no scene, runtime or browser launch. Debug/Release does not alter explicit shader variants.").small().color(pal.text_weak));
            if let Some(error) = &module_error { ui.colored_label(pal.warn, error); }
        } else if o.native_event_production(){
            ui.label(RichText::new("EV5 production: saved native scenes, flattened prefabs, ScriptableObject and checked callable registry. Release minifies; output build/web-native-events. Supply trusted Node host and project cc declaration roots. Requires matching compiled Cocos Engine host; no legacy preview.").small().color(pal.text_weak));
            if let Some(error)=&module_error{ui.colored_label(pal.warn,error);}
        } else if module_mode {
            ui.label(RichText::new("Compiles explicit Web TypeScript roots to build/web-modules. Requires trusted Node/build-stage.cjs host paths and pinned dependencies. No scene, engine loader or runnable preview.").small().color(pal.text_weak));
            if let Some(error) = &module_error { ui.colored_label(pal.warn, error); }
        } else {
        ui.label(
            RichText::new("Builds remove `if (EDITOR) {…}` blocks and `// #if EDITOR` regions from scripts, and turn `getComponent<T>()` into calls that work at run time (interfaces included).")
                .small()
                .color(pal.text_weak),
        );
        }
        if batch_mode {self.recipe_editor.show(ui,env.ctx,!build_busy&&!package_busy);}
        let recipe_pending=batch_mode&&self.recipe_editor.has_pending_changes();
        ui.separator();
        ui.horizontal(|ui| {
            let label = if content_mode {"Build Signed Content"} else if batch_mode { "Compile Shader Batches" } else if shader_mode { "Compile Shaders" } else if module_mode { "Build Modules" } else { "Build" };
            if ui.add_enabled(!build_busy && !package_busy && !recipe_pending && module_error.is_none(), egui::Button::new(RichText::new(label).strong())).clicked() {
                env.ctx.post("build", serde_json::Value::Null);
            }
            if ui.add_enabled(batch_mode&&!build_busy&&!package_busy&&!recipe_pending&&module_error.is_none(),egui::Button::new("Discover Variants")).clicked(){
                self.variant_page=0;self.skipped_page=0;
                env.ctx.start_build(inspect_options.clone(),false);
            }
            if ui.add_enabled(!build_busy && !package_busy && !content_mode && !module_mode && !shader_mode, egui::Button::new("🌐 Preview in Browser")).clicked() {
                env.ctx.post("preview", serde_json::json!({ "target": "browser" }));
            }
            if ui.add_enabled(!shader_mode&&!content_mode,egui::Button::new("▶ Preview in Editor")).clicked() {
                env.ctx.post("preview", serde_json::json!({ "target": "editor" }));
            }
        });
        if batch_mode {
            ui.horizontal_wrapped(|ui| {
                if ui.add_enabled(!build_busy&&!package_busy&&!recipe_pending&&module_error.is_none()
                    &&env.ctx.has_shader_batch_receipt(),egui::Button::new("Incremental Shader Build")).clicked(){
                    env.ctx.start_incremental_shader_build();
                }
                if env.ctx.has_shader_batch_receipt() {
                    ui.label("Trusted receipt available; previous output is verified before reuse.");
                } else {
                    ui.label("Full compile required to establish a trusted receipt.");
                }
                ui.label("Receipts are saved per project in machine-local user configuration, not project assets.");
            });
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(shader_mode && !batch_mode && !build_busy && !package_busy, egui::Button::new("Save shader profile")).clicked() {
                match env.ctx.save_shader_build_profile() {
                    Ok(()) => env.ctx.console.info("Shader input profile saved to Project Settings"),
                    Err(e) => env.ctx.console.error(e),
                }
            }
            if ui.add_enabled(env.ctx.profile.project.shader_build.is_some() && !build_busy && !package_busy,
                egui::Button::new("Load saved shader profile")).clicked() {
                if let Err(e) = env.ctx.load_shader_build_profile() { env.ctx.console.error(e); }
            }
        });
        ui.horizontal(|ui|{
            if ui.add_enabled(batch_mode&&!build_busy&&!package_busy,egui::Button::new("Save batch profile")).clicked(){
                if let Err(e)=env.ctx.save_shader_batch_build_profile(){env.ctx.console.error(e);}
            }
            if ui.add_enabled(env.ctx.profile.project.shader_batch_build.is_some()&&!build_busy&&!package_busy,egui::Button::new("Load batch profile")).clicked(){
                if let Err(e)=env.ctx.load_shader_batch_build_profile(){env.ctx.console.error(e);}
            }
        });
        self.delivery_panel.show(ui,env.ctx,!build_busy&&!package_busy&&!recipe_pending);
        if let Some(stage) = env.ctx.build_stage() {
            use crate::application::build::BuildStage;
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::Spinner::new());
                ui.label(stage.label());
                if ui.add_enabled(!matches!(stage, BuildStage::Publishing | BuildStage::Cancelling), egui::Button::new("Cancel build")).clicked() {
                    env.ctx.cancel_build();
                }
            });
            if let Some((done,total))=env.ctx.shader_group_progress(){
                ui.add(egui::ProgressBar::new(done as f32/total as f32).text(format!("Verified groups: {done}/{total}")));
            }
            ui.label("Build settings are captured at start; project files are read from disk.");
        }
        ui.separator();
        ui.collapsing("Project packages (npm)", |ui| {
            use crate::application::packages::{PackageAction,valid_name,valid_version};
            let busy=env.ctx.packages_busy();
            ui.label("Explicit host package operations. Experimental Web module compilation resolves supported installed dependencies.");
            ui.add_enabled_ui(!busy && !build_busy, |ui| {
                if ui.button("Refresh package status").clicked(){env.ctx.refresh_packages();}
                match env.ctx.package_status.clone(){
                    None=>{ui.label("Package manager unavailable");}
                    Some(Err(e))=>{ui.colored_label(pal.error,e);}
                    Some(Ok(s))=>{
                        if !s.manifest{
                            if ui.button("Initialize package.json").clicked(){env.ctx.start_package_action(PackageAction::Initialize);}
                        }else{
                            ui.label(format!("Lockfile: {} · node_modules: {}",s.lockfile,s.installed_directory));
                            ui.horizontal_wrapped(|ui|{
                                if ui.button("Create / update lock").clicked(){env.ctx.start_package_action(PackageAction::Lock);}
                                if ui.add_enabled(s.lockfile,egui::Button::new("Restore (npm ci)")).clicked(){env.ctx.start_package_action(PackageAction::Restore);}
                            });
                            ui.horizontal_wrapped(|ui|{
                                ui.add(egui::TextEdit::singleline(&mut self.package_name).hint_text("Package name").desired_width(140.0));
                                ui.add(egui::TextEdit::singleline(&mut self.package_version).hint_text("x.y.z").desired_width(70.0));
                                if ui.add_enabled(valid_name(&self.package_name)&&valid_version(&self.package_version),egui::Button::new("Add / update exact")).clicked(){
                                    env.ctx.start_package_action(PackageAction::Add{name:self.package_name.clone(),version:self.package_version.clone()});
                                }
                            });
                            for (name,spec) in s.dependencies{
                                ui.horizontal_wrapped(|ui|{
                                    ui.label(format!("{name}: {spec}"));
                                    if ui.add_enabled(valid_name(&name),egui::Button::new("Remove")).clicked(){env.ctx.start_package_action(PackageAction::Remove{name});}
                                });
                            }
                            for (name,spec) in s.dev_dependencies{ui.label(format!("dev: {name}: {spec}"));}
                        }
                    }
                }
            });
            if busy{ui.add(egui::Spinner::new());ui.label("npm operation running…");}
            ui.label("Explicit operations only; lifecycle scripts disabled. Restore replaces node_modules.");
        });
        ui.add_space(6.0);
        // Delivery reports can be large (delta object maps). Render borrowed
        // projections in the subpanel, without cloning them every frame.
        let delivery_report=env.ctx.last_build.as_ref().and_then(|r|r.as_ref().ok())
            .is_some_and(|r|r.shader_delivery.is_some()||r.shader_delivery_delta.is_some()||r.shader_transfer.is_some());
        if delivery_report { return; }
        match env.ctx.last_build.clone() {
            None => {
                ui.label(RichText::new("Not built yet").color(pal.text_weak));
            }
            Some(Err(e)) => {
                ui.colored_label(pal.error, format!("Build failed: {e}"));
            }
            Some(Ok(r)) => {
                if let Some(inspection)=&r.shader_inspection{
                    show_shader_variants(ui,inspection,&mut self.variant_filter,&mut self.missing_policy_only,
                        &mut self.variant_page,&mut self.skipped_page);
                } else if let Some(shader)=&r.shader_batches{
                    let index=&shader.index;
                    ui.label(RichText::new("Shader batches — GPU runtime not qualified").strong());
                    ui.label(format!("{} groups · {} PSOs (sum) · {} unique binaries",index.batches.len(),
                        index.batches.iter().map(|b|b.pipeline_count).sum::<usize>(),index.unique_binary_count));
                    ui.label(format!("{:.2} KiB unique / {:.2} KiB logical · {} ms",index.unique_binary_bytes as f64/1024.0,
                        index.logical_binary_bytes as f64/1024.0,r.millis));
                    ui.label(format!("{} reused groups ({} provenance rebound) · {} compiled groups",
                        shader.reused_groups,shader.rebound_groups,index.batches.len().saturating_sub(shader.reused_groups)));
                    let total=shader.cache_hits+shader.cache_misses;
                    if total==0 { ui.label("Stage cache: no compile calls measured"); }
                    else {
                        let ratio=shader.cache_hits as f32/total as f32;
                        ui.add(egui::ProgressBar::new(ratio).text(format!("Stage cache: {} hit / {} miss",shader.cache_hits,shader.cache_misses)));
                    }
                    ui.label(format!("{} hard links · {} duplicate copies",shader.hard_linked_files,shader.copied_duplicate_files));
                    ui.label(RichText::new(&shader.index_sha256).monospace().small());
                } else if let Some(shader) = &r.shader_artifacts {
                    let s = &shader.summary;
                    let m = &s.metrics;
                    ui.label(RichText::new("Shader artifacts — GPU runtime not qualified").strong());
                    ui.label(format!("Manifest: {}", shader.manifest.display()));
                    ui.label(format!("{} stages · {} binaries · {} PSOs", s.stage_count, s.artifact_count, s.pipeline_count));
                    ui.label(format!("{:.2} KiB · {} ms wall time · {:.1} ms stage processing",
                        s.binary_bytes as f64 / 1024.0, r.millis, m.stage_processing_ms));
                    let ratio = if m.unique_stages == 0 { 0.0 } else { m.cache_hits as f32 / m.unique_stages as f32 };
                    ui.add(egui::ProgressBar::new(ratio.clamp(0.0, 1.0))
                        .text(format!("Cache: {} hit / {} miss ({:.0}%)", m.cache_hits, m.cache_misses, ratio * 100.0)));
                    ui.label(RichText::new(&s.manifest_sha256).monospace().small());
                } else if let Some(content)=&r.event_content{
                    ui.label(RichText::new("Signed data-only content bundle").strong());
                    ui.label(format!("{} / sequence {} • {} assets • {} bytes",content.bundle_id,content.sequence,content.assets,content.bytes));
                    ui.label(format!("Manifest: {}",content.out_dir.join("manifest.json").display()));
                    ui.label(RichText::new(&content.manifest_sha256).monospace().small());
                    ui.label(format!("Publisher key: {}",content.key_id));
                } else if let Some(module) = &r.web_modules {
                    ui.label(RichText::new(if r.native_scene.is_some(){"EV5 native event production package — compiled host required"}else{"Semantic module output — runtime not activated"}).strong());
                    if r.native_scene.is_some(){ui.label(format!("{} native scenes · {} prefabs · {} ScriptableObjects",r.scenes,r.native_prefabs.len(),r.native_scriptables.len()));ui.label(format!("Manifest: {}",r.out_dir.join("manifest.json").display()));}
                    ui.label(format!("Bundle: {}", module.bundle.display()));
                    ui.label(format!("Source map: {}", module.source_map.display()));
                    ui.label(format!("{} classes · {} entry modules · {} ms", module.classes, module.entries.len(), r.millis));
                    for entry in &module.entries { ui.label(entry); }
                    ui.label(RichText::new(&module.fingerprint).monospace().small());
                } else {
                egui::Grid::new("build-report").num_columns(2).striped(true).show(ui, |ui| {
                    let rows = [
                        ("Output", r.out_dir.display().to_string()),
                        ("Time", format!("{} ms", r.millis)),
                        ("Scripts", r.scripts.to_string()),
                        ("Files copied", r.files_copied.to_string()),
                        ("Editor-only folders skipped", r.editor_folders_skipped.to_string()),
                        ("EDITOR blocks removed", r.editor_blocks_removed.to_string()),
                        ("#if lines removed", r.directive_lines_removed.to_string()),
                        ("getComponent<Class>() rewritten", r.generic_calls_rewritten.to_string()),
                        ("getComponent<Interface>() rewritten", r.interface_calls_rewritten.to_string()),
                    ];
                    for (k, v) in rows {
                        ui.label(RichText::new(k).color(pal.text_weak));
                        ui.label(v);
                        ui.end_row();
                    }
                });
                if let Some(semantic) = &r.semantic_preflight {
                    ui.label(format!("Semantic preflight: {} classes, {} managed candidates", semantic.classes, semantic.managed_candidates));
                    ui.label(RichText::new(&semantic.fingerprint).monospace().small())
                        .on_hover_text("Host-local authored-source fingerprint; not a build cache key.");
                }
                if let Some(path) = &r.native_scene {
                    ui.label(format!("Native scene: {}",path.display()));
                }
                if !r.native_scriptables.is_empty(){ui.label(format!("Native managed ScriptableObjects: {} (native-scriptables/)",r.native_scriptables.len()));}
                if !r.native_prefabs.is_empty() {
                    ui.label(format!("Native prefabs: {} (flattened; see native-prefabs/)",r.native_prefabs.len()));
                }
                }
                for w in &r.warnings {
                    ui.colored_label(pal.warn, w);
                }
                ui.horizontal(|ui| {
                    if r.shader_inspection.is_none() && ui.button("Open output folder").clicked() {
                        env.ctx.open_path(&r.out_dir);
                    }
                    if let Some(e) = &r.entry
                        && ui.button("Open page").clicked()
                    {
                        env.ctx.open_path(e);
                    }
                });
            }
        }
    }
}


fn page_controls(ui:&mut Ui,id:&str,page:&mut usize,count:usize,page_size:usize){
    let pages=count.div_ceil(page_size).max(1);
    *page=(*page).min(pages-1);
    ui.push_id(id,|ui|ui.horizontal(|ui|{
        if ui.add_enabled(*page>0,egui::Button::new("Previous")).clicked(){*page-=1;}
        ui.label(format!("Page {} / {} · {} entries",*page+1,pages,count));
        if ui.add_enabled(*page+1<pages,egui::Button::new("Next")).clicked(){*page+=1;}
    }));
}
fn show_shader_variants(ui:&mut Ui,report:&crate::application::shader_batch::ShaderVariantInspection,
    filter:&mut String,missing_only:&mut bool,page:&mut usize,skipped_page:&mut usize){
    let pal=theme::palette(ui);
    let counts=&report.summary.counts;
    ui.heading("Shader Variant Collection");
    ui.label(format!("{} groups · {} shader variants · {} consumers · {} skipped passes",
        report.groups.len(),counts.unique_shader_variants,counts.consumers,report.skipped.len()));
    ui.label(format!("{} assets · {} unique source files · {}",report.asset_count,report.source_count,report.recipe));
    if report.has_policy_coverage(){
        ui.label("All discovered groups have a renderer policy. Reflection has not run.");
    }else{
        ui.colored_label(pal.warn,format!("{} groups without policy; build group limit: {}",report.missing_policy_count,report.group_limit));
    }
    ui.label(RichText::new("Read-only snapshot. Rerun discovery after editing project assets or recipe. No shader binaries produced.").small().color(pal.text_weak));
    ui.collapsing("Discovery identity",|ui|{
        for (label,value) in [("Recipe",&report.recipe_sha256),("Catalog",&report.summary.catalog_sha256),
            ("Discovery",&report.summary.discovery_fingerprint)]{
            ui.label(label);ui.label(RichText::new(value).monospace().small());
        }
    });
    ui.horizontal(|ui|{
        let changed=ui.add(egui::TextEdit::singleline(filter).hint_text("Search Effect, macro, package or consumer").char_limit(128)).changed();
        let toggle=ui.checkbox(missing_only,"Missing policy only").changed();
        if changed||toggle{*page=0;}
    });
    let query=filter.trim().to_ascii_lowercase();
    let contains=|s:&str|s.to_ascii_lowercase().contains(&query);
    let filtered:Vec<_>=report.groups.iter().filter(|row|{
        if *missing_only&&row.policy_error.is_none(){return false;}
        let g=&row.group;
        query.is_empty()||contains(&g.effect_uuid)||contains(&g.owner)||contains(&g.key)
            ||row.effect_url.as_deref().is_some_and(contains)
            ||g.defines.iter().any(|(key,value)|contains(key)||contains(&value.to_string()))
            ||g.consumers.iter().any(|c|contains(&c.id)||contains(&c.package))
    }).collect();
    const PAGE:usize=25;
    page_controls(ui,"variant-pages",page,filtered.len(),PAGE);
    egui::ScrollArea::vertical().id_salt("shader-variant-list").max_height(390.0).show(ui,|ui|{
        for row in filtered.iter().skip(*page*PAGE).take(PAGE){
            let g=&row.group;
            ui.push_id(&g.key,|ui|{
                let label=format!("{} · T{} P{} · {} consumer(s) · {}",
                    row.effect_url.as_deref().unwrap_or(&g.effect_uuid),g.technique,g.pass,g.consumers.len(),
                    row.policy_mode.as_deref().unwrap_or("MISSING POLICY"));
                ui.collapsing(label,|ui|{
                    ui.label(format!("Effect UUID: {} · owner: {}",g.effect_uuid,g.owner));
                    ui.label(RichText::new(&g.key).monospace().small());
                    if let Some(error)=&row.policy_error{ui.colored_label(pal.warn,error);}
                    ui.label("Effective macros");
                    if g.defines.is_empty(){ui.label("(none)");}
                    for (key,value) in &g.defines{ui.label(format!("{key} = {value}"));}
                    ui.label("Shader stages");
                    for (role,stage) in &g.stages{
                        ui.label(format!("{role}: {}",stage.entry_point.as_deref().unwrap_or("main")));
                        ui.label(RichText::new(&stage.plan_key).monospace().small());
                    }
                    ui.label("Consumers");
                    for consumer in &g.consumers{
                        ui.label(format!("{} · {} · {}",consumer.kind,consumer.package,consumer.id));
                    }
                });
            });
        }
    });
    ui.collapsing(format!("Skipped passes ({})",report.skipped.len()),|ui|{
        page_controls(ui,"skipped-pages",skipped_page,report.skipped.len(),PAGE);
        for pass in report.skipped.iter().skip(*skipped_page*PAGE).take(PAGE){
            ui.label(format!("{} · {} · T{} P{} · {}: {}",pass.package,pass.id,pass.technique,pass.pass,pass.reason,pass.r#macro));
        }
    });
}

// The form owns a detached draft. Only Save writes to disk.
#[derive(Default)]
struct RecipeEditor{
    document:Option<crate::application::shader_recipe_edit::ShaderRecipeDocument>,
    dirty:bool,
    row:Option<RecipeRow>,
    error:Option<String>,
    retained_page:usize,
    policy_page:usize,
}
#[derive(Clone,Copy,PartialEq,Eq)]
enum RecipeRowKind{Retained,Policy}
struct RecipeRow{
    kind:RecipeRowKind,
    index:Option<usize>,
    package:String,
    id:String,
    effect:String,
    technique:usize,
    pass:usize,
    payload:String,
}
impl RecipeRow{
    fn new(kind:RecipeRowKind)->Self{
        Self{kind,index:None,package:String::new(),id:String::new(),effect:String::new(),technique:0,pass:0,
            payload:if kind==RecipeRowKind::Retained{"[{}]".into()}else{r#"{"mode":"reflected","policy":{}}"#.into()}}
    }
    fn retained(value:&serde_json::Value,index:usize)->Result<Self,String>{
        let value:crate::application::shader_recipe_edit::RetainedShaderVariant=serde_json::from_value(value.clone()).map_err(|e|e.to_string())?;
        Ok(Self{kind:RecipeRowKind::Retained,index:Some(index),package:value.package,id:value.id,effect:value.effect_uuid,
            technique:value.technique,pass:0,payload:serde_json::to_string_pretty(&value.defines).map_err(|e|e.to_string())?})
    }
    fn policy(value:&crate::application::shader_batch::ShaderPassPolicy,index:usize)->Result<Self,String>{
        Ok(Self{kind:RecipeRowKind::Policy,index:Some(index),package:String::new(),id:String::new(),effect:value.effect_uuid.clone(),
            technique:value.technique,pass:value.pass,payload:serde_json::to_string_pretty(&value.preparation).map_err(|e|e.to_string())?})
    }
    fn apply(&self,recipe:&mut crate::application::shader_batch::ShaderBatchRecipe)->Result<(),String>{
        if self.payload.len()>1024*1024{return Err("Shader row payload exceeds 1 MiB".into());}
        match self.kind{
            RecipeRowKind::Retained=>{
                let v=crate::application::shader_recipe_edit::RetainedShaderVariant{package:self.package.clone(),id:self.id.clone(),
                    effect_uuid:self.effect.clone(),technique:self.technique,defines:serde_json::from_str(&self.payload).map_err(|e|e.to_string())?};
                v.validate()?;
                if !recipe.packages.iter().any(|p|p.id==v.package){return Err("Select a declared package".into());}
                if !recipe.effects.contains_key(&v.effect_uuid){return Err("Select a declared Effect UUID".into());}
                let value=serde_json::to_value(v).map_err(|e|e.to_string())?;
                if let Some(index)=self.index{*recipe.retained.get_mut(index).ok_or("Retained row no longer exists")?=value;}
                else{if recipe.retained.len()>=4096{return Err("Retained variant limit exceeded".into());}recipe.retained.push(value);}
            },
            RecipeRowKind::Policy=>{
                let preparation=serde_json::from_str(&self.payload).map_err(|e|e.to_string())?;
                crate::application::shader_recipe_edit::validate_preparation_shape(&preparation)?;
                crate::application::shader_renderer_context::validate_context_for_authoring(&preparation)?;
                if !recipe.effects.contains_key(&self.effect)||self.technique>255||self.pass>1023{
                    return Err("Select a declared Effect and valid technique/pass".into());
                }
                let value=crate::application::shader_batch::ShaderPassPolicy{effect_uuid:self.effect.clone(),
                    technique:self.technique,pass:self.pass,preparation};
                if let Some(index)=self.index{*recipe.policies.get_mut(index).ok_or("Policy row no longer exists")?=value;}
                else{if recipe.policies.len()>=1024{return Err("Policy limit exceeded".into());}recipe.policies.push(value);}
            }
        }
        Ok(())
    }
}
impl RecipeEditor{
    fn has_pending_changes(&self)->bool{self.dirty||self.row.is_some()}
    fn show(&mut self,ui:&mut Ui,ctx:&mut crate::application::EditorContext,enabled:bool){
        ui.collapsing("Shader Recipe Editor",|ui|{
            ui.label("Edit retained variants and pass policies. Save explicitly; discovery/build always read the saved recipe.");
            ui.add_enabled_ui(enabled,|ui|{
                ui.horizontal_wrapped(|ui|{
                    if ui.add_enabled(!self.has_pending_changes(),egui::Button::new("Load recipe")).clicked(){
                        match ctx.load_shader_recipe(){
                            Ok(document)=>{self.document=Some(document);self.error=None;}
                            Err(e)=>self.error=Some(e),
                        }
                    }
                    if ui.add_enabled(self.document.is_some(),egui::Button::new("Discard draft")).clicked(){*self=Self::default();}
                    if ui.add_enabled(self.dirty&&self.row.is_none(),egui::Button::new("Save recipe")).clicked(){
                        if let Some(document)=&self.document{
                            match ctx.save_shader_recipe(document){
                                Ok(saved)=>{self.document=Some(saved);self.dirty=false;self.error=None;ctx.console.info("Shader recipe saved; rerun discovery");}
                                Err(e)=>self.error=Some(e),
                            }
                        }
                    }
                });
                if let Some(document)=&mut self.document{
                    ui.label(format!("{}{}",document.config.recipe,if self.dirty{" (unsaved)"}else{""}));
                    ui.label(RichText::new(&document.sha256).monospace().small());
                    let active=ctx.build_options.shader_batches.as_ref().is_some_and(|c|c.recipe==document.config.recipe);
                    if !active{ui.label("Select this recipe in Build settings before saving.");}
                    if self.row.is_none(){
                        ui.horizontal(|ui|{
                            if ui.button("Add retained variant").clicked(){self.row=Some(RecipeRow::new(RecipeRowKind::Retained));}
                            if ui.button("Add pass policy").clicked(){self.row=Some(RecipeRow::new(RecipeRowKind::Policy));}
                        });
                        // Limit rendered rows to a bounded scroll area, even for a large recipe.
                        let mut remove=None;
                        egui::ScrollArea::vertical().id_salt("shader-recipe-rows").max_height(260.0).show(ui,|ui|{
                            ui.strong(format!("Retained variants ({})",document.recipe.retained.len()));
                            page_controls(ui,"recipe-retained-pages",&mut self.retained_page,document.recipe.retained.len(),25);
                            for (index,value) in document.recipe.retained.iter().enumerate().skip(self.retained_page*25).take(25){
                                ui.push_id(("retained",index),|ui|ui.horizontal_wrapped(|ui|{
                                    ui.label(format!("{} / {} · T{}",value["package"],value["id"],value["technique"]));
                                    if ui.small_button("Edit").clicked(){match RecipeRow::retained(value,index){Ok(row)=>self.row=Some(row),Err(e)=>self.error=Some(e)}}
                                    if ui.small_button("Remove").clicked(){remove=Some((RecipeRowKind::Retained,index));}
                                }));
                            }
                            ui.strong(format!("Pass policies ({})",document.recipe.policies.len()));
                            page_controls(ui,"recipe-policy-pages",&mut self.policy_page,document.recipe.policies.len(),25);
                            for (index,value) in document.recipe.policies.iter().enumerate().skip(self.policy_page*25).take(25){
                                ui.push_id(("policy",index),|ui|ui.horizontal_wrapped(|ui|{
                                    ui.label(format!("{} · T{} P{} · {}",value.effect_uuid,value.technique,value.pass,value.preparation.mode_name()));
                                    if ui.small_button("Edit").clicked(){match RecipeRow::policy(value,index){Ok(row)=>self.row=Some(row),Err(e)=>self.error=Some(e)}}
                                    if ui.small_button("Remove").clicked(){remove=Some((RecipeRowKind::Policy,index));}
                                }));
                            }
                        });
                        if let Some((kind,index))=remove{
                            match kind{RecipeRowKind::Retained=>{document.recipe.retained.remove(index);},
                                RecipeRowKind::Policy=>{document.recipe.policies.remove(index);}}
                            self.dirty=true;self.error=None;
                        }
                    }else if let Some(row)=&mut self.row{
                        let mut apply=false;let mut cancel=false;
                        ui.label(if row.kind==RecipeRowKind::Retained{"Retained variant"}else{"Pass policy"});
                        if row.kind==RecipeRowKind::Retained{
                            egui::ComboBox::from_id_salt("retained-package").selected_text(if row.package.is_empty(){"Select package"}else{&row.package})
                                .show_ui(ui,|ui|{for p in &document.recipe.packages{ui.selectable_value(&mut row.package,p.id.clone(),&p.id);}});
                            ui.horizontal(|ui|{ui.label("ID");ui.add(egui::TextEdit::singleline(&mut row.id).char_limit(128));});
                        }
                        egui::ComboBox::from_id_salt("recipe-effect").selected_text(if row.effect.is_empty(){"Select Effect UUID"}else{&row.effect})
                            .show_ui(ui,|ui|{for effect in document.recipe.effects.keys(){ui.selectable_value(&mut row.effect,effect.clone(),effect);}});
                        ui.horizontal(|ui|{
                            ui.label("Technique");ui.add(egui::DragValue::new(&mut row.technique).range(0..=255));
                            if row.kind==RecipeRowKind::Policy{ui.label("Pass");ui.add(egui::DragValue::new(&mut row.pass).range(0..=1023));}
                        });
                        if row.kind==RecipeRowKind::Policy{
                            if let Err(error)=show_preparation_controls(ui,&mut row.payload){
                                ui.colored_label(theme::palette(ui).warn,error);
                            }
                        }
                        ui.label(if row.kind==RecipeRowKind::Retained{"Per-pass macro maps (JSON array)"}else{"Preparation JSON (complete the renderer policy/context here)"});
                        ui.add(egui::TextEdit::multiline(&mut row.payload).code_editor().desired_rows(8).desired_width(f32::INFINITY).char_limit(1024*1024));
                        ui.horizontal(|ui|{apply=ui.button("Apply to draft").clicked();cancel=ui.button("Cancel row edit").clicked();});
                        if apply{
                            match row.apply(&mut document.recipe){
                                Ok(())=>{self.dirty=true;self.error=None;self.row=None;}
                                Err(e)=>self.error=Some(e),
                            }
                        }else if cancel{self.row=None;self.error=None;}
                    }
                    if self.has_pending_changes(){ui.label("Save or discard pending recipe changes before shader discovery/build.");}
                }
            });
            if let Some(error)=&self.error{ui.colored_label(theme::palette(ui).error,error);}
        });
    }
}

// The JSON payload remains the source of truth for a row. A frame with no
// interaction never serializes it or discards invalid/unfinished raw edits.
fn show_preparation_controls(ui: &mut Ui, payload: &mut String) -> Result<(), String> {
    use crate::application::shader_discovery::ShaderPreparationMode;
    use crate::application::shader_recipe_edit::{
        dynamic_flags, mask_stages, preparation_template, set_dynamic_flag, set_mask_stage,
        validate_preparation_shape, DYNAMIC_STATE_FLAGS, PREPARATION_MODES, UI_MASK_STAGES,
    };
    let mut replacement = None;
    ui.menu_button("Replace payload with mode template", |ui| {
        ui.label("Replaces the entire row payload; existing policy/context is not retained.");
        for name in PREPARATION_MODES {
            if ui.button(name).clicked() {
                replacement = preparation_template(name);
            }
        }
    });
    let mut changed = replacement.is_some();
    let mut mode: ShaderPreparationMode = if let Some(mode) = replacement {
        mode
    } else {
        if payload.len() > 1024 * 1024 { return Err("Preparation payload exceeds 1 MiB".into()); }
        serde_json::from_str(payload).map_err(|e| format!("Complete valid preparation JSON to enable visual controls: {e}"))?
    };
    validate_preparation_shape(&mode)?;
    ui.label(format!("Preparation mode: {}", mode.mode_name()));
    ui.label("Structural editing only. Engine validates the actual renderer.");
    changed |= shader_context::show(ui, &mut mode)?;
    if dynamic_flags(&mode).is_some() {
        ui.strong("Dynamic states");
        for (bit, label) in DYNAMIC_STATE_FLAGS {
            let flags = dynamic_flags(&mode).unwrap_or_default();
            let mut enabled = flags & bit != 0;
            // Dynamic modes always require at least one supported flag.
            if ui.add_enabled(!(enabled && flags == bit), egui::Checkbox::new(&mut enabled, label)).changed() {
                set_dynamic_flag(&mut mode, bit, enabled)?;
                changed = true;
            }
        }
    }
    if mask_stages(&mode).is_some() {
        let mut mask_error = None;
        ui.collapsing("UI mask stages and nesting depths", |ui| {
            ui.label("Select the stages actually used by the renderer. Keep at least one.");
            for (stage, depths) in std::iter::once(("disabled", 0..=0))
                .chain(UI_MASK_STAGES.into_iter().map(|stage| (stage, 1..=8))) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(stage);
                    for depth in depths {
                        let stages = mask_stages(&mode).unwrap_or_default();
                        let mut enabled = stages.iter().any(|v| v["stage"].as_str() == Some(stage) && v["depth"].as_u64() == Some(depth));
                        let can_edit = !(enabled && stages.len() == 1);
                        if ui.add_enabled(can_edit, egui::Checkbox::new(&mut enabled, depth.to_string())).changed() {
                            match set_mask_stage(&mut mode, stage, depth, enabled) {
                                Ok(()) => changed = true,
                                Err(error) => mask_error = Some(error),
                            }
                        }
                    }
                });
            }
        });
        if let Some(error) = mask_error { return Err(error); }
    }
    if changed {
        validate_preparation_shape(&mode)?;
        *payload = serde_json::to_string_pretty(&mode).map_err(|e| e.to_string())?;
    }
    Ok(())
}
