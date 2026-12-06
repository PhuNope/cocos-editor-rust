//! Build window: platform, mode, defines, then Build / Preview in Browser, and the last report
//! (what was stripped and rewritten, warnings, where the output went).

use egui::{RichText, Ui};

use crate::application::build::{BuildMode, ShaderArtifactBuildOptions, WebModuleBuildOptions};
use crate::application::shader_batch::ShaderBatchBuildOptions;
use crate::extension::api::{Panel, PanelEnv};
use crate::presentation::theme;

#[derive(Default)]
pub struct BuildPanel {
    defines_text: Option<String>,
    package_name: String,
    package_version: String,
    variant_filter:String,
    missing_policy_only:bool,
    variant_page:usize,
    skipped_page:usize,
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
        let pal = theme::palette(ui);
        let build_busy = env.ctx.build_busy();
        let package_busy = env.ctx.packages_busy();
        let o = &mut env.ctx.build_options;
        let defines_text = self.defines_text.get_or_insert_with(|| o.defines.join(", "));
        ui.add_enabled_ui(!build_busy && !package_busy, |ui| {
        egui::Grid::new("build-opts").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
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
                .on_hover_text("Build and Browser Preview only. Requires strict TS project and trusted host tool paths. Runs on a background worker. Cancellation waits for the current operation. Does not compile target scripts or activate managed serialization.");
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
        let module_mode = o.web_modules.is_some();
        let module_error = o.validate_module_mode().err();
        let mut inspect_options=o.clone();
        inspect_options.shader_discovery_only=true;
        if batch_mode {
            ui.label(RichText::new("Scan project assets, discover variants and compile all groups using the recipe. Output: build/shader-batches. Trusted host compiler required. Artifact-only; no playable game.").small().color(pal.text_weak));
            if let Some(error)=&module_error{ui.colored_label(pal.warn,error);}
        } else if shader_mode {
            ui.label(RichText::new("Compiles one explicit Effect request to build/shader-artifacts. Set COCOS_SHADER_NODE, COCOS_SHADER_CLI and COCOS_SHADER_HOST_OPTIONS on the trusted host. Artifact-only; no scene, runtime or browser launch. Debug/Release does not alter explicit shader variants.").small().color(pal.text_weak));
            if let Some(error) = &module_error { ui.colored_label(pal.warn, error); }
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
        ui.separator();
        ui.horizontal(|ui| {
            let label = if batch_mode { "Compile Shader Batches" } else if shader_mode { "Compile Shaders" } else if module_mode { "Build Modules" } else { "Build" };
            if ui.add_enabled(!build_busy && !package_busy && module_error.is_none(), egui::Button::new(RichText::new(label).strong())).clicked() {
                env.ctx.post("build", serde_json::Value::Null);
            }
            if ui.add_enabled(batch_mode&&!build_busy&&!package_busy&&module_error.is_none(),egui::Button::new("Discover Variants")).clicked(){
                self.variant_page=0;self.skipped_page=0;
                env.ctx.start_build(inspect_options.clone(),false);
            }
            if ui.add_enabled(!build_busy && !package_busy && !module_mode && !shader_mode, egui::Button::new("🌐 Preview in Browser")).clicked() {
                env.ctx.post("preview", serde_json::json!({ "target": "browser" }));
            }
            if ui.add_enabled(!shader_mode,egui::Button::new("▶ Preview in Editor")).clicked() {
                env.ctx.post("preview", serde_json::json!({ "target": "editor" }));
            }
        });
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
                    let total=shader.cache_hits+shader.cache_misses;
                    let ratio=if total==0{0.0}else{shader.cache_hits as f32/total as f32};
                    ui.add(egui::ProgressBar::new(ratio).text(format!("Cache: {} hit / {} miss",shader.cache_hits,shader.cache_misses)));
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
                } else if let Some(module) = &r.web_modules {
                    ui.label(RichText::new("Semantic module output — runtime not activated").strong());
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
                        ui.label(format!("{role}: {}",stage.entry_point));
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
