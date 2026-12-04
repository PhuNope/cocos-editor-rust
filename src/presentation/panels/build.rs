//! Build window: platform, mode, defines, then Build / Preview in Browser, and the last report
//! (what was stripped and rewritten, warnings, where the output went).

use egui::{RichText, Ui};

use crate::application::build::{BuildMode, WebModuleBuildOptions};
use crate::extension::api::{Panel, PanelEnv};
use crate::presentation::theme;

#[derive(Default)]
pub struct BuildPanel {
    defines_text: Option<String>,
    package_name: String,
    package_version: String,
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
        egui::Grid::new("build-opts").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
            ui.label("Platform");
            egui::ComboBox::from_id_salt("platform").selected_text("Web").show_ui(ui, |ui| {
                ui.selectable_value(&mut o.platform, "web".to_owned(), "Web");
            });
            ui.end_row();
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
        let module_mode = o.web_modules.is_some();
        let module_error = o.validate_module_mode().err();
        if module_mode {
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
            let label = if module_mode { "Build Modules" } else { "Build" };
            if ui.add_enabled(!build_busy && !package_busy && module_error.is_none(), egui::Button::new(RichText::new(label).strong())).clicked() {
                env.ctx.post("build", serde_json::Value::Null);
            }
            if ui.add_enabled(!build_busy && !package_busy && !module_mode, egui::Button::new("🌐 Preview in Browser")).clicked() {
                env.ctx.post("preview", serde_json::json!({ "target": "browser" }));
            }
            if ui.button("▶ Preview in Editor").clicked() {
                env.ctx.post("preview", serde_json::json!({ "target": "editor" }));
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
                if let Some(module) = &r.web_modules {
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
                    if ui.button("Open output folder").clicked() {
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
