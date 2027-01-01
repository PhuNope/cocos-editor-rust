//! The eframe application and the composition root (where every layer is wired together).

mod managed_game;

use crate::application::context::RuntimeReservation;
use crate::infrastructure::managed_game_worker::ManagedGameWorkerOwner;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use egui::{RichText, Ui};

use crate::application::EditorContext;
use crate::application::messages::{MessageRouter, register_builtin};
use crate::domain::asset::AssetTypeTable;
use crate::extension::data_driven::DataExtension;
use crate::extension::registry::{EditorExtension, Registries, activate_all};
use crate::infrastructure::fs_repos::{FsAssetRepository, FsSceneRepository, FsSettingsStore, ProjectPaths};
use crate::infrastructure::loader;
use crate::infrastructure::physics_debug_preview_assets::AuthoredPreviewMode;
use crate::presentation::core_extension::CoreExtensionWithDebugger;
use crate::presentation::workbench::Workbench;
use crate::presentation::physics_debug_session_owner::{PhysicsDebuggerExtension, SharedPhysicsDebugger};
use crate::presentation::{menus, shortcuts, theme};

pub struct ScreenshotJob {
    pub path: PathBuf,
    pub frames: u32,
    pub requested: bool,
    pub image: Arc<Mutex<Option<Arc<egui::ColorImage>>>>,
}

pub struct EditorApp {
    ctx: EditorContext,
    reg: Registries,
    router: MessageRouter,
    workbench: Workbench,
    plugins:crate::extension::sdk_activation::Manager,
    palette: super::palette::PaletteWindow,
    screenshot: Option<ScreenshotJob>,
    title: String,
    /// When the engine folder was last checked for changes.
    engine_checked: std::time::Instant,
    /// When the project folder was last checked for outside edits (hot reload).
    project_checked: std::time::Instant,
    recovery_checked: std::time::Instant,
    project_root: PathBuf,
    /// Script editors version last registered.
    script_editors_applied: u64,
    /// Defer normal close until build, Game and debug worker cleanup finish.
    closing_after_cleanup: bool,
    game: ManagedGameWorkerOwner,
    physics_debugger: SharedPhysicsDebugger,
    physics_preview_tools: Result<crate::infrastructure::physics_debug_preview_build::TrustedAuthoredPreviewBuild, String>,
    physics_preview_mode: AuthoredPreviewMode,
}

impl EditorApp {
    /// Composition root: load data, build repositories, activate extensions.
    pub fn new(egui_ctx: &egui::Context, screenshot: Option<PathBuf>, select: Option<String>, panel: Option<String>, launch: LaunchOptions) -> Self {
        let mut errors = Vec::new();
        let profile = loader::load_profile(&mut errors);
        theme::install(egui_ctx, &profile.theme);

        let manifests = loader::load_manifests(&mut errors);
        let mut types = AssetTypeTable::default();
        for m in &manifests {
            for t in &m.manifest.contributions.asset_types {
                types.types.retain(|x| x.id != t.id);
                types.types.push(t.clone());
            }
        }
        let paths = ProjectPaths { root: launch.project.clone().unwrap_or_else(loader::project_root) };
        let scenes = FsSceneRepository { paths: paths.clone() };
        let assets = FsAssetRepository { paths: paths.clone(), types, max_entries: 20_000 };
        let mut ctx = EditorContext::new(profile, Box::new(scenes), Box::new(assets));
        ctx.managed_semantic_host=Some(std::sync::Arc::new(crate::infrastructure::semantic_generator::InspectorSemanticHost));
        ctx.feature_discovery_host=Some(std::sync::Arc::new(crate::infrastructure::feature_discovery::Host));
        ctx.feature_profiles_host=Some(std::sync::Arc::new(crate::infrastructure::feature_profiles::Host));
        let settings=FsSettingsStore::new(paths.clone());
        let plugin_store=crate::infrastructure::plugin_catalog::Store::for_project(&settings.user_dir,&paths.root);
        if screenshot.is_none(){
            ctx.set_scene_recovery_store(Box::new(crate::infrastructure::scene_recovery::FsSceneRecoveryStore::for_project(&settings.user_dir,&paths.root)));
        }
        ctx.set_settings_store(Box::new(settings));
        ctx.physics_backend=crate::infrastructure::build::configured_physics_backend(&paths.root);
        ctx.set_collision_matrix_store(Box::new(crate::infrastructure::build::FsCollisionMatrixStore { root: paths.root.clone() }));
        let editor_dir = loader::locate("extensions").and_then(|p| p.parent().map(|x| x.to_path_buf())).unwrap_or_else(|| paths.root.clone());
        ctx.set_engine_tools(Box::new(crate::infrastructure::engine::FsEngineTools { project: paths.clone(), editor_dir }));
        if screenshot.is_none() {
            ctx.sync_engine_features();
            // Keep the IDE files current (tsconfig, 'cc' and 'cc/env' declarations).
            ctx.update_ide_api();
        }
        ctx.set_package_manager(Box::new(crate::infrastructure::packages::NpmPackages { root: paths.root.clone() }));
        ctx.set_builder(Box::new(crate::infrastructure::build::FsBuilder { paths: paths.clone() }), Box::new(crate::infrastructure::programs::SystemLauncher));

        let mut reg = Registries::default();
        let mut router = MessageRouter::default();
        register_builtin(&mut router);
        let physics_debugger = SharedPhysicsDebugger::default();
        let mut exts: Vec<Box<dyn EditorExtension>> = vec![Box::new(CoreExtensionWithDebugger(physics_debugger.clone())),
            Box::new(PhysicsDebuggerExtension { session: physics_debugger.clone() })];
        exts.extend(manifests.into_iter().map(|m| Box::new(DataExtension { loaded: m }) as Box<dyn EditorExtension>));
        activate_all(&exts, &mut reg, &mut router, &mut ctx);
        // Saved preferences, project settings and shortcut overrides apply over the defaults.
        ctx.load_settings();
        launch.apply(&mut ctx);
        theme::install(egui_ctx, &ctx.profile.theme);
        // Windows native DPI remains owned by eframe. Persist only the extra
        // user zoom; egui's Cmd+0/+/− shortcuts would compete with keymap.
        egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        egui_ctx.set_zoom_factor(ctx.profile.ui_zoom_factor());
        for e in errors {
            ctx.console.error(e);
        }
        ctx.store_set("__messages", serde_json::to_value(router.listing()).unwrap_or_default());

        ctx.set_script_parser(Box::new(crate::infrastructure::ts_scripts::TsSchemaParser));
        ctx.refresh_assets();
        let plugins=crate::extension::sdk_activation::Manager::new(plugin_store,&mut reg,&mut router,&mut ctx);
        ctx.store_set("__messages",serde_json::to_value(router.listing()).unwrap_or_default());
        if let Some(url) = launch.initial_scene.as_deref() {
            // An explicit URL must resolve exactly to a scanned scene asset.
            // Never fall back to another scene or seed one on a failed request.
            if ctx.assets.iter().any(|a| !a.is_dir && a.asset_type == "scene" && a.url == url) {
                ctx.open_scene(url);
            } else {
                ctx.console.error(format!("--scene: scene asset not found: {url}"));
            }
        } else {
            let first_scene = ctx.assets.iter().find(|a| a.asset_type == "scene").map(|a| a.url.clone());
            match first_scene {
                Some(u) => {ctx.open_scene(&u);},
                None => seed_sample_scene(&mut ctx),
            }
        }
        if let Some(name) = select.as_deref().filter(|s| s.starts_with("db://")) {
            ctx.selection.set(crate::application::Selection::Asset(name.to_owned()));
        } else if let Some(name) = select {
            match ctx.scene.nodes().find(|n| n.name == name).map(|n| n.id) {
                Some(id) => ctx.selection.select_node(id),
                None => ctx.console.warn(format!("--select: no node named {name}")),
            }
        }
        let title = format!("Cocos-style Editor (Rust) — {}", ctx.assets_repo().root_label());
        if let Some(p) = panel {
            ctx.ui_requests.push(crate::application::UiRequest::OpenPanel(p));
        }
        if screenshot.is_none(){
            match ctx.list_scene_recovery(){
                Ok(list) if !list.records.is_empty()||!list.warnings.is_empty()=>ctx.ui_requests.push(crate::application::UiRequest::OpenPanel("scene-safety".into())),
                Err(error)=>ctx.console.warn(format!("Recovery inventory unavailable: {error}")),
                _=>{},
            }
        }
        let mut workbench = Workbench::new(loader::load_layout());
        if screenshot.is_none()
            && let Some(saved) = ctx.load_layout_setting()
        {
            workbench.restore(&saved);
        }
        let physics_preview_tools = if screenshot.is_some() {
            Err("Physics preview is disabled in screenshot mode".into())
        } else {
            crate::infrastructure::physics_debug_preview_build::TrustedAuthoredPreviewBuild::from_host_environment()
        };
        let screenshot = screenshot.map(|path| ScreenshotJob { path, frames: 0, requested: false, image: Arc::new(Mutex::new(None)) });
        Self { ctx, reg, router, workbench, plugins, palette: Default::default(), screenshot, title, engine_checked: std::time::Instant::now(), project_checked: std::time::Instant::now(), recovery_checked: std::time::Instant::now(), project_root: paths.root.clone(), script_editors_applied: u64::MAX, closing_after_cleanup: false, game: ManagedGameWorkerOwner::default(), physics_debugger, physics_preview_tools,
            physics_preview_mode: AuthoredPreviewMode::Finite }
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        let pal = theme::palette(ui);
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            let scene = self.ctx.scene_url.clone().unwrap_or_else(|| "unsaved scene".into());
            let dirty = if self.ctx.history.is_dirty() { " ●" } else { "" };
            ui.label(RichText::new(format!("{}{dirty}", scene.trim_start_matches("db://assets/"))).color(pal.text));
            if self.ctx.scene_document_info().iter().any(|row|row.disk_state.conflict()){
                if ui.button("! Scene Safety").on_hover_text("Scene files changed outside Editor").clicked(){
                    self.ctx.post("open-panel",serde_json::json!({"panel":"scene-safety"}));
                }
            }
            ui.separator();
            if ui.add_enabled(self.ctx.history.can_undo(), egui::Button::new("⟲ Undo")).on_hover_text("Undo (Ctrl+Z)").clicked() {
                self.ctx.post("undo", serde_json::Value::Null);
            }
            if ui.add_enabled(self.ctx.history.can_redo(), egui::Button::new("⟳ Redo")).on_hover_text("Redo (Ctrl+Shift+Z)").clicked() {
                self.ctx.post("redo", serde_json::Value::Null);
            }
            if ui.button("💾 Save").on_hover_text("Save scene (Ctrl+S)").clicked() {
                self.ctx.post("save-scene", serde_json::Value::Null);
            }
            ui.separator();
            // Preview target (kept in preferences) + Play, like the original's preview button.
            let mut target = self.ctx.store_get("previewTarget").as_str().unwrap_or("editor").to_owned();
            egui::ComboBox::from_id_salt("preview-target")
                .selected_text(if target == "browser" { "Browser" } else { "Editor" })
                .width(80.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut target, "editor".to_owned(), "Editor").on_hover_text("Game panel inside the editor");
                    ui.selectable_value(&mut target, "browser".to_owned(), "Browser").on_hover_text("Build a preview and open it in the web browser");
                });
            if self.ctx.store_get("previewTarget").as_str() != Some(target.as_str()) {
                self.ctx.store_set("previewTarget", serde_json::Value::from(target.clone()));
                self.ctx.save_settings(crate::application::settings::SettingsScope::Preferences);
            }
            let playing = self.ctx.playing && target == "editor";
            let play = egui::Button::new(if playing { "⏹" } else { "▶" }).selected(playing);
            if ui.add_enabled(!self.ctx.runtime_reserved() && self.ctx.prefab_edit_url().is_none(), play).on_disabled_hover_text("Exit Prefab Stage before Preview").on_hover_text("Preview (Ctrl+P)").clicked() {
                self.ctx.post("preview", serde_json::json!({ "target": target }));
            }
            self.camera_control(ui);
            if ui.button("⚙ Build").on_hover_text("Build (Ctrl+Shift+B)").clicked() {
                self.ctx.post("open-panel", serde_json::json!({ "panel": "build" }));
            }
            ui.separator();
            self.physics_preview_button(ui);
            self.engine_button(ui);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(format!("{} extensions", self.reg.extensions.len())).color(pal.text_weak).small());
            });
        });
    }

    fn physics_preview_button(&mut self, ui: &mut Ui) {
        let (busy, stopping) = {
            let session = self.physics_debugger.borrow();
            (session.busy(), session.stopping())
        };
        let admission = self.configured_physics_preview_admission();
        // Session-local explicit selection, not a runtime capability.
        // A new app always starts in Finite; selection alone never launches.
        for (mode, label, tip) in [
            (AuthoredPreviewMode::Finite, "Finite", "Finite physics-only diagnostic preview"),
            (AuthoredPreviewMode::Continuous, "Continuous", "Continuous geometry-only simulation; Stop or 15-minute limit"),
            (AuthoredPreviewMode::Playback, "Playback", "Controlled simulation with Pause, Resume and Step; Stop or 15-minute limit"),
        ] {
            let selection = ui.add_enabled(!busy && admission.is_ok(),
                egui::Button::new(label).selected(self.physics_preview_mode == mode))
                .on_hover_text(tip)
                .on_disabled_hover_text("Mode is locked while the runtime is reserved or preview is unavailable");
            #[cfg(test)]
            ui.ctx().data_mut(|data| data.insert_temp(egui::Id::unique(("test-physics-preview", label)), selection.rect));
            if selection.clicked() {
                self.physics_preview_mode = mode;
            }
        }
        if busy {
            let stop = ui.add_enabled(!stopping, egui::Button::new(if stopping { "Stopping physics…" } else { "Stop physics" }))
                .on_hover_text("Stop the debug session; the runtime slot remains reserved until cleanup");
            #[cfg(test)]
            ui.ctx().data_mut(|data| data.insert_temp(egui::Id::unique(("test-physics-preview", "stop")), stop.rect));
            if stop.clicked() {
                self.physics_debugger.borrow_mut().request_stop();
                return;
            }
            let result = {
                let session = self.physics_debugger.borrow();
                if session.playback_requested() {
                    let view = session.playback_view(&self.ctx);
                    let access = session.scene_access(&self.ctx);
                    let unavailable = if session.stopping() { "Stopping runtime" }
                        else if !access.permits_geometry() { access.label() }
                        else { "Waiting for confirmed playback state" };
                    super::physics_playback_controls::draw(ui, view, unavailable)
                        .map(|command| session.request_playback(&self.ctx, command))
                } else { None }
            };
            // A click submits at most one intent. On contention or a stale
            // scene, report rejection; never resend from a UI frame.
            if let Some(Err(error)) = result {
                self.ctx.console.error(format!("Physics playback command not queued: {error:?}"));
            }
            return;
        }
        if let Some(label) = self.physics_debugger.borrow().shutdown_label() {
            ui.label(label);
        }
        let tip = match &admission {
            Ok(()) => match self.physics_preview_mode {
                AuthoredPreviewMode::Finite => "Build a finite physics-only diagnostic preview. Not Play Mode.".into(),
                AuthoredPreviewMode::Continuous => "Build a continuous headless physics preview. Stop or 15-minute limit. Not Play Mode.".into(),
                AuthoredPreviewMode::Playback => "Build a verified controlled headless physics preview. Pause, Resume, Step or Stop; 15-minute limit. Not Play Mode.".into(),
            },
            Err(reason) => reason.clone(),
        };
        let start = ui.add_enabled(admission.is_ok(), egui::Button::new("Physics Preview"))
            .on_disabled_hover_text(tip.clone()).on_hover_text(tip);
        #[cfg(test)]
        ui.ctx().data_mut(|data| data.insert_temp(egui::Id::unique(("test-physics-preview", "start")), start.rect));
        if start.clicked() {
            match self.start_configured_physics_preview() {
                Ok(()) => self.ctx.post("open-panel", serde_json::json!({"panel": "physics-debugger"})),
                Err(error) => self.ctx.console.error(error),
            }
        }
    }

    /// Compile Engine: highlighted when the engine's sources changed since the last compile.
    fn engine_button(&mut self, ui: &mut Ui) {
        use crate::application::engine::EngineKind;
        let pal = theme::palette(ui);
        let info = &self.ctx.engine_info;
        let busy = self.ctx.engine_job().is_some();
        let where_ = info.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "not found".into());
        let (label, tip) = match (busy, info.kind, info.changed) {
            (true, _, _) => ("⏳ Engine…".to_owned(), "An engine job is running (see Console)".to_owned()),
            (false, EngineKind::Custom, true) => ("⚠ Build Engine".to_owned(), format!("The engine changed since it was last compiled.\nCompile it and update the IDE API.\n{where_}")),
            (false, EngineKind::Custom, false) => ("🔧 Build Engine".to_owned(), format!("Custom engine {} {}\n{where_}", info.name, info.version)),
            (false, EngineKind::Builtin, _) => ("🔧 Engine".to_owned(), format!("Cocos Creator built-in engine {}\n{where_}\nClick to update the IDE API. Change or customise the engine in the Dashboard.", info.version)),
            (false, EngineKind::Missing, _) => ("🔧 Engine".to_owned(), "No engine found. Choose one for this project in the Dashboard.".to_owned()),
        };
        let mut b = egui::Button::new(if info.changed && !busy { RichText::new(label).color(pal.warn) } else { RichText::new(label) });
        if info.changed && !busy {
            b = b.stroke(egui::Stroke::new(1.0, pal.warn));
        }
        let r = ui.add_enabled(!busy, b).on_hover_text(tip);
        if r.clicked() {
            self.ctx.post("compile-engine", serde_json::Value::Null);
        }
        r.context_menu(|ui| {
            for (label, msg) in [("Compile Engine", "compile-engine"), ("Update API for IDE", "update-ide-api"), ("Open Engine Folder", "open-engine-folder")] {
                if ui.button(label).clicked() {
                    self.ctx.post(msg, serde_json::Value::Null);
                    ui.close();
                }
            }
        });
        if busy {
            ui.add(egui::Spinner::new());
        }
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        let pal = theme::palette(ui);
        ui.horizontal(|ui| {
            let c = &self.ctx;
            ui.label(RichText::new(format!("Nodes: {}", c.scene.len().saturating_sub(1))).small().color(pal.text_weak));
            ui.label(RichText::new(format!("Selected: {}", c.selection.nodes().len())).small().color(pal.text_weak));
            if let Some(l) = c.history.undo_label() {
                ui.label(RichText::new(format!("Last: {l}")).small().color(pal.text_weak));
            }
            let errors = c.console.count(crate::application::console::LogLevel::Error);
            let warns = c.console.count(crate::application::console::LogLevel::Warn);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).small().color(pal.text_weak));
                if errors > 0 {
                    ui.label(RichText::new(format!("✖ {errors}")).small().color(pal.error));
                }
                if warns > 0 {
                    ui.label(RichText::new(format!("⚠ {warns}")).small().color(pal.warn));
                }
                if let Some(last) = c.console.entries().last() {
                    ui.label(RichText::new(&last.text).small().color(pal.text_weak));
                }
            });
        });
    }

    fn drive_screenshot(&mut self, ctx: &egui::Context) {
        let Some(job) = &mut self.screenshot else { return };
        ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
        ctx.request_repaint();
        job.frames += 1;
        if job.frames >= 120 && !job.requested {
            job.requested = true;
            let slot = job.image.clone();
            ctx.request_screenshot(move |img| {
                if let Ok(mut s) = slot.lock() {
                    *s = Some(img);
                }
            });
        }
        let taken = job.image.lock().ok().and_then(|mut s| s.take());
        if let Some(img) = taken {
            let [w, h] = img.size;
            let bytes: Vec<u8> = img.pixels.iter().flat_map(|p| p.to_array()).collect();
            if let Some(dir) = job.path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            match image::save_buffer(&job.path, &bytes, w as u32, h as u32, image::ExtendedColorType::Rgba8) {
                Ok(()) => println!("saved screenshot to {}", job.path.display()),
                Err(e) => eprintln!("could not save screenshot: {e}"),
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        // Safety net: never hang if the screenshot never arrives.
        if job.frames > 1200 {
            eprintln!("screenshot timed out");
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for EditorApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        self.draw(ui);
    }
}

impl EditorApp {
    /// True consumes this frame. Do not pump commands while draining workers.
    fn closing_frame(&mut self, ui: &mut Ui) -> bool {
        let ctx = ui.ctx().clone();
        let requested = ctx.input(|input| input.viewport().close_requested());
        if requested {
            if !self.closing_after_cleanup && (self.ctx.pending_scene_close().is_some() || self.ctx.pending_prefab_close().is_some()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                return false;
            }
            if !self.closing_after_cleanup && self.ctx.workspace_has_dirty_documents() {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                // A dirty prefab or running worker must be handled through its
                // existing owner before a document close decision is admitted.
                if !self.ctx.request_quit_scene_documents() {
                    self.ctx.console.warn("Save/exit prefab or stop running operations before closing");
                }
                self.ctx.ui_requests.push(crate::application::UiRequest::OpenPanel("scene-documents".into()));
                ctx.request_repaint();
                return true;
            }
            if !self.closing_after_cleanup && !self.ctx.build_busy()
                && !self.physics_debugger.borrow().busy() && self.game.session().is_none()
            {
                // An idle close must not launch queued work on its final frame.
                return true;
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            if !self.closing_after_cleanup {
                self.closing_after_cleanup = true;
                self.ctx.request_build_shutdown();
                self.physics_debugger.borrow_mut().request_stop();
                if let Some(id) = self.game.session() {
                    self.stop_managed_game(id).expect("current game session");
                }
            }
        }
        if !self.closing_after_cleanup { return false; }
        ui.vertical_centered(|ui| {
            ui.add(egui::Spinner::new());
            ui.label("Closing after worker cleanup...");
            if let Some(stage) = self.ctx.build_stage() { ui.label(stage.label()); }
        });
        let building = self.ctx.poll_build();
        let debugging = self.poll_physics_debug_session();
        let gaming = self.poll_managed_game();
        if building || debugging || gaming || requested {
            // Never send Close and CancelClose together on a repeated request.
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        } else {
            // Keep admission closed until the platform consumes Close.
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        true
    }

    /// The editor's state (UI tests check what an interaction did).
    pub fn context(&self) -> &EditorContext {
        &self.ctx
    }

    /// Explicit composition-root seam for a trusted runtime owner. No
    /// launch from menus, persisted settings, screenshots or messages.
    /// Reject while closing, screenshotting, or an old worker is owned.
    pub fn attach_physics_debug_worker(&mut self, worker: crate::infrastructure::physics_debug_worker::PhysicsDebugWorker)
        -> Result<(), crate::infrastructure::physics_debug_worker::PhysicsDebugWorker>
    {
        if self.check_runtime_admission().is_err() { return Err(worker); }
        self.physics_debugger.borrow_mut().attach(worker)?;
        self.ctx.set_runtime_reservation(Some(RuntimeReservation::Physics));
        Ok(())
    }

    fn check_runtime_admission(&self) -> Result<(), crate::presentation::physics_debug_session_owner::PreviewStartError> {
        use crate::presentation::physics_debug_session_owner::PreviewStartError;
        if self.closing_after_cleanup { return Err(PreviewStartError::Closing); }
        if self.screenshot.is_some() { return Err(PreviewStartError::Screenshot); }
        if self.ctx.build_busy() { return Err(PreviewStartError::BuildActive); }
        if self.ctx.playing { return Err(PreviewStartError::PlayActive); }
        if self.ctx.packages_busy() { return Err(PreviewStartError::PackageActive); }
        if self.ctx.engine_job().is_some() { return Err(PreviewStartError::EngineActive); }
        if self.ctx.runtime_reserved() || self.physics_debugger.borrow().busy() { return Err(PreviewStartError::Busy); }
        Ok(())
    }

    fn configured_physics_preview_admission(&self) -> Result<(), String> {
        self.check_runtime_admission().map_err(|e| format!("Physics preview unavailable: {e:?}"))?;
        if self.ctx.prefab_edit_url().is_some() {
            return Err("Exit Prefab Edit before starting Physics Preview".into());
        }
        self.physics_preview_tools.as_ref().map(|_| ()).map_err(Clone::clone)
    }

    fn start_configured_physics_preview(&mut self) -> Result<(), String> {
        self.configured_physics_preview_admission()?;
        let request = self.physics_preview_tools.clone()?.with_simulation_mode(self.physics_preview_mode);
        let snapshot = self.ctx.capture_build_snapshot();
        self.start_build_authored_physics_preview(request, snapshot)
            .map_err(|e| format!("Start Physics Preview: {e:?}"))
    }

    /// Release the application reservation only after worker cleanup/join.
    fn poll_physics_debug_session(&mut self) -> bool {
        let busy = self.physics_debugger.borrow_mut().poll();
        if !busy && self.ctx.physics_preview_reserved() {
            self.ctx.set_runtime_reservation(None);
        }
        busy
    }

    /// Trusted caller supplies a completed stable compiled preview and
    /// explicit executables. No menu/message/CLI auto-launch yet.
    pub fn start_trusted_physics_preview(&mut self,
        request: crate::infrastructure::physics_debug_preview_launch::TrustedCompiledPreview)
        -> Result<(), crate::presentation::physics_debug_session_owner::PreviewStartError>
    {
        self.check_runtime_admission()?;
        self.physics_debugger.borrow_mut().start_trusted_preview(request)?;
        self.ctx.set_runtime_reservation(Some(RuntimeReservation::Physics));
        Ok(())
    }

    /// Explicit trusted authored handoff: use the retained build snapshot,
    /// never infer association from receipt or the current open scene.
    /// Association remains pending until the owned typed worker connects.
    pub fn start_trusted_authored_physics_preview(&mut self,
        request: crate::infrastructure::physics_debug_preview_launch::TrustedCompiledPreview,
        snapshot: crate::application::build::BuildSnapshot)
        -> Result<(), crate::presentation::physics_debug_session_owner::PreviewStartError>
    {
        self.check_runtime_admission()?;
        self.physics_debugger.borrow_mut().start_trusted_authored_preview(request, snapshot)?;
        self.ctx.set_runtime_reservation(Some(RuntimeReservation::Physics));
        Ok(())
    }

    /// Explicit one-shot physics-only build/launch for the open project.
    /// Capture the submitted snapshot before invoking this API. No menu or
    /// automatic production Play Mode integration.
    pub fn start_build_authored_physics_preview(&mut self,
        request: crate::infrastructure::physics_debug_preview_build::TrustedAuthoredPreviewBuild,
        snapshot: crate::application::build::BuildSnapshot)
        -> Result<(), crate::presentation::physics_debug_session_owner::PreviewStartError>
    {
        self.check_runtime_admission()?;
        self.physics_debugger.borrow_mut().start_build_authored_preview(request, self.project_root.clone(), snapshot)?;
        self.ctx.set_runtime_reservation(Some(RuntimeReservation::Physics));
        Ok(())
    }

    /// One frame of the whole editor (eframe calls it; UI tests drive it without a window).
    pub fn draw(&mut self, ui: &mut Ui) {
        let ectx = ui.ctx().clone();
        if self.closing_frame(ui) { return; }
        if self.ctx.pending_prefab_close().is_some(){
            egui::CentralPanel::default().show(ui,|ui|{
                ui.centered_and_justified(|ui|ui.label("Prefab Stage"));
            });
            super::scene_tabs::prefab_close_dialog(&ectx,&mut self.ctx);
            self.plugins.pump(&mut self.reg,&mut self.router,&mut self.ctx,&mut self.workbench);
        self.router.pump(&mut self.ctx);
            ectx.request_repaint();
            return;
        }
        if self.ctx.pending_scene_close().is_some() {
            egui::CentralPanel::default().show(ui,|ui|{
                ui.centered_and_justified(|ui|ui.label("Scene Documents"));
            });
            super::scene_tabs::close_dialog(&ectx,&mut self.ctx);
            self.router.pump(&mut self.ctx);
            if self.ctx.take_scene_quit_approval() {
                self.closing_after_cleanup=true;
                self.ctx.request_build_shutdown();
                self.physics_debugger.borrow_mut().request_stop();
                if let Some(id)=self.game.session() { let _=self.stop_managed_game(id); }
            }
            ectx.request_repaint();
            return;
        }
        self.ctx.normalize_editor_selection();
        if !self.ctx.runtime_reserved()&&!ectx.egui_wants_keyboard_input()&&!self.palette.is_open(){
            let play=ectx.input(|i|if i.modifiers.is_none()&&i.key_pressed(egui::Key::F5){Some(true)}else if i.modifiers.is_none()&&i.key_pressed(egui::Key::F6){Some(false)}else{None});
            if let Some(project)=play{self.ctx.ui_requests.push(crate::application::UiRequest::PlayGameDebug(project));}
        }
        if (self.ctx.debug_source.is_some()||self.ctx.material_preview.is_some())&&ectx.input(|i|i.modifiers.is_none()&&i.key_pressed(egui::Key::F8)){self.ctx.ui_requests.push(crate::application::UiRequest::StopGameDebug);}
        self.process_scene3d_requests(&ectx);
        self.palette.capture_keys(&ectx);
        self.drive_screenshot(&ectx);
        let gaming = self.poll_managed_game();
        if self.poll_physics_debug_session() || gaming || self.ctx.ui_requests.iter().any(|r|matches!(r,crate::application::UiRequest::RestartScene3d(..)|crate::application::UiRequest::PlayGameDebug(..)|crate::application::UiRequest::StopGameDebug|crate::application::UiRequest::PreviewMaterial(..))) {
            ectx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        let dirty = if self.ctx.history.is_dirty() { " *" } else { "" };
        ectx.send_viewport_cmd(egui::ViewportCommand::Title(format!("{}{dirty}", self.title)));

        let pal = theme::palette(ui);
        egui::Panel::top("menubar").frame(egui::Frame::new().fill(pal.fill_emphasis).inner_margin(egui::Margin::symmetric(4, 2))).show(ui, |ui| {
            menus::menu_bar(ui, &mut self.ctx, &self.reg);
        });
        egui::Panel::top("toolbar").frame(egui::Frame::new().fill(pal.fill_important).inner_margin(egui::Margin::symmetric(4, 3))).show(ui, |ui| self.toolbar(ui));
        // Keep legacy single-scene layout geometry unchanged. Once the scene
        // workspace is engaged, expose a dedicated native tab strip.
        if self.ctx.prefab_edit_url().is_some(){
            egui::Panel::top("prefab-stage").frame(egui::Frame::new().fill(pal.fill_emphasis).inner_margin(egui::Margin::symmetric(4,2))).show(ui,|ui|{
                super::scene_tabs::prefab_stage_bar(ui,&mut self.ctx);
            });
        } else if self.ctx.scene_documents_engaged() {
            egui::Panel::top("scene-tabs").frame(egui::Frame::new().fill(pal.fill_emphasis).inner_margin(egui::Margin::symmetric(4,2))).show(ui,|ui|{
                super::scene_tabs::show(ui,&mut self.ctx);
            });
        }

        egui::Panel::bottom("status").frame(egui::Frame::new().fill(pal.fill_emphasis).inner_margin(egui::Margin::symmetric(6, 2))).show(ui, |ui| self.status_bar(ui));
        self.ctx.camera_visible = false;
        let was_captured = self.ctx.camera_captured;
        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal.border)).show(ui, |ui| {
            self.workbench.show(ui, &mut self.ctx, &self.reg);
        });

        if self.ctx.camera_captured && !self.ctx.camera_visible {
            if let (Some(frame), Some(input)) = (&self.ctx.camera_frame, &self.ctx.camera_input) {
                input.submit(frame.session, crate::application::camera_input::CameraEvent::Reset);
            }
            self.ctx.camera_captured = false;
        }
        if !was_captured && !self.ctx.camera_captured && !self.palette.is_open() {
            shortcuts::process(&ectx, self.workbench.focused.as_deref(), &mut self.ctx);
        }
        // Hot reload: notice scripts and files changed outside the editor.
        if self.screenshot.is_none() && self.project_checked.elapsed() > std::time::Duration::from_secs(2) && !ectx.input(|i| i.pointer.any_down()) {
            self.project_checked = std::time::Instant::now();
            self.ctx.poll_project_changes();
            self.ctx.poll_one_scene_file();
            self.ctx.physics_backend=crate::infrastructure::build::configured_physics_backend(&self.project_root);
            ectx.request_repaint_after(std::time::Duration::from_secs(2));
        }
        if self.screenshot.is_none() && self.recovery_checked.elapsed()>=std::time::Duration::from_secs(30)
            && !ectx.input(|i|i.pointer.any_down()){
            self.recovery_checked=std::time::Instant::now();
            self.ctx.capture_scene_recovery();
            ectx.request_repaint_after(std::time::Duration::from_secs(30));
        }
        if self.ctx.script_editors_version != self.script_editors_applied {
            self.script_editors_applied = self.ctx.script_editors_version;
            crate::extension::data_driven::apply_script_editors(&mut self.reg, &mut self.router, &mut self.ctx);
        }
        if let Some(n) = crate::presentation::ping::take_select_request(&ectx)
            && self.ctx.editor_can_select(n)
        {
            self.ctx.selection.select_node(n);
        }
        self.palette.show(&ectx,&mut self.ctx,&self.reg,&self.router);
        self.router.pump(&mut self.ctx);
        self.ctx.normalize_editor_selection();
        self.palette.receive_requests(&mut self.ctx,&ectx);
        // Engine jobs report into the console; notice engine edits every few seconds.
        if self.ctx.poll_build() {
            ectx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if self.ctx.poll_packages() {
            ectx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        if self.ctx.poll_engine_job() {
            ectx.request_repaint_after(std::time::Duration::from_millis(100));
        } else if self.screenshot.is_none() && self.engine_checked.elapsed() > std::time::Duration::from_secs(3) {
            self.engine_checked = std::time::Instant::now();
            self.ctx.refresh_engine();
            ectx.request_repaint_after(std::time::Duration::from_secs(3));
        }
        self.workbench.handle_requests(&mut self.ctx, &self.reg);
        // Open/close requests are resolved at the end of the frame. A
        // newly admitted scene session queues OpenPanel; do not interpret
        // that pending open as a user closure before it has been handled.
        if !self.workbench.is_open("scene-3d")&&let Some(id)=self.ctx.scene3d.as_ref().map(|s|s.session){
            self.ctx.scene3d.as_mut().unwrap().restart=None;
            let _=self.stop_managed_game(id);
        }else if !self.workbench.panel_focused("scene-3d")&&self.ctx.scene3d.as_ref().is_some_and(|s|s.preview.is_some_and(|p|p.stage==crate::application::scene3d_edit::PreviewStage::Draft)){
            crate::application::scene3d_edit::cancel(&mut self.ctx);
        }

        // Apply live preferences on the next egui pass, including resets.
        ectx.set_zoom_factor(self.ctx.profile.ui_zoom_factor());
        // Save the layout once a drag or resize has finished.
        if self.workbench.dirty && self.screenshot.is_none() && !ectx.input(|i| i.pointer.any_down()) {
            self.workbench.dirty = false;
            let json = self.workbench.to_json();
            self.ctx.save_setting_value(crate::application::settings::SettingsScope::Layout, &json);
        }
    }
}

/// First run: build a small starter scene from the node templates and save it.
fn seed_sample_scene(ctx: &mut EditorContext) {
    use crate::application::commands::{NodeField, SetNodeField, SetProperty};
    use crate::domain::{Color, Value, Vec2, Vec3};
    ctx.new_scene();
    ctx.scene.name = "main".into();
    let set_prop = |ctx: &mut EditorContext, node, comp: &str, prop: &str, v: Value| {
        if let Some(cid) = ctx.scene.node(node).and_then(|n| n.component(comp)).map(|c| c.id) {
            ctx.execute(Box::new(SetProperty::new(node, cid, prop, v)));
        }
    };
    let canvas = ctx.create_from_template("canvas", Some(ctx.scene.root));
    if let Some(bg) = ctx.create_from_template("sprite-splash", canvas) {
        ctx.execute(Box::new(SetNodeField::new(bg, NodeField::Name("Background".into()))));
        set_prop(ctx, bg, "cc.UITransform", "contentSize", Value::Vec2(Vec2::new(1280.0, 720.0)));
        set_prop(ctx, bg, "cc.Sprite", "color", Value::Color(Color::rgba(38, 70, 110, 255)));
    }
    if let Some(title) = ctx.create_from_template("label", canvas) {
        ctx.execute(Box::new(SetNodeField::new(title, NodeField::Name("Title".into()))));
        ctx.execute(Box::new(SetNodeField::new(title, NodeField::Position(Vec3::new(0.0, 180.0, 0.0)))));
        set_prop(ctx, title, "cc.UITransform", "contentSize", Value::Vec2(Vec2::new(600.0, 80.0)));
        set_prop(ctx, title, "cc.Label", "string", Value::String("My Game".into()));
        set_prop(ctx, title, "cc.Label", "fontSize", Value::Float(64.0));
    }
    if let Some(b) = ctx.create_from_template("button", canvas) {
        ctx.execute(Box::new(SetNodeField::new(b, NodeField::Name("PlayButton".into()))));
        ctx.execute(Box::new(SetNodeField::new(b, NodeField::Position(Vec3::new(0.0, -40.0, 0.0)))));
        set_prop(ctx, b, "cc.UITransform", "contentSize", Value::Vec2(Vec2::new(220.0, 64.0)));
        set_prop(ctx, b, "cc.Sprite", "color", Value::Color(Color::rgba(90, 200, 160, 255)));
        if let Some(lbl) = ctx.scene.node(b).and_then(|n| n.children.first().copied()) {
            set_prop(ctx, lbl, "cc.Label", "string", Value::String("PLAY".into()));
            set_prop(ctx, lbl, "cc.Label", "fontSize", Value::Float(28.0));
            set_prop(ctx, lbl, "cc.UITransform", "contentSize", Value::Vec2(Vec2::new(220.0, 64.0)));
        }
    }
    if let Some(g) = ctx.create_from_template("graphics", canvas) {
        ctx.execute(Box::new(SetNodeField::new(g, NodeField::Name("Sun".into()))));
        ctx.execute(Box::new(SetNodeField::new(g, NodeField::Position(Vec3::new(470.0, 230.0, 0.0)))));
        set_prop(ctx, g, "cc.Graphics", "shape", Value::Enum(1));
        set_prop(ctx, g, "cc.Graphics", "fillColor", Value::Color(Color::rgba(255, 200, 80, 255)));
    }
    if ctx.templates.get("enemy").is_some()
        && let Some(e) = ctx.create_from_template("enemy", canvas)
    {
        ctx.execute(Box::new(SetNodeField::new(e, NodeField::Position(Vec3::new(-380.0, -200.0, 0.0)))));
    }
    ctx.selection.clear();
    ctx.history.clear();
    ctx.save_scene_as("db://assets/scenes/main.scene");
}

/// `--update-ide-api`: write the project's IDE files (tsconfig, 'cc' / 'cc/env' declarations)
/// without opening a window, print what happened and return.
pub fn update_ide_api_headless() {
    let mut errors = Vec::new();
    let profile = loader::load_profile(&mut errors);
    let launch = LaunchOptions::from_args(&std::env::args().collect::<Vec<_>>()).unwrap_or_else(|error| {
        eprintln!("{error}");
        std::process::exit(2);
    });
    let paths = ProjectPaths { root: launch.project.clone().unwrap_or_else(loader::project_root) };
    let scenes = FsSceneRepository { paths: paths.clone() };
    let assets = FsAssetRepository { paths: paths.clone(), types: AssetTypeTable::default(), max_entries: 20_000 };
    let mut ctx = EditorContext::new(profile, Box::new(scenes), Box::new(assets));
    ctx.set_settings_store(Box::new(FsSettingsStore::new(paths.clone())));
    ctx.load_settings();
    launch.apply(&mut ctx);
    let editor_dir = loader::locate("extensions").and_then(|p| p.parent().map(|x| x.to_path_buf())).unwrap_or_else(|| paths.root.clone());
    ctx.set_engine_tools(Box::new(crate::infrastructure::engine::FsEngineTools { project: paths.clone(), editor_dir }));
    ctx.update_ide_api();
    println!("project: {}", paths.root.display());
    println!("engine: {:?} {:?} (API from built-in: {})", ctx.engine_info.kind, ctx.engine_info.path, ctx.engine_info.api_from_builtin);
    for e in ctx.console.entries() {
        println!("[{}] {}", e.level.as_str(), e.text);
    }
}

/// What the Dashboard passes when it opens a project: the project folder and its engine.
#[derive(Clone, Debug, Default)]
pub struct LaunchOptions {
    pub project: Option<PathBuf>,
    pub engine: Option<String>,
    pub initial_scene: Option<String>,
}

impl LaunchOptions {
    pub fn from_args(args: &[String]) -> Result<Self, String> {
        // The Dashboard -> editor contract lives in the shared crate.
        // --scene is Editor-local; do not change the shared launch contract.
        let a = cocos_shared::contract::EditorArgs::parse(args);
        let mut scene_flags = args.iter().enumerate().filter(|(_, arg)| arg.as_str() == "--scene");
        let initial_scene = if let Some((index, _)) = scene_flags.next() {
            if scene_flags.next().is_some() || args.iter().filter(|arg| arg.as_str() == "--project").count() != 1 || a.project.as_ref().is_none_or(|p| p.as_os_str().is_empty() || p.to_string_lossy().starts_with("--")) {
                return Err("--scene requires one explicit --project and one scene URL".into());
            }
            let url = args.get(index + 1).ok_or("--scene requires a db://assets/...scene URL")?;
            let relative = url.strip_prefix("db://assets/").ok_or("--scene requires a db://assets/...scene URL")?;
            if !relative.ends_with(".scene") || relative.split('/').any(|segment|
                segment.is_empty() || segment == "." || segment == ".." || segment.chars().any(|c| matches!(c, ':' | '\\' | '?' | '#' | '\0')))
            {
                return Err("--scene requires a canonical db://assets/...scene URL".into());
            }
            Some(url.clone())
        } else { None };
        Ok(Self { project: a.project, engine: a.engine.map(|e| e.display().to_string()), initial_scene })
    }

    /// The Dashboard decides the engine: it overrides the project's saved one.
    pub fn apply(&self, ctx: &mut EditorContext) {
        if let Some(e) = &self.engine {
            ctx.profile.project.engine_path = e.clone();
            ctx.refresh_engine();
        }
    }
}

/// Read-only packaged binary qualification: use the same app composition
/// and scene startup path, but never drive the screenshot or native viewport.
pub fn check_initial_scene(launch: LaunchOptions, select: Option<String>) -> Result<serde_json::Value, String> {
    let url = launch.initial_scene.clone().ok_or("--check-scene requires --scene")?;
    let project = launch.project.as_ref().ok_or("--check-scene requires --project")?;
    if !project.join("assets").is_dir() {
        return Err("--check-scene requires an existing project assets directory".into());
    }
    let app = EditorApp::new(&egui::Context::default(), Some(PathBuf::new()), select, None, launch);
    if app.ctx.scene_url.as_deref() != Some(url.as_str()) {
        return Err(format!("--check-scene: could not open {url}"));
    }
    let selected_node = app.ctx.selection.nodes().first().and_then(|id| app.ctx.scene.node(*id)).map(|n| n.name.as_str());
    Ok(serde_json::json!({
        "scene_url": url, "scene_name": app.ctx.scene.name, "node_count": app.ctx.scene.nodes().count(),
        "selected_node": selected_node, "dirty": app.ctx.history.is_dirty()
    }))
}

/// Shown when the editor is started directly: projects open from the Dashboard.
pub struct GateApp;

impl GateApp {
    /// The Dashboard program: beside the editor, or in a sibling checkout of its repository.
    pub fn dashboard_exe() -> PathBuf {
        use cocos_shared::contract::{DASHBOARD_PROGRAM, DASHBOARD_REPO, exe_name, locate_program};
        locate_program(DASHBOARD_PROGRAM, DASHBOARD_REPO).unwrap_or_else(|| PathBuf::from(exe_name(DASHBOARD_PROGRAM)))
    }
}

impl eframe::App for GateApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(18.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Open projects from the Dashboard").size(18.0).strong());
                ui.add_space(6.0);
                ui.label("The Dashboard lists your projects and the engine version each one uses, and starts the editor for you.");
                ui.add_space(14.0);
                let exe = Self::dashboard_exe();
                if ui.add_enabled(exe.is_file(), egui::Button::new(RichText::new("Open Dashboard").strong()).min_size(egui::vec2(160.0, 30.0))).clicked() {
                    match std::process::Command::new(&exe).spawn() {
                        Ok(_) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                        Err(e) => eprintln!("can't start the Dashboard: {e}"),
                    }
                }
                if !exe.is_file() {
                    ui.label(RichText::new(format!("Dashboard not found at {}", exe.display())).small().weak());
                }
                if ui.button("Close").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
        });
    }
}

#[cfg(test)]
mod physics_debugger_ui_tests {
    use super::*;
    use crate::presentation::physics_debug_session_owner::PANEL_ID;
    use egui::{Event, Id, PointerButton, Pos2, RawInput, Rect, vec2};
    use std::{fs, sync::atomic::{AtomicU64, Ordering}};

    static NEXT: AtomicU64 = AtomicU64::new(0);
    struct Root(PathBuf);
    impl Drop for Root {
        fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); }
    }

    fn frame(gui: &egui::Context, app: &mut EditorApp, events: Vec<Event>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1440., 900.))),
            events, focused: true, ..Default::default()
        };
        let mut output = gui.run_ui(input, |ui| app.draw(ui));
        output.textures_delta.clear();
    }

    fn click(gui: &egui::Context, app: &mut EditorApp, id: Id) {
        frame(gui, app, vec![]);
        frame(gui, app, vec![]);
        let rect = gui.data(|data| data.get_temp::<Rect>(id)).expect("Rendered menu control");
        let pos = rect.center();
        frame(gui, app, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(gui, app, vec![Event::PointerButton { pos, button: PointerButton::Primary,
                pressed, modifiers: Default::default() }]);
        }
        frame(gui, app, vec![]);
    }

    // Exercise real pointer input on the same toolbar controls, without
    // driving unrelated editor layout writes or hot reload in a test project.
    fn preview_control_output(gui: &egui::Context, app: &mut EditorApp, events: Vec<Event>) -> egui::FullOutput {
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 300.))),
            events, focused: true, ..Default::default() };
        gui.run_ui(input, |ui| {
            ui.horizontal(|ui| app.physics_preview_button(ui));
        })
    }

    fn preview_control_frame(gui: &egui::Context, app: &mut EditorApp, events: Vec<Event>) {
        let mut output = preview_control_output(gui, app, events);
        output.textures_delta.clear();
    }

    // Inspect real egui paint output, not the owner's label or an
    // injected test-only copy of it. Nested shapes are possible.
    fn preview_paints_label(gui: &egui::Context, app: &mut EditorApp, label: &str) -> bool {
        fn contains(shape: &egui::epaint::Shape, label: &str) -> bool {
            match shape {
                egui::epaint::Shape::Text(text) => text.galley.job.text == label,
                egui::epaint::Shape::Vec(shapes) => shapes.iter().any(|shape| contains(shape, label)),
                _ => false,
            }
        }
        let mut output = preview_control_output(gui, app, vec![]);
        let found = output.shapes.iter().any(|clipped| contains(&clipped.shape, label));
        output.textures_delta.clear();
        found
    }

    // Render the registered panel's actual settings widget with the owner
    // projection, without driving unrelated editor file/layout writes.
    fn settings_paint_labels(gui: &egui::Context, app: &EditorApp) -> Vec<String> {
        fn collect(shape: &egui::epaint::Shape, labels: &mut Vec<String>) {
            match shape {
                egui::epaint::Shape::Text(text) => labels.push(text.galley.job.text.clone()),
                egui::epaint::Shape::Vec(shapes) => {
                    for shape in shapes { collect(shape, labels); }
                }
                _ => {}
            }
        }
        let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 300.))),
            focused: true, ..Default::default() };
        let view = app.physics_debugger.borrow().settings_view(&app.ctx);
        let mut output = gui.run_ui(input, |ui| {
            crate::presentation::panels::physics_debugger::draw_preview_settings(ui, view.as_ref());
        });
        let mut labels = Vec::new();
        for clipped in &output.shapes { collect(&clipped.shape, &mut labels); }
        output.textures_delta.clear();
        labels
    }

    fn click_preview_control(gui: &egui::Context, app: &mut EditorApp, name: &str) {
        click_preview_widget(gui, app, "test-physics-preview", name);
    }

    fn click_preview_widget(gui: &egui::Context, app: &mut EditorApp, group: &str, name: &str) {
        preview_control_frame(gui, app, vec![]);
        preview_control_frame(gui, app, vec![]);
        let id = Id::unique((group, name));
        let pos = gui.data(|data| data.get_temp::<Rect>(id)).expect("Rendered preview control").center();
        preview_control_frame(gui, app, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            preview_control_frame(gui, app, vec![Event::PointerButton { pos, button: PointerButton::Primary,
                pressed, modifiers: Default::default() }]);
        }
        preview_control_frame(gui, app, vec![]);
    }

    #[test]
    fn preview_mode_pointer_is_opt_in_and_locked_through_stop() {
        use crate::infrastructure::{physics_debug_preview_build::TrustedAuthoredPreviewBuild,
            physics_debug_preview_launch::PreviewBrowserMode};
        use std::{thread, time::{Duration, Instant}};
        let root = Root(std::env::temp_dir().join(format!("cocos-preview-mode-{}-{}",
            std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))));
        fs::create_dir(&root.0).unwrap();
        fs::create_dir(root.0.join("assets")).unwrap();
        let gui = egui::Context::default();
        let mut app = EditorApp::new(&gui, Some(root.0.join("unused.png")), None, None,
            LaunchOptions { project: Some(root.0.clone()), engine: None, ..Default::default() });
        assert_eq!(app.physics_preview_mode, AuthoredPreviewMode::Finite);
        click_preview_control(&gui, &mut app, "Playback");
        click_preview_control(&gui, &mut app, "Continuous");
        click_preview_control(&gui, &mut app, "start");
        assert_eq!(app.physics_preview_mode, AuthoredPreviewMode::Finite);
        assert!(!app.ctx.physics_preview_reserved());
        app.screenshot = None;
        let path = root.0.canonicalize().unwrap();
        app.physics_preview_tools = Ok(TrustedAuthoredPreviewBuild::new(path.join("missing-node"),
            path.clone(), path.join("missing-browser"), PreviewBrowserMode::Headless).unwrap());
        click_preview_control(&gui, &mut app, "Continuous");
        assert_eq!(app.physics_preview_mode, AuthoredPreviewMode::Continuous);
        click_preview_control(&gui, &mut app, "Playback");
        assert_eq!(app.physics_preview_mode, AuthoredPreviewMode::Playback);
        assert!(!app.physics_debugger.borrow().busy());
        let worker = crate::infrastructure::physics_debug_worker::single_frame_browser_worker_fixture();
        assert!(app.attach_physics_debug_worker(worker).is_ok());
        click_preview_control(&gui, &mut app, "Finite");
        click_preview_control(&gui, &mut app, "Continuous");
        assert_eq!(app.physics_preview_mode, AuthoredPreviewMode::Playback);
        click_preview_control(&gui, &mut app, "stop");
        assert!(app.physics_debugger.borrow().stopping());
        assert!(app.ctx.physics_preview_reserved());
        assert!(preview_paints_label(&gui, &mut app, "Stopping physics…"));
        assert!(!preview_paints_label(&gui, &mut app, "Physics ended (cleanup unconfirmed)"));
        assert!(!preview_paints_label(&gui, &mut app, "Physics cleanup confirmed"));
        click_preview_control(&gui, &mut app, "Finite");
        assert_eq!(app.physics_preview_mode, AuthoredPreviewMode::Playback);
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.poll_physics_debug_session() {
            assert!(Instant::now() < deadline);
            thread::sleep(Duration::from_millis(5));
        }
        assert!(!app.ctx.physics_preview_reserved());
        assert!(preview_paints_label(&gui, &mut app, "Physics ended (cleanup unconfirmed)"));
        assert!(!preview_paints_label(&gui, &mut app, "Physics cleanup confirmed"));
        click_preview_control(&gui, &mut app, "Finite");
        assert_eq!(app.physics_preview_mode, AuthoredPreviewMode::Finite);
        assert!(!app.physics_debugger.borrow().busy());
    }

    #[test]
    fn routed_visual_preview_owns_detached_scene_and_layout_until_stop() {
        let root = Root(std::env::temp_dir().join(format!("cocos-visual-preview-{}-{}",
            std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))));
        fs::create_dir(&root.0).unwrap();
        fs::create_dir(root.0.join("assets")).unwrap();
        let gui = egui::Context::default();
        let mut app = EditorApp::new(&gui, Some(root.0.join("unused.png")), None, None,
            LaunchOptions { project: Some(root.0.clone()), engine: None, ..Default::default() });
        app.screenshot = None;
        app.ctx.scene.name = "Captured scene".into();
        app.ctx.profile.project.design_width = 640.;
        app.ctx.profile.project.design_height = 480.;
        app.ctx.profile.project.fit_width = true;
        app.ctx.profile.project.fit_height = false;
        let history = app.ctx.history.len();
        app.ctx.post("preview", serde_json::json!({"target":"editor"}));
        app.router.pump(&mut app.ctx);
        let generation = app.ctx.visual_preview().unwrap().generation();
        assert!(app.ctx.playing);
        app.ctx.scene.name = "Edited scene".into();
        app.ctx.profile.project.design_width = 1280.;
        app.ctx.profile.project.fit_width = false;
        app.ctx.profile.project.fit_height = true;
        let view = app.ctx.visual_preview().unwrap();
        assert_eq!(view.scene().name, "Captured scene");
        assert_eq!(view.design(), (640., 480.));
        assert_eq!(view.fit(), (true, false));
        app.ctx.post("stop-preview", serde_json::Value::Null);
        app.router.pump(&mut app.ctx);
        assert!(!app.ctx.playing && app.ctx.visual_preview().is_none());
        assert_eq!(app.ctx.scene.name, "Edited scene");
        assert_eq!(app.ctx.profile.project.design_width, 1280.);
        assert_eq!(app.ctx.history.len(), history);
        app.ctx.post("preview", serde_json::json!({"target":"editor"}));
        app.router.pump(&mut app.ctx);
        let next = app.ctx.visual_preview().unwrap();
        assert_ne!(next.generation(), generation);
        assert_eq!(next.scene().name, "Edited scene");
        assert_eq!(next.design(), (1280., 480.));
        assert_eq!(next.fit(), (false, true));
        app.ctx.post("preview", serde_json::json!({"target":"editor"}));
        app.router.pump(&mut app.ctx);
        assert!(!app.ctx.playing && app.ctx.visual_preview().is_none());
        assert_eq!(app.ctx.history.len(), history);
    }

    #[test]
    fn debug_reservation_blocks_routed_preview_and_build_until_worker_join() {
        use std::{thread, time::{Duration, Instant}};
        use crate::presentation::physics_debug_session_owner::PreviewStartError;
        let root = Root(std::env::temp_dir().join(format!("cocos-preview-admission-{}-{}",
            std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))));
        fs::create_dir(&root.0).unwrap();
        fs::create_dir(root.0.join("assets")).unwrap();
        let gui = egui::Context::default();
        let mut app = EditorApp::new(&gui, Some(root.0.join("unused.png")), None, None,
            LaunchOptions { project: Some(root.0.clone()), engine: None, ..Default::default() });
        // No UI draw with screenshot disabled: exercise the app admission
        // and real message router without writing IDE/layout files.
        app.screenshot = None;
        app.ctx.playing = true;
        assert_eq!(app.check_runtime_admission(), Err(PreviewStartError::PlayActive));
        app.ctx.playing = false;
        let worker = crate::infrastructure::physics_debug_worker::single_frame_browser_worker_fixture();
        assert!(app.attach_physics_debug_worker(worker).is_ok());
        assert!(app.ctx.physics_preview_reserved());
        assert_eq!(app.check_runtime_admission(), Err(PreviewStartError::Busy));
        assert_eq!(app.start_managed_game(|_, _| unreachable!()),
            Err(super::managed_game::GameStartError::Conflict(PreviewStartError::Busy)));
        let assert_blocked = |app: &mut EditorApp| {
            app.ctx.post("preview", serde_json::json!({"target":"editor"}));
            app.ctx.post("preview", serde_json::json!({"target":"browser"}));
            app.ctx.post("build", serde_json::Value::Null);
            app.router.pump(&mut app.ctx);
            assert!(!app.ctx.playing && !app.ctx.build_busy());
            assert!(app.ctx.visual_preview().is_none());
            let opts = app.ctx.build_options.clone();
            assert!(app.ctx.build(&opts).is_none());
            assert!(app.ctx.console.entries().iter().any(|entry| entry.text.contains("Stop the physics debug session")));
        };
        assert_blocked(&mut app);
        app.physics_debugger.borrow_mut().request_stop();
        assert!(app.ctx.physics_preview_reserved());
        assert_blocked(&mut app);
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.poll_physics_debug_session() {
            assert!(app.ctx.physics_preview_reserved() && Instant::now() < deadline);
            thread::sleep(Duration::from_millis(5));
        }
        assert!(!app.ctx.physics_preview_reserved());
        assert_eq!(app.check_runtime_admission(), Ok(()));
        app.ctx.post("preview", serde_json::json!({"target":"editor"}));
        app.router.pump(&mut app.ctx);
        assert!(app.ctx.playing);
        app.ctx.post("stop-preview", serde_json::Value::Null);
        app.router.pump(&mut app.ctx);
        assert!(!app.ctx.playing);
    }

    mod authored_fixture {
        use crate::domain::{Scene, Component, ComponentId, NodeId, Value, Vec2, Vec3};
        include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/physics/authored_scene.rs"));
    }

    #[test]
    #[ignore = "requires actual Engine authored stage, Node and Chromium"]
    fn actual_authored_preview_app_association_and_reservation() {
        qualify_authored_app(false, false, false);
    }

    #[test]
    #[ignore = "requires real Engine build tools, verified solver package, Node and Chromium"]
    fn actual_owned_authored_preview_build_and_association() {
        qualify_authored_app(true, false, false);
    }

    #[test]
    #[ignore = "requires real Engine continuous producer, verified solver, Node and Chromium"]
    fn actual_owned_continuous_physics_preview() {
        qualify_authored_app(true, true, false);
    }

    #[test]
    #[ignore = "requires owned Engine playback build, actual solver and Chromium"]
    fn actual_owned_playback_owner_association_and_controls() {
        qualify_authored_app(true, false, true);
    }

    fn qualify_authored_app(owned_build: bool, continuous: bool, playback: bool) {
        assert!(!playback || (owned_build && !continuous));
        use crate::application::{build::BuildSnapshot, runtime_scene_identity::SceneOverlayAccess};
        use crate::infrastructure::{physics_debug_preview_launch::{TrustedCompiledPreview, PreviewBrowserMode},
            physics_debug_worker::DebugWorkerStatus};
        use std::{thread, time::{Duration, Instant}};
        let path = |name: &str| {
            let path = PathBuf::from(std::env::var_os(name).expect("Missing authored preview prerequisite"));
            assert!(path.is_absolute());
            path
        };
        let root = Root(std::env::temp_dir().join(format!("cocos-authored-app-{}-{}",
            std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))));
        fs::create_dir(&root.0).unwrap();
        fs::create_dir(root.0.join("assets")).unwrap();
        let gui = egui::Context::default();
        let mut app = EditorApp::new(&gui, Some(root.0.join("unused.png")), None, None,
            LaunchOptions { project: Some(root.0.clone()), engine: None, ..Default::default() });
        // Don't drive screenshot/layout side effects in this owner test.
        app.screenshot = None;
        app.ctx.scene = authored_fixture::authored_scene().unwrap();
        app.ctx.scene_url = None;
        app.ctx.profile.project.name = "PhysicsPlayerExport".into();
        app.ctx.profile.project.design_width = 640.;
        app.ctx.profile.project.design_height = 480.;
        let snapshot = BuildSnapshot { audio_mixer:Default::default(), runtime_systems:Default::default(),
            project_name: app.ctx.profile.project.name.clone(), scene: app.ctx.scene.clone(),
            scene_url: None, design: (640., 480.),
            interfaces: Default::default(), implementations: Default::default(),
        };
        let history = app.ctx.history.len();
        let sentinel = root.0.join("build/web/previous-output.txt");
        if owned_build {
            use crate::infrastructure::physics_debug_preview_build::TrustedAuthoredPreviewBuild;
            let package = path("COCOS_BOX2D_WASM_PACKAGE");
            let digest = std::env::var("COCOS_BOX2D_WASM_MANIFEST_SHA256").expect("Missing trusted solver digest");
            let input_package = root.0.join("settings/physics-package");
            fs::create_dir_all(&input_package).unwrap();
            for entry in fs::read_dir(package).unwrap() {
                let entry = entry.unwrap();
                assert!(entry.file_type().unwrap().is_file());
                fs::copy(entry.path(), input_package.join(entry.file_name())).unwrap();
            }
            fs::write(root.0.join("settings/physics-web.json"), serde_json::to_vec_pretty(&serde_json::json!({
                "expectedManifestSha256": digest, "capacity": 48, "solverSubsteps": 4, "timeoutMs": 30000,
                "collisionMatrix":{"0":1,"1":-2147483648i64,"2":0,"31":2}
            })).unwrap()).unwrap();
            fs::create_dir_all(sentinel.parent().unwrap()).unwrap();
            fs::write(&sentinel, b"previous published output").unwrap();
            let request = TrustedAuthoredPreviewBuild::new(path("COCOS_PHYSICS_DEBUG_NODE"),
                path("COCOS_PHYSICS_DEBUG_ENGINE_ROOT"), path("COCOS_TEST_CHROME"),
                PreviewBrowserMode::Headless).unwrap();
            let request = if std::env::var("COCOS_CHROMIUM_NO_SANDBOX").as_deref() == Ok("1") {
                request.with_ci_no_sandbox()
            } else { request };
            // Exercise the same trusted configuration and snapshot capture
            // as the toolbar, without relying on process-global test env.
            app.physics_preview_tools = Ok(request);
            if playback || continuous {
                assert_eq!(app.physics_preview_mode, AuthoredPreviewMode::Finite);
                let (label, mode) = if playback { ("Playback", AuthoredPreviewMode::Playback) }
                    else { ("Continuous", AuthoredPreviewMode::Continuous) };
                click_preview_control(&gui, &mut app, label);
                assert_eq!(app.physics_preview_mode, mode);
                assert!(!app.ctx.physics_preview_reserved());
                click_preview_control(&gui, &mut app, "start");
                app.router.pump(&mut app.ctx);
                app.workbench.handle_requests(&mut app.ctx, &app.reg);
                assert!(app.workbench.is_open(PANEL_ID));
            } else {
                app.start_configured_physics_preview().unwrap();
            }
        } else {
            let request = TrustedCompiledPreview::new(path("COCOS_PHYSICS_DEBUG_NODE"),
                path("COCOS_PHYSICS_DEBUG_ENGINE_ROOT"), path("COCOS_TEST_CHROME"),
                path("COCOS_AUTHORED_DEBUG_PREVIEW"), PreviewBrowserMode::Headless).unwrap();
            let request = if std::env::var("COCOS_CHROMIUM_NO_SANDBOX").as_deref() == Ok("1") {
                request.with_ci_no_sandbox()
            } else { request };
            app.start_trusted_authored_physics_preview(request, snapshot).unwrap();
        }
        assert!(app.ctx.physics_preview_reserved());
        assert_eq!(app.physics_debugger.borrow().scene_access(&app.ctx), SceneOverlayAccess::AwaitingAuthoredFrame);
        assert!(app.physics_debugger.borrow().settings_view(&app.ctx).is_none());
        use crate::application::physics_debug_playback::PlaybackCommand;
        use crate::infrastructure::physics_debug_worker::PlaybackRequestError;
        assert_eq!(app.physics_debugger.borrow().playback_requested(), playback);
        assert!(app.physics_debugger.borrow().playback_view(&app.ctx).is_none());
        assert_eq!(app.physics_debugger.borrow().request_playback(&app.ctx, PlaybackCommand::Pause),
            Err(PlaybackRequestError::Unavailable));
        if playback {
            click_preview_control(&gui, &mut app, "Finite");
            assert_eq!(app.physics_preview_mode, AuthoredPreviewMode::Playback);
            // Do not poll the owner: no connected projection may yet
            // authorize controls, even if startup happened very quickly.
            click_preview_widget(&gui, &mut app, "test-playback-control", "Pause");
            assert!(app.physics_debugger.borrow().playback_view(&app.ctx).is_none());
        }
        // The owned stage compiles Engine with its own 300s deadline.
        let deadline = Instant::now() + Duration::from_secs(if owned_build { 330 } else { 15 });
        loop {
            assert!(app.ctx.physics_preview_reserved());
            assert!(app.poll_physics_debug_session(), "Authored worker finished before geometry");
            {
                let session = app.physics_debugger.borrow();
                assert!(!session.model().status().is_some_and(DebugWorkerStatus::terminal),
                    "Authored launch failed: {:?}", session.model().status());
                if session.model().visible_count() > 0 {
                    assert_eq!(session.scene_access(&app.ctx), SceneOverlayAccess::MatchingSnapshot);
                    break;
                }
            }
            assert!(Instant::now() < deadline, "Authored geometry deadline");
            thread::sleep(Duration::from_millis(5));
        }
        if continuous {
            // The finite producer ends at sequence 3. Require actual later
            // nonempty geometry, monotonic sequences and motion across samples.
            use crate::application::physics_debug_session::DebugLineRole;
            let deadline = Instant::now() + Duration::from_secs(10);
            let mut last_sequence = 0;
            let mut initial_x: Option<f64> = None;
            let mut moved = false;
            loop {
                assert!(app.poll_physics_debug_session(), "Continuous worker ended");
                assert!(app.ctx.physics_preview_reserved());
                {
                    let session = app.physics_debugger.borrow();
                    let model = session.model();
                    assert!(!model.status().is_some_and(DebugWorkerStatus::terminal), "{:?}", model.status());
                    if let Some(sequence) = model.sequence() {
                        assert!(sequence >= last_sequence);
                        assert_eq!(session.scene_access(&app.ctx), SceneOverlayAccess::MatchingSnapshot);
                        assert!(model.visible_count() > 0);
                        let origin = model.visible_lines().find(|line| line.role == DebugLineRole::DynamicOrigin)
                            .expect("Continuous dynamic body origin");
                        let x = (origin.from.x + origin.to.x) / 2.;
                        assert!(x.is_finite());
                        let first = *initial_x.get_or_insert(x);
                        moved |= (x - first).abs() > 1e-5;
                        last_sequence = sequence;
                        if sequence >= 8 && moved { break; }
                    }
                }
                assert!(Instant::now() < deadline, "Continuous frame/motion deadline");
                thread::sleep(Duration::from_millis(5));
            }
        }
        if playback {
            qualify_owner_playback(&gui, &mut app);
            // The live owner view is independently checked against the
            // authored fixture, not inferred from the selected toolbar mode.
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                assert!(app.poll_physics_debug_session());
                if let Some(view) = app.physics_debugger.borrow().settings_view(&app.ctx) {
                    assert_eq!(view.mode_label(), "Playback");
                    assert_eq!(view.backend(), Some(crate::domain::physics::BOX2D_WEB.id));
                    assert_eq!(view.solver_setting("capacity"), Some(48));
                    assert_eq!(view.solver_setting("solverSubsteps"), Some(4));
                    assert_eq!(view.solver_setting("timeoutMs"), Some(30000));
                    assert!(view.collision_matrix().is_some());
                    assert_eq!(view.proof().solver_manifest_sha256(), std::env::var("COCOS_BOX2D_WASM_MANIFEST_SHA256").unwrap());
                }
                let labels = settings_paint_labels(&gui, &app);
                if labels.iter().any(|label| label == "Verified staged physics settings") {
                    assert!(labels.iter().any(|label| label == "Body capacity: 48"));
                    assert!(labels.iter().any(|label| label == "Solver substeps: 4"));
                    break;
                }
                assert!(Instant::now() < deadline, "Settings provenance paint deadline");
                thread::sleep(Duration::from_millis(5));
            }
            qualify_owner_settings_drift(&gui, &mut app, &root.0);
        } else {
            assert!(app.physics_debugger.borrow().playback_view(&app.ctx).is_none());
            assert_eq!(app.physics_debugger.borrow().request_playback(&app.ctx, PlaybackCommand::Pause),
                Err(PlaybackRequestError::Unavailable));
        }
        // Compare against the same currently observed frame before the next poll.
        let original_name = app.ctx.scene.name.clone();
        app.ctx.scene.name.push_str(" changed");
        assert_eq!(app.physics_debugger.borrow().scene_access(&app.ctx), SceneOverlayAccess::SceneChanged);
        assert!(app.physics_debugger.borrow().settings_view(&app.ctx).is_none());
        assert!(app.physics_debugger.borrow().model().visible_count() > 0);
        app.ctx.scene.name = original_name;
        assert_eq!(app.physics_debugger.borrow().scene_access(&app.ctx), SceneOverlayAccess::MatchingSnapshot);
        if continuous || playback {
            click_preview_control(&gui, &mut app, "Finite");
            assert_eq!(app.physics_preview_mode, if playback { AuthoredPreviewMode::Playback } else { AuthoredPreviewMode::Continuous });
            click_preview_control(&gui, &mut app, "stop");
        } else {
            app.physics_debugger.borrow_mut().request_stop();
        }
        assert_eq!(app.physics_debugger.borrow().scene_access(&app.ctx), SceneOverlayAccess::Inactive);
        assert_eq!(app.physics_debugger.borrow().model().visible_count(), 0);
        assert!(app.physics_debugger.borrow().settings_view(&app.ctx).is_none());
        if playback {
            let labels = settings_paint_labels(&gui, &app);
            assert!(labels.iter().any(|label| label == "Verified staged physics settings unavailable"));
            assert!(!labels.iter().any(|label| label == "Body capacity: 48"));
        }
        assert!(app.physics_debugger.borrow().playback_view(&app.ctx).is_none());
        assert_eq!(app.physics_debugger.borrow().request_playback(&app.ctx, PlaybackCommand::Pause),
            Err(PlaybackRequestError::Unavailable));
        assert!(app.ctx.physics_preview_reserved());
        assert_eq!(app.physics_debugger.borrow().shutdown_outcome(), None);
        assert_eq!(app.physics_debugger.borrow().shutdown_label(), None);
        if playback {
            assert!(preview_paints_label(&gui, &mut app, "Stopping physics…"));
            assert!(!preview_paints_label(&gui, &mut app, "Physics cleanup confirmed"));
            click_preview_widget(&gui, &mut app, "test-playback-control", "Pause");
            click_preview_control(&gui, &mut app, "Finite");
            assert_eq!(app.physics_preview_mode, AuthoredPreviewMode::Playback);
        }
        let deadline = Instant::now() + Duration::from_secs(8);
        while app.poll_physics_debug_session() {
            assert!(app.ctx.physics_preview_reserved() && Instant::now() < deadline);
            assert_eq!(app.physics_debugger.borrow().scene_access(&app.ctx), SceneOverlayAccess::Inactive);
            assert_eq!(app.physics_debugger.borrow().model().visible_count(), 0);
            assert_eq!(app.physics_debugger.borrow().shutdown_outcome(), None);
            assert_eq!(app.physics_debugger.borrow().shutdown_label(), None);
            thread::sleep(Duration::from_millis(5));
        }
        assert!(!app.ctx.physics_preview_reserved());
        assert_eq!(app.physics_debugger.borrow().model().status(), Some(&DebugWorkerStatus::Stopped));
        assert!(app.physics_debugger.borrow().settings_view(&app.ctx).is_none());
        assert_eq!(app.ctx.history.len(), history);
        assert!(!app.physics_debugger.borrow().playback_requested());
        assert!(app.physics_debugger.borrow().playback_view(&app.ctx).is_none());
        if playback {
            use crate::infrastructure::physics_debug_worker::BrowserDebugShutdownOutcome;
            assert_eq!(app.physics_debugger.borrow().shutdown_outcome(),
                Some(BrowserDebugShutdownOutcome::CooperativeConfirmed));
            assert_eq!(app.physics_debugger.borrow().shutdown_label(), Some("Physics cleanup confirmed"));
            assert!(preview_paints_label(&gui, &mut app, "Physics cleanup confirmed"));
            assert!(!preview_paints_label(&gui, &mut app, "Stopping physics…"));
            assert!(!preview_paints_label(&gui, &mut app, "Physics stopped (immediate)"));
            click_preview_control(&gui, &mut app, "Finite");
            assert_eq!(app.physics_preview_mode, AuthoredPreviewMode::Finite);
            assert!(!app.ctx.physics_preview_reserved());
            assert_eq!(app.physics_debugger.borrow().shutdown_label(), Some("Physics cleanup confirmed"));
            assert!(preview_paints_label(&gui, &mut app, "Physics cleanup confirmed"));
        }
        if owned_build {
            assert_eq!(fs::read(&sentinel).unwrap(), b"previous published output");
            assert_eq!(fs::read_dir(sentinel.parent().unwrap()).unwrap().count(), 1);
        }
    }

    // Exercise real project config changes while the same owned runtime is
    // alive. Inspect the actual inspector widget, not a fabricated view.
    fn qualify_owner_settings_drift(gui: &egui::Context, app: &mut EditorApp, root: &std::path::Path) {
        use crate::infrastructure::physics_debug_worker::{DebugWorkerStatus, SettingsDrift};
        use std::{thread, time::{Duration, Instant}};
        const MATCHED: &str = "Project config matched at last check";
        const CHANGED: &str = "Project config changed; restart Preview to apply";
        const UNAVAILABLE: &str = "Current project config comparison unavailable";
        fn wait_for_paint(gui: &egui::Context, app: &mut EditorApp, drift: SettingsDrift, expected: &str) {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                assert!(app.poll_physics_debug_session());
                assert!(app.ctx.physics_preview_reserved());
                let observed = {
                    let owner = app.physics_debugger.borrow();
                    assert!(!owner.model().status().is_some_and(DebugWorkerStatus::terminal));
                    owner.settings_view(&app.ctx).and_then(|view| view.drift())
                };
                let labels = settings_paint_labels(gui, app);
                if observed == Some(drift) && labels.iter().any(|label| label == expected) {
                    assert!(labels.iter().any(|label| label == "Verified staged physics settings"));
                    assert!(labels.iter().any(|label| label == "Body capacity: 48"));
                    assert!(!labels.iter().any(|label| label == "Body capacity: 32"));
                    for other in [MATCHED, CHANGED, UNAVAILABLE] {
                        if other != expected { assert!(!labels.iter().any(|label| label == other)); }
                    }
                    break;
                }
                assert!(Instant::now() < deadline, "Settings drift paint deadline: {drift:?}");
                thread::sleep(Duration::from_millis(5));
            }
        }
        let path = root.join("settings/physics-web.json");
        let original = fs::read(&path).unwrap();
        wait_for_paint(gui, app, SettingsDrift::Matching, MATCHED);
        let mut changed: serde_json::Value = serde_json::from_slice(&original).unwrap();
        changed["capacity"] = serde_json::json!(32);
        fs::write(&path, serde_json::to_vec(&changed).unwrap()).unwrap();
        wait_for_paint(gui, app, SettingsDrift::Changed, CHANGED);
        fs::write(&path, b"invalid JSON").unwrap();
        wait_for_paint(gui, app, SettingsDrift::Unavailable, UNAVAILABLE);
        fs::write(&path, &original).unwrap();
        wait_for_paint(gui, app, SettingsDrift::Matching, MATCHED);
        assert_eq!(fs::read(&path).unwrap(), original);
    }

    // Exercise the actual toolbar through egui pointer events; owner API
    // rejection is also tested directly at scene identity boundaries.
    // The worker-level gate independently proves geometry/step semantics.
    fn qualify_owner_playback(gui: &egui::Context, app: &mut EditorApp) {
        use crate::application::physics_debug_playback::{PlaybackCommand, PlaybackSnapshot, PlaybackState};
        use crate::infrastructure::physics_debug_worker::{DebugWorkerStatus, PlaybackRequestError};
        use std::{thread, time::{Duration, Instant}};
        let deadline = Instant::now() + Duration::from_secs(10);
        fn wait_view(app: &mut EditorApp, deadline: Instant, sequence: u32, state: PlaybackState) -> PlaybackSnapshot {
            loop {
                assert!(Instant::now() < deadline, "Owner playback ACK {sequence} deadline");
                assert!(app.poll_physics_debug_session());
                assert!(app.ctx.physics_preview_reserved());
                {
                    let owner = app.physics_debugger.borrow();
                    assert!(!owner.model().status().is_some_and(DebugWorkerStatus::terminal));
                    if let Some(view) = owner.playback_view(&app.ctx) {
                        assert!(view.confirmed.acknowledged_sequence <= sequence);
                        if view.confirmed.acknowledged_sequence == sequence && view.pending.is_none() {
                            assert_eq!(view.confirmed.state, state);
                            return view.confirmed;
                        }
                    }
                }
                thread::sleep(Duration::from_millis(5));
            }
        }
        // One click per accepted transition. No retry of a click or
        // inference of success from pointer input; require the real ACK.
        fn click_command(gui: &egui::Context, app: &mut EditorApp, label: &str) {
            click_preview_widget(gui, app, "test-playback-control", label);
        }
        assert_eq!(wait_view(app, deadline, 0, PlaybackState::Running).completed_steps, 0);
        // Scene identity is rechecked on each request, not only on launch.
        let name = app.ctx.scene.name.clone();
        app.ctx.scene.name.push_str(" changed");
        assert!(app.physics_debugger.borrow().playback_view(&app.ctx).is_none());
        assert_eq!(app.physics_debugger.borrow().request_playback(&app.ctx, PlaybackCommand::Pause),
            Err(PlaybackRequestError::Unavailable));
        click_command(gui, app, "Pause");
        app.ctx.scene.name = name;
        wait_view(app, deadline, 0, PlaybackState::Running);
        click_command(gui, app, "Pause");
        let pause = wait_view(app, deadline, 1, PlaybackState::Paused);
        // Alter design identity too. A stale rendered control must not
        // enqueue a Step against a different authored snapshot.
        let width = app.ctx.profile.project.design_width;
        app.ctx.profile.project.design_width = width + 1.;
        assert!(app.physics_debugger.borrow().playback_view(&app.ctx).is_none());
        assert_eq!(app.physics_debugger.borrow().request_playback(&app.ctx, PlaybackCommand::Step),
            Err(PlaybackRequestError::Unavailable));
        click_command(gui, app, "Step");
        app.ctx.profile.project.design_width = width;
        wait_view(app, deadline, 1, PlaybackState::Paused);
        click_command(gui, app, "Step");
        let step = wait_view(app, deadline, 2, PlaybackState::Paused);
        assert_eq!(step.completed_steps, pause.completed_steps + 1);
        click_command(gui, app, "Resume");
        let resume = wait_view(app, deadline, 3, PlaybackState::Running);
        assert_eq!(resume.completed_steps, step.completed_steps);
    }

    #[test]
    fn configured_physics_preview_is_opt_in_and_rejects_active_play() {
        use crate::infrastructure::{physics_debug_preview_build::TrustedAuthoredPreviewBuild,
            physics_debug_preview_launch::PreviewBrowserMode};
        let root = Root(std::env::temp_dir().join(format!("cocos-physics-configured-{}-{}",
            std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))));
        fs::create_dir(&root.0).unwrap();
        fs::create_dir(root.0.join("assets")).unwrap();
        let gui = egui::Context::default();
        let mut app = EditorApp::new(&gui, Some(root.0.join("unused.png")), None, None,
            LaunchOptions { project: Some(root.0.clone()), engine: None, ..Default::default() });
        assert!(app.start_configured_physics_preview().is_err());
        app.screenshot = None;
        assert!(app.start_configured_physics_preview().is_err());
        let path = root.0.canonicalize().unwrap();
        app.physics_preview_tools = Ok(TrustedAuthoredPreviewBuild::new(path.join("missing-node"),
            path.clone(), path.join("missing-chromium"), PreviewBrowserMode::Headless).unwrap());
        app.ctx.playing = true;
        assert!(app.start_configured_physics_preview().unwrap_err().contains("PlayActive"));
        assert!(!app.ctx.physics_preview_reserved());
        app.ctx.playing = false;
        assert!(app.configured_physics_preview_admission().is_ok());
        assert!(!app.physics_debugger.borrow().busy());
    }

    #[test]
    fn actual_window_menu_opens_debugger_and_message_close_reopen_preserves_idle_owner() {
        let root = Root(std::env::temp_dir().join(format!("cocos-debugger-ui-{}-{}",
            std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))));
        fs::create_dir(&root.0).unwrap();
        fs::create_dir(root.0.join("assets")).unwrap();
        let gui = egui::Context::default();
        // Existing screenshot test mode suppresses IDE writes/layout saves.
        // No actual screenshot is requested within this short test.
        let mut app = EditorApp::new(&gui, Some(root.0.join("unused.png")), None, None,
            LaunchOptions { project: Some(root.0.clone()), engine: None, ..Default::default() });
        frame(&gui, &mut app, vec![]);
        assert!(!app.workbench.is_open(PANEL_ID));
        assert!(app.reg.panel(PANEL_ID).is_some());
        let before = app.ctx.history.len();
        click(&gui, &mut app, Id::unique(("test-menu-top", "Window")));
        click(&gui, &mut app, Id::unique(("test-menu-item", "Window", "Physics Debugger")));
        assert!(app.workbench.is_open(PANEL_ID));
        assert!(!app.workbench.layout.contains_panel(PANEL_ID), "Initially floating");
        assert!(!app.physics_debugger.borrow().busy());
        // Reopen via the actual registered message (not a direct handler).
        app.ctx.post("open-panel", serde_json::json!({"panel": PANEL_ID}));
        frame(&gui, &mut app, vec![]);
        assert!(app.workbench.is_open(PANEL_ID));
        assert!(!app.workbench.layout.contains_panel(PANEL_ID), "No duplicate docked panel");
        app.ctx.post("close-panel", serde_json::json!({"panel": PANEL_ID}));
        frame(&gui, &mut app, vec![]);
        assert!(!app.workbench.is_open(PANEL_ID));
        app.ctx.post("open-panel", serde_json::json!({"panel": PANEL_ID}));
        frame(&gui, &mut app, vec![]);
        assert!(app.workbench.is_open(PANEL_ID));
        assert!(!app.physics_debugger.borrow().busy());
        let path = root.0.canonicalize().unwrap();
        let request = crate::infrastructure::physics_debug_preview_launch::TrustedCompiledPreview::new(
            path.clone(), path.clone(), path.clone(), path,
            crate::infrastructure::physics_debug_preview_launch::PreviewBrowserMode::Headless).unwrap();
        assert_eq!(app.start_trusted_physics_preview(request), Err(crate::presentation::physics_debug_session_owner::PreviewStartError::Screenshot));
        assert!(!app.physics_debugger.borrow().busy());
        assert_eq!(app.ctx.history.len(), before);
    }
}

#[cfg(test)]
mod startup_scene_tests {
    use super::*;
    use std::{fs, sync::atomic::{AtomicU64, Ordering}};
    const MAIN: &str = "db://assets/scenes/aaa.scene";
    const TARGET: &str = "db://assets/scenes/runtime-shared-mesh.scene";
    static NEXT: AtomicU64 = AtomicU64::new(0);
    struct Project(PathBuf);
    impl Project {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("cocos-startup-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            fs::create_dir(&root).unwrap();
            fs::create_dir_all(root.join("assets/scenes")).unwrap();
            fs::write(root.join("assets/scenes/aaa.scene"), serde_json::to_vec(&crate::domain::Scene::new("Other")).unwrap()).unwrap();
            fs::write(root.join("assets/scenes/runtime-shared-mesh.scene"), include_bytes!("../../sample-project/assets/scenes/runtime-shared-mesh.scene")).unwrap();
            Self(root)
        }
        fn args(&self, scene: &str) -> Vec<String> {
            vec!["editor".into(), "--project".into(), self.0.display().to_string(), "--scene".into(), scene.into()]
        }
    }
    impl Drop for Project { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

    #[test]
    fn gd11_ui_authoring_registered_and_idle_draw_preserves_scene(){
        let p=Project::new();let gui=egui::Context::default();let mut app=EditorApp::new(&gui,Some(p.0.join("unused.png")),None,None,LaunchOptions{project:Some(p.0.clone()),..Default::default()});
        assert!(app.reg.panel("ui-authoring").is_some());assert!(app.reg.panel("script-editor").is_none());
        let original=app.ctx.scene.clone();app.ctx.post("open-panel",serde_json::json!({"panel":"ui-authoring"}));app.router.pump(&mut app.ctx);
        for _ in 0..3 {let mut out=gui.run_ui(egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1440.,900.))),focused:true,..Default::default()},|ui|app.draw(ui));out.textures_delta.clear();}
        assert!(app.workbench.is_open("ui-authoring"));assert_eq!(app.ctx.scene,original);
    }

    #[test]
    fn gd10_animation_panel_replaces_integrated_script_workspace(){
        let p=Project::new();let gui=egui::Context::default();let mut app=EditorApp::new(&gui,Some(p.0.join("unused.png")),None,None,LaunchOptions{project:Some(p.0.clone()),..Default::default()});
        assert!(app.reg.panel("script-editor").is_none());assert!(app.reg.panel("animation").is_some());
        let original=app.ctx.scene.clone();app.ctx.post("open-panel",serde_json::json!({"panel":"animation"}));app.router.pump(&mut app.ctx);
        for _ in 0..3 {let mut out=gui.run_ui(egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1440.,900.))),focused:true,..Default::default()},|ui|app.draw(ui));out.textures_delta.clear();}
        assert!(app.workbench.is_open("animation"));assert_eq!(app.ctx.scene,original);
    }

    #[test]
    fn startup_scene_arguments_reject_ambiguous_or_noncanonical_urls() {
        let p = Project::new();
        assert_eq!(LaunchOptions::from_args(&p.args(TARGET)).unwrap().initial_scene.as_deref(), Some(TARGET));
        for url in ["", "--select", "assets/main.scene", "db://assets/../main.scene", "db://assets//main.scene", "db://assets/./main.scene", "db://assets/a\\main.scene", "db://assets/main.png", "db://assets/main.scene?x"] {
            assert!(LaunchOptions::from_args(&p.args(url)).is_err(), "{url}");
        }
        let mut args = p.args(TARGET);
        args.extend(["--scene".into(), MAIN.into()]);
        assert!(LaunchOptions::from_args(&args).is_err());
        let mut args = p.args(TARGET);
        args.extend(["--project".into(), p.0.display().to_string()]);
        assert!(LaunchOptions::from_args(&args).is_err());
        let mut args = p.args(TARGET);
        args.pop();
        assert!(LaunchOptions::from_args(&args).is_err());
        assert!(LaunchOptions::from_args(&["editor".into(), "--scene".into(), TARGET.into()]).is_err());
        assert!(LaunchOptions::from_args(&["editor".into()]).unwrap().initial_scene.is_none());
    }

    #[test]
    fn startup_scene_opens_exact_asset_before_selection_and_does_not_write() {
        let p = Project::new();
        let path = p.0.join("assets/scenes/runtime-shared-mesh.scene");
        let before = fs::read(&path).unwrap();
        let first = EditorApp::new(&egui::Context::default(), Some(p.0.join("unused.png")), None, None,
            LaunchOptions { project: Some(p.0.clone()), ..Default::default() });
        assert_eq!(first.ctx.scene_url.as_deref(), Some(MAIN));
        let launch = LaunchOptions::from_args(&p.args(TARGET)).unwrap();
        let result = check_initial_scene(launch, Some("Left".into())).unwrap();
        assert_eq!(result["scene_url"], TARGET);
        assert_eq!(result["scene_name"], "Shared Crystals");
        assert_eq!(result["node_count"], 5);
        assert_eq!(result["selected_node"], "Left");
        assert_eq!(result["dirty"], false);
        assert_eq!(fs::read(path).unwrap(), before);
        assert!(!p.0.join("settings").exists());
        assert!(!p.0.join("tsconfig.json").exists());
    }

    #[test]
    fn startup_scene_missing_or_corrupt_never_opens_another_scene() {
        let p = Project::new();
        for url in ["db://assets/scenes/missing.scene", TARGET] {
            if url == TARGET { fs::write(p.0.join("assets/scenes/runtime-shared-mesh.scene"), b"invalid").unwrap(); }
            let launch = LaunchOptions::from_args(&p.args(url)).unwrap();
            let app = EditorApp::new(&egui::Context::default(), Some(p.0.join("unused.png")), None, None, launch.clone());
            assert!(app.ctx.scene_url.is_none());
            assert!(check_initial_scene(launch, None).is_err());
        }
        assert!(p.0.join("assets/scenes/aaa.scene").exists());
        assert!(!p.0.join("settings").exists());
    }
}

#[cfg(test)]
mod palette_ui_tests {
    use super::*;
    use crate::{application::{Selection,commands::{SetNodeField,NodeField}},domain::NodeId,
        infrastructure::layout_save_fixture::{LayoutSaveFixture,SCENE_URL}};
    use egui::{Event,Key,Modifiers,RawInput};

    fn frame(gui:&egui::Context,app:&mut EditorApp,events:Vec<Event>) {
        let mut output=gui.run_ui(RawInput {
            screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1440.,900.))),
            focused:true,events,..Default::default()
        },|ui|app.draw(ui));
        output.textures_delta.clear();
    }

    fn key(gui:&egui::Context,app:&mut EditorApp,key:Key,modifiers:Modifiers) {
        frame(gui,app,vec![Event::Key {key,physical_key:None,pressed:true,repeat:false,modifiers},
            Event::Key {key,physical_key:None,pressed:false,repeat:false,modifiers}]);
    }

    #[test]
    fn command_palette_and_quick_open_execute_once_and_cancel_without_mutation() {
        let fixture=LayoutSaveFixture::new();
        let gui=egui::Context::default();
        let mut app=EditorApp::new(&gui,Some(fixture.root().join("unused.png")),None,None,
            LaunchOptions {project:Some(fixture.root().to_owned()),initial_scene:Some(SCENE_URL.into()),..Default::default()});
        app.ctx.set_settings_store(Box::new(crate::infrastructure::fs_repos::FsSettingsStore {
            user_dir:fixture.root().join("user-settings"),project:crate::infrastructure::fs_repos::ProjectPaths{root:fixture.root().to_owned()}
        }));
        let original=app.ctx.scene.clone();
        app.ctx.execute(Box::new(SetNodeField::new(NodeId(4),NodeField::Name("Edited Left".into()))));
        app.ctx.execute(Box::new(SetNodeField::new(NodeId(6),NodeField::Name("Edited Center".into()))));
        app.ctx.selection.select_node(NodeId(4));
        let selection=app.ctx.selection.current().clone();
        frame(&gui,&mut app,vec![]);
        key(&gui,&mut app,Key::P,Modifiers {ctrl:true,shift:true,..Modifiers::NONE});
        assert!(app.palette.is_open());
        frame(&gui,&mut app,vec![]);frame(&gui,&mut app,vec![]);
        frame(&gui,&mut app,vec![Event::Text("undo".into())]);
        assert_eq!(app.ctx.scene.node(NodeId(6)).unwrap().name,"Edited Center");
        key(&gui,&mut app,Key::Enter,Modifiers::NONE);
        assert!(!app.palette.is_open());
        assert_eq!(app.ctx.scene.node(NodeId(6)).unwrap().name,original.node(NodeId(6)).unwrap().name);
        assert_eq!(app.ctx.scene.node(NodeId(4)).unwrap().name,"Edited Left");
        // Open with shortcut, filter, cancel; Escape must not clear selection.
        frame(&gui,&mut app,vec![]);
        key(&gui,&mut app,Key::O,Modifiers {ctrl:true,..Modifiers::NONE});
        assert!(app.palette.is_open());
        frame(&gui,&mut app,vec![]);frame(&gui,&mut app,vec![]);
        frame(&gui,&mut app,vec![Event::Text("crystal t:model".into())]);
        let before=app.ctx.scene.clone();
        key(&gui,&mut app,Key::Escape,Modifiers::NONE);
        assert!(!app.palette.is_open());
        assert_eq!(app.ctx.selection.current(),&selection);
        assert_eq!(app.ctx.scene,before);
        frame(&gui,&mut app,vec![]);
        key(&gui,&mut app,Key::O,Modifiers {ctrl:true,..Modifiers::NONE});
        frame(&gui,&mut app,vec![]);frame(&gui,&mut app,vec![]);
        frame(&gui,&mut app,vec![Event::Text("crystal t:model".into())]);
        key(&gui,&mut app,Key::Enter,Modifiers::NONE);
        assert!(!app.palette.is_open());
        assert_eq!(app.ctx.selection.current(),&Selection::Asset("db://assets/crystal.mesh".into()));
        assert_eq!(app.ctx.scene,before);
        assert!(app.ctx.history.is_dirty());
    }
    #[test]
    fn editor_only_node_state_is_stage_local_and_never_changes_build_or_saved_scene(){
        use crate::application::context::EditorSelectionFilter;
        use crate::application::commands::Batch;
        use crate::domain::Vec3;
        const B:&str="db://assets/scenes/second.scene";
        const P:&str="db://assets/Slime.prefab";
        let fixture=LayoutSaveFixture::new();
        std::fs::write(fixture.root().join("assets/scenes/second.scene"),fixture.bytes()).unwrap();
        std::fs::write(fixture.root().join("assets/Slime.prefab"),include_str!("../../sample-project/assets/prefabs/Slime.prefab")).unwrap();
        let gui=egui::Context::default();
        let mut app=EditorApp::new(&gui,Some(fixture.root().join("unused.png")),None,None,
            LaunchOptions{project:Some(fixture.root().to_owned()),initial_scene:Some(SCENE_URL.into()),..Default::default()});
        let a=app.ctx.active_scene_document_id();
        let epoch=app.ctx.scene_document_epoch();
        let graph=app.ctx.scene.clone();
        let before_bytes=fixture.bytes();
        let version=app.ctx.history.version();
        let left=NodeId(4);let center=NodeId(6);
        app.ctx.selection.select_node(left);
        app.ctx.post("set-editor-node-hidden",serde_json::json!({"epoch":epoch,"id":left.0,"value":true}));
        app.router.pump(&mut app.ctx);
        assert!(app.ctx.editor_node_hidden(left));
        assert!(app.ctx.selection.nodes().is_empty());
        assert!(!app.ctx.editor_can_select(left));
        assert!(app.ctx.scene.node(left).unwrap().active);
        app.ctx.post("set-editor-node-locked",serde_json::json!({"epoch":epoch,"id":center.0,"value":true}));
        app.router.pump(&mut app.ctx);
        assert!(app.ctx.editor_node_locked(center));
        assert!(!app.ctx.editor_can_select(center));
        assert!(!app.ctx.execute(Box::new(Batch::new("Mixed",vec![
            Box::new(SetNodeField::new(left,NodeField::Position(Vec3::new(10.,0.,0.)))),
            Box::new(SetNodeField::new(center,NodeField::Name("Forbidden".into())))
        ]))));
        assert_eq!(app.ctx.scene,graph);
        assert_eq!(app.ctx.history.version(),version);
        assert!(!app.ctx.history.is_dirty());
        app.ctx.set_editor_selection_filter(EditorSelectionFilter::Mesh3D);
        app.ctx.post("select-all-nodes",serde_json::json!({}));
        app.router.pump(&mut app.ctx);
        assert_eq!(app.ctx.selection.nodes(),&[NodeId(8)]);
        assert!(app.ctx.isolate_editor_selection());
        assert!(app.ctx.editor_node_visible(NodeId(8)));
        assert!(!app.ctx.editor_node_visible(center));
        frame(&gui,&mut app,vec![]);
        assert_eq!(app.ctx.capture_build_snapshot().scene,graph);
        assert_eq!(app.ctx.scene,graph);
        assert_eq!(fixture.bytes(),before_bytes);
        app.ctx.refresh_assets();
        assert!(app.ctx.open_scene_document(B));
        let b=app.ctx.active_scene_document_id();
        assert_ne!(a,b);
        assert!(!app.ctx.editor_node_hidden(left));
        assert!(!app.ctx.editor_node_locked(center));
        assert_eq!(app.ctx.editor_selection_filter(),EditorSelectionFilter::All);
        // A delayed UI event from A may not touch B even when both use NodeId(4).
        app.ctx.post("set-editor-node-hidden",serde_json::json!({"epoch":epoch,"id":left.0,"value":true}));
        app.router.pump(&mut app.ctx);
        assert!(!app.ctx.editor_node_hidden(left));
        assert!(app.ctx.activate_scene_document(a));
        assert!(app.ctx.editor_node_hidden(left));
        assert!(app.ctx.editor_node_locked(center));
        assert!(app.ctx.editor_isolated());
        assert!(app.ctx.enter_prefab_edit(P));
        assert!(!app.ctx.editor_isolated());
        assert_eq!(app.ctx.editor_selection_filter(),EditorSelectionFilter::All);
        assert!(app.ctx.set_editor_node_locked(app.ctx.scene.root,true));
        assert!(app.ctx.editor_node_locked(app.ctx.scene.root));
        app.ctx.exit_prefab_edit(false);
        assert!(app.ctx.editor_node_hidden(left));
        assert!(app.ctx.editor_node_locked(center));
        assert!(app.ctx.editor_isolated());
        assert!(!app.ctx.editor_node_locked(app.ctx.scene.root));
        app.ctx.clear_editor_isolate();
        app.ctx.show_all_editor_nodes();
        app.ctx.unlock_all_editor_nodes();
        app.ctx.set_editor_selection_filter(EditorSelectionFilter::All);
        assert!(app.ctx.editor_can_select(center));
        assert!(app.ctx.editor_can_select(left));
        assert_eq!(app.ctx.scene,graph);
        assert_eq!(app.ctx.history.version(),version);
    }

    #[test]
    fn prefab_stage_ui_close_cancel_save_quit_and_atomic_conflict(){
        use crate::application::{context::SceneCloseDecision,ports::AssetRepository};
        use crate::infrastructure::fs_repos::{FsAssetRepository,ProjectPaths};
        use crate::domain::asset::AssetTypeTable;
        const PREFAB:&str="db://assets/Slime.prefab";
        let fixture=LayoutSaveFixture::new();
        let path=fixture.root().join("assets/Slime.prefab");
        let contents=include_str!("../../sample-project/assets/prefabs/Slime.prefab");
        std::fs::write(&path,contents).unwrap();
        let gui=egui::Context::default();
        let mut app=EditorApp::new(&gui,Some(fixture.root().join("unused.png")),None,None,
            LaunchOptions{project:Some(fixture.root().to_owned()),initial_scene:Some(SCENE_URL.into()),..Default::default()});
        app.ctx.refresh_assets();
        app.ctx.execute(Box::new(SetNodeField::new(NodeId(4),NodeField::Name("Owner stays dirty".into()))));
        let graph=app.ctx.scene.clone();
        frame(&gui,&mut app,vec![]);
        crate::presentation::ping::request_select_node(&gui,NodeId(4));
        app.ctx.post("edit-prefab",serde_json::json!({"url":PREFAB}));
        app.router.pump(&mut app.ctx);
        assert_eq!(app.ctx.prefab_edit_url(),Some(PREFAB));
        frame(&gui,&mut app,vec![]);
        assert_eq!(app.ctx.selection.nodes(),&[app.ctx.scene.root]);
        app.ctx.rename_asset(PREFAB,"Renamed.prefab");
        app.ctx.delete_asset(PREFAB);
        assert_eq!(std::fs::read_to_string(&path).unwrap(),contents);
        let root=app.ctx.scene.root;
        app.ctx.execute(Box::new(SetNodeField::new(root,NodeField::Name("Prefab draft".into()))));
        frame(&gui,&mut app,vec![]);frame(&gui,&mut app,vec![]);
        key(&gui,&mut app,Key::W,Modifiers{ctrl:true,..Modifiers::NONE});
        assert!(app.ctx.pending_prefab_close().is_some());
        frame(&gui,&mut app,vec![]);frame(&gui,&mut app,vec![]);
        let cancel=gui.data(|d|d.get_temp::<egui::Rect>(egui::Id::new("prefab-close-test-cancel"))).unwrap().center();
        let click=|gui:&egui::Context,app:&mut EditorApp,pos:egui::Pos2|{
            frame(gui,app,vec![Event::PointerMoved(pos),Event::PointerButton{pos,button:egui::PointerButton::Primary,pressed:true,modifiers:Modifiers::NONE}]);
            frame(gui,app,vec![Event::PointerMoved(pos),Event::PointerButton{pos,button:egui::PointerButton::Primary,pressed:false,modifiers:Modifiers::NONE}]);
        };
        click(&gui,&mut app,cancel);
        assert!(app.ctx.pending_prefab_close().is_none());
        assert_eq!(app.ctx.prefab_edit_url(),Some(PREFAB));
        assert!(app.ctx.history.is_dirty());
        assert!(app.ctx.request_close_prefab(false));
        let stale=app.ctx.pending_prefab_close().unwrap();
        app.ctx.execute(Box::new(SetNodeField::new(root,NodeField::Name("Newer draft".into()))));
        assert!(!app.ctx.resolve_prefab_close(stale.token,SceneCloseDecision::Discard));
        assert!(app.ctx.history.is_dirty());
        // A checked write declines a changed source, leaves original bytes/temporary siblings alone.
        let repo=FsAssetRepository{paths:ProjectPaths{root:fixture.root().to_owned()},types:AssetTypeTable::default(),max_entries:100};
        std::fs::write(&path,format!("{contents}\n")).unwrap();
        assert!(repo.write_text_checked(PREFAB,contents,"replacement").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(),format!("{contents}\n"));
        assert!(!std::fs::read_dir(path.parent().unwrap()).unwrap().filter_map(Result::ok).any(|e|e.file_name().to_string_lossy().ends_with(".tmp")));
        std::fs::write(&path,contents).unwrap();
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;
            let lock=std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&path).unwrap();
            app.ctx.save_prefab_edit();
            assert!(app.ctx.history.is_dirty());
            drop(lock);
            assert_eq!(std::fs::read_to_string(&path).unwrap(),contents);
        }
        assert!(app.ctx.request_quit_scene_documents());
        let prompt=app.ctx.pending_prefab_close().unwrap();
        assert!(prompt.quitting);
        frame(&gui,&mut app,vec![]);frame(&gui,&mut app,vec![]);
        let save=gui.data(|d|d.get_temp::<egui::Rect>(egui::Id::new("prefab-close-test-save"))).unwrap().center();
        click(&gui,&mut app,save);
        assert!(app.ctx.prefab_edit_url().is_none());
        assert_eq!(app.ctx.scene,graph);
        assert!(app.ctx.history.is_dirty());
        assert!(std::fs::read_to_string(&path).unwrap().contains("Newer draft"));
        let quit=app.ctx.pending_scene_close().unwrap();
        assert!(quit.quitting);
        assert!(app.ctx.resolve_scene_close(quit.token,SceneCloseDecision::Cancel));
        assert!(!app.ctx.take_scene_quit_approval());
    }

    #[test]
    fn additive_scene_stages_are_live_read_only_and_never_in_build_snapshot() {
        use crate::application::context::AuthoringStageId;
        use crate::domain::NodeId;
        const B:&str="db://assets/scenes/reference.scene";
        let fixture=LayoutSaveFixture::new();
        std::fs::write(fixture.root().join("assets/scenes/reference.scene"),fixture.bytes()).unwrap();
        let gui=egui::Context::default();
        let mut app=EditorApp::new(&gui,Some(fixture.root().join("unused.png")),None,None,
            LaunchOptions {project:Some(fixture.root().to_owned()),initial_scene:Some(SCENE_URL.into()),..Default::default()});
        let a=app.ctx.active_scene_document_id();
        app.ctx.execute(Box::new(SetNodeField::new(NodeId(4),NodeField::Name("Reference draft".into()))));
        let graph_a=app.ctx.scene.clone();
        app.ctx.refresh_assets();
        assert!(app.ctx.open_scene_document(B));
        let b=app.ctx.active_scene_document_id();
        let graph_b=app.ctx.scene.clone();
        app.ctx.post("set-scene-reference",serde_json::json!({"id":a.0,"visible":true}));
        app.router.pump(&mut app.ctx);
        assert!(app.ctx.scene_reference_enabled(a));
        assert_eq!(app.ctx.reference_scene_stages().len(),1);
        assert_eq!(app.ctx.reference_scene_stages()[0].0,a);
        assert_eq!(app.ctx.reference_scene_stages()[0].1,&graph_a);
        assert_eq!(app.ctx.capture_build_snapshot().scene,graph_b);
        // Draw the real Scene panel with reference overlay; no content is appended.
        frame(&gui,&mut app,vec![]);
        assert_eq!(app.ctx.scene,graph_b);
        assert_eq!(app.ctx.authoring_stage_id(),AuthoringStageId::Scene(b));
        app.ctx.execute(Box::new(SetNodeField::new(NodeId(4),NodeField::Name("Active B".into()))));
        assert_eq!(app.ctx.reference_scene_stages()[0].1,&graph_a);
        app.ctx.undo();
        assert_eq!(app.ctx.scene,graph_b);
        assert!(app.ctx.set_scene_reference(b,true));
        assert!(app.ctx.activate_scene_document(a));
        assert_eq!(app.ctx.reference_scene_stages()[0].0,b);
        assert_eq!(app.ctx.scene,graph_a);
        assert!(app.ctx.close_parked_scene_document(b));
        assert!(!app.ctx.scene_reference_enabled(b));
        assert!(app.ctx.reference_scene_stages().is_empty());
        assert!(!app.ctx.set_scene_reference(b,true));
        assert_eq!(app.ctx.capture_build_snapshot().scene,graph_a);
    }

    #[test]
    fn scene_documents_route_isolates_colliding_nodes_history_and_camera() {
        use crate::application::camera_bookmarks::CameraView;
        use crate::domain::Vec2;
        const B:&str="db://assets/scenes/second.scene";
        let fixture=LayoutSaveFixture::new();
        let path_b=fixture.root().join("assets/scenes/second.scene");
        std::fs::write(&path_b,fixture.bytes()).unwrap();
        let gui=egui::Context::default();
        let mut app=EditorApp::new(&gui,Some(fixture.root().join("unused.png")),None,None,
            LaunchOptions {project:Some(fixture.root().to_owned()),initial_scene:Some(SCENE_URL.into()),..Default::default()});
        app.ctx.refresh_assets();
        let node=NodeId(4);
        let a=app.ctx.active_scene_document_id();
        let original=app.ctx.scene.node(node).unwrap().name.clone();
        let view_a=CameraView{center:Vec2::new(12.,34.),zoom:1.5};
        app.ctx.set_scene_document_view(view_a);
        app.ctx.execute(Box::new(SetNodeField::new(node,NodeField::Name("Scene A edit".into()))));
        app.ctx.selection.select_node(node);
        let version_a=app.ctx.history.version();
        let stale_creation=crate::application::palette::node_templates(&app.ctx).first().unwrap().args.clone();
        // Route then pump explicitly to test the entry point without a UI frame
        // changing the camera or using the captured ScenePanel state.
        app.ctx.post("open-scene-document",serde_json::json!({"url":B}));
        app.ctx.post("undo",serde_json::json!({})); // stale command from A
        app.router.pump(&mut app.ctx);
        let b=app.ctx.active_scene_document_id();
        assert_ne!(a,b);
        assert_eq!(app.ctx.scene_url.as_deref(),Some(B));
        assert_eq!(app.ctx.scene.node(node).unwrap().name,original);
        assert!(!app.ctx.history.is_dirty());
        assert!(!app.ctx.history.can_undo());
        assert!(app.ctx.selection.nodes().is_empty());
        assert!(app.ctx.scene_document_view().is_none());
        assert!(crate::application::palette::create_node(&mut app.ctx,&stale_creation).is_err());
        app.ctx.playing=true;
        assert!(!app.ctx.activate_scene_document(a));
        app.ctx.playing=false;
        let view_b=CameraView{center:Vec2::new(-9.,2.),zoom:0.75};
        app.ctx.set_scene_document_view(view_b);
        app.ctx.execute(Box::new(SetNodeField::new(node,NodeField::Name("Scene B edit".into()))));
        app.ctx.selection.select_node(NodeId(6));
        app.ctx.undo(); // B only: undo to clean, redo remains
        assert_eq!(app.ctx.scene.node(node).unwrap().name,original);
        assert!(!app.ctx.history.is_dirty());
        assert!(app.ctx.history.can_redo());
        app.ctx.post("activate-scene-document",serde_json::json!({"id":a.0}));
        app.router.pump(&mut app.ctx);
        assert_eq!(app.ctx.scene.node(node).unwrap().name,"Scene A edit");
        assert_eq!(app.ctx.history.version(),version_a);
        assert!(app.ctx.history.is_dirty());
        assert_eq!(app.ctx.selection.nodes(),&[node]);
        assert_eq!(app.ctx.scene_document_view(),Some(view_a));
        assert!(app.ctx.workspace_has_dirty_documents());
        // OS close must be cancelled, even with an idle host and dirty A.
        let mut raw=RawInput {screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1440.,900.))),focused:true,..Default::default()};
        raw.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().events.push(egui::ViewportEvent::Close);
        let mut output=gui.run_ui(raw,|ui|app.draw(ui));
        output.textures_delta.clear();
        assert!(output.viewport_output[&egui::ViewportId::ROOT].commands.iter().any(|c|matches!(c,egui::ViewportCommand::CancelClose)));
        let prompt=app.ctx.pending_scene_close().unwrap();
        assert!(prompt.quitting);
        assert!(app.ctx.resolve_scene_close(prompt.token,crate::application::context::SceneCloseDecision::Cancel));
        frame(&gui,&mut app,vec![]);
        assert!(app.workbench.is_open("scene-documents"));
        frame(&gui,&mut app,vec![]);
        assert_eq!(app.ctx.scene_document_view(),Some(view_a));
        assert!(!app.ctx.open_scene_document("db://assets/scenes/missing.scene"));
        assert_eq!(app.ctx.active_scene_document_id(),a);
        app.ctx.save_scene_as(B); // disallow collision with parked B
        assert_eq!(app.ctx.scene_url.as_deref(),Some(SCENE_URL));
        assert_eq!(std::fs::read(&path_b).unwrap(),fixture.bytes());
        app.ctx.delete_asset(B);
        app.ctx.rename_asset("db://assets/scenes","renamed");
        assert!(path_b.is_file());
        app.ctx.save_scene();
        assert!(!app.ctx.history.is_dirty());
        assert!(app.ctx.open_scene_document(B));
        assert_eq!(app.ctx.active_scene_document_id(),b);
        assert_eq!(app.ctx.scene.node(node).unwrap().name, original);
        assert!(app.ctx.history.can_redo());
        assert_eq!(app.ctx.selection.nodes(),&[NodeId(6)]);
        assert_eq!(app.ctx.scene_document_view(),Some(view_b));
        app.ctx.redo();
        assert_eq!(app.ctx.scene.node(node).unwrap().name,"Scene B edit");
        assert!(app.ctx.history.is_dirty());
        assert!(app.ctx.activate_scene_document(a));
        assert!(!app.ctx.close_parked_scene_document(b)); // dirty inactive cannot be discarded
        assert!(app.ctx.activate_scene_document(b));
        app.ctx.undo();
        assert!(app.ctx.activate_scene_document(a));
        assert!(app.ctx.close_parked_scene_document(b));
        assert_eq!(app.ctx.scene_document_info().len(),1);
        assert!(!app.ctx.workspace_has_dirty_documents());
    }

    #[test]
    fn scene_tabs_save_all_partial_failure_close_decisions_and_reopen() {
        use crate::application::context::SceneCloseDecision;
        use crate::application::ports::SceneRepository;
        const B:&str="db://assets/scenes/second.scene";
        let fixture=LayoutSaveFixture::new();
        let path_b=fixture.root().join("assets/scenes/second.scene");
        std::fs::write(&path_b,fixture.bytes()).unwrap();
        let gui=egui::Context::default();
        let mut app=EditorApp::new(&gui,Some(fixture.root().join("unused.png")),None,None,
            LaunchOptions {project:Some(fixture.root().to_owned()),initial_scene:Some(SCENE_URL.into()),..Default::default()});
        let route=|app:&mut EditorApp,message:&str,args:serde_json::Value| {
            app.ctx.post(message,args);
            app.router.pump(&mut app.ctx);
        };
        app.ctx.refresh_assets();
        let a=app.ctx.active_scene_document_id();
        app.ctx.execute(Box::new(SetNodeField::new(NodeId(4),NodeField::Name("Saved A".into()))));
        route(&mut app,"open-scene",serde_json::json!({"url":B}));
        let b=app.ctx.active_scene_document_id();
        assert_ne!(a,b);
        app.ctx.execute(Box::new(SetNodeField::new(NodeId(4),NodeField::Name("Saved B".into()))));
        // Normal New route creates a third scene even while A/B dirty.
        route(&mut app,"load-empty-scene",serde_json::json!({}));
        let c=app.ctx.active_scene_document_id();
        assert_ne!(b,c);
        assert!(app.ctx.scene_url.is_none());
        assert!(app.ctx.scene_document_info().iter().find(|r|r.id==c).unwrap().dirty);
        assert_eq!(app.ctx.scene_document_info().len(),3);
        // Force a real write failure for parked B. All docs remain open.
        std::fs::remove_file(&path_b).unwrap();
        std::fs::create_dir(&path_b).unwrap();
        route(&mut app,"save-all-scenes",serde_json::json!({}));
        let rows=app.ctx.scene_document_info();
        assert_eq!(app.ctx.active_scene_document_id(),c);
        assert_eq!(rows.len(),3);
        assert!(!rows.iter().find(|r|r.id==a).unwrap().dirty);
        assert!(rows.iter().find(|r|r.id==b).unwrap().dirty);
        assert!(!rows.iter().find(|r|r.id==c).unwrap().dirty);
        let c_url=app.ctx.scene_url.clone().unwrap();
        let repo=crate::infrastructure::fs_repos::FsSceneRepository {paths:crate::infrastructure::fs_repos::ProjectPaths {root:fixture.root().to_owned()}};
        assert_eq!(repo.load(SCENE_URL).unwrap().node(NodeId(4)).unwrap().name,"Saved A");
        assert!(repo.load(&c_url).is_ok());
        assert!(repo.save_new(SCENE_URL,&app.ctx.scene).is_err());
        assert_eq!(repo.load(SCENE_URL).unwrap().node(NodeId(4)).unwrap().name,"Saved A");
        // Close Others includes B and preserves all documents if Save fails.
        route(&mut app,"close-other-scenes",serde_json::json!({"id":c.0}));
        let prompt=app.ctx.pending_scene_close().unwrap();
        assert_eq!(prompt.documents.len(),2);
        assert!(!app.ctx.resolve_scene_close(prompt.token,SceneCloseDecision::Save));
        assert_eq!(app.ctx.scene_document_info().len(),3);
        let refreshed=app.ctx.pending_scene_close().unwrap();
        assert_ne!(refreshed.token,prompt.token);
        assert!(app.ctx.resolve_scene_close(refreshed.token,SceneCloseDecision::Cancel));
        std::fs::remove_dir(&path_b).unwrap();
        std::fs::write(&path_b,fixture.bytes()).unwrap();
        // Use the actual interactive tab button to activate B.
        frame(&gui,&mut app,vec![]);frame(&gui,&mut app,vec![]);
        let rect=gui.data(|d|d.get_temp::<egui::Rect>(egui::Id::new(("scene-tab-test",b.0)))).unwrap();
        let click=|gui:&egui::Context,app:&mut EditorApp,pos:egui::Pos2| {
            frame(gui,app,vec![Event::PointerMoved(pos),Event::PointerButton {pos,button:egui::PointerButton::Primary,pressed:true,modifiers:Modifiers::NONE}]);
            frame(gui,app,vec![Event::PointerMoved(pos),Event::PointerButton {pos,button:egui::PointerButton::Primary,pressed:false,modifiers:Modifiers::NONE}]);
        };
        click(&gui,&mut app,rect.center());
        assert_eq!(app.ctx.active_scene_document_id(),b);
        assert_eq!(app.ctx.scene.node(NodeId(4)).unwrap().name,"Saved B");
        assert!(app.ctx.history.is_dirty());
        // Ctrl+W opens a decision. Cancel via actual modal click, no loss.
        frame(&gui,&mut app,vec![]);
        key(&gui,&mut app,Key::W,Modifiers{ctrl:true,..Modifiers::NONE});
        assert!(app.ctx.pending_scene_close().is_some());
        frame(&gui,&mut app,vec![]);frame(&gui,&mut app,vec![]);
        let cancel=gui.data(|d|d.get_temp::<egui::Rect>(egui::Id::new("scene-close-test-cancel"))).unwrap();
        click(&gui,&mut app,cancel.center());
        assert!(app.ctx.pending_scene_close().is_none());
        assert_eq!(app.ctx.active_scene_document_id(),b);
        // Stale confirmation cannot discard a later edit.
        assert!(app.ctx.request_close_scene_document(b));
        let stale=app.ctx.pending_scene_close().unwrap();
        app.ctx.execute(Box::new(SetNodeField::new(NodeId(4),NodeField::Name("Later B".into()))));
        assert!(!app.ctx.resolve_scene_close(stale.token,SceneCloseDecision::Discard));
        assert_eq!(app.ctx.scene.node(NodeId(4)).unwrap().name,"Later B");
        // Explicit discard closes B, Reopen reads disk, not discarded edits.
        assert!(app.ctx.request_close_scene_document(b));
        let discard=app.ctx.pending_scene_close().unwrap();
        assert!(app.ctx.resolve_scene_close(discard.token,SceneCloseDecision::Discard));
        assert_eq!(app.ctx.active_scene_document_id(),c);
        assert_eq!(app.ctx.scene_document_info().len(),2);
        route(&mut app,"reopen-closed-scene",serde_json::json!({}));
        let reopened=app.ctx.active_scene_document_id();
        assert_ne!(reopened,b);
        assert_eq!(app.ctx.scene_url.as_deref(),Some(B));
        assert_ne!(app.ctx.scene.node(NodeId(4)).unwrap().name,"Later B");
        assert!(!app.ctx.history.is_dirty());
        // Save As must create a distinct file while preserving this ID.
        route(&mut app,"save-as-scene",serde_json::json!({}));
        assert_eq!(app.ctx.active_scene_document_id(),reopened);
        assert_ne!(app.ctx.scene_url.as_deref(),Some(B));
        assert!(repo.load(B).is_ok());
        // Close Others clean; then last tab leaves a clean empty shell.
        assert!(app.ctx.request_close_other_scenes(reopened));
        assert_eq!(app.ctx.scene_document_info().len(),1);
        assert!(app.ctx.request_close_scene_document(reopened));
        assert!(app.ctx.scene_url.is_none());
        assert!(!app.ctx.workspace_has_dirty_documents());
        route(&mut app,"load-empty-scene",serde_json::json!({}));
        assert_eq!(app.ctx.scene_document_info().len(),1);
        assert!(app.ctx.workspace_has_dirty_documents());
        assert!(app.ctx.request_quit_scene_documents());
        let quit=app.ctx.pending_scene_close().unwrap();
        assert!(quit.quitting);
        assert!(app.ctx.resolve_scene_close(quit.token,SceneCloseDecision::Save));
        assert!(app.ctx.take_scene_quit_approval());
        assert!(!app.ctx.workspace_has_dirty_documents());
        assert!(app.ctx.scene_url.is_some());
    }

    #[test]
    fn scene_safety_detects_external_bytes_blocks_overwrite_and_recovers_across_sessions() {
        use crate::application::{context::SceneDiskState,ports::SceneRepository};
        use crate::infrastructure::{fs_repos::{FsSceneRepository,ProjectPaths},scene_recovery::FsSceneRecoveryStore};
        const B:&str="db://assets/scenes/second.scene";
        let fixture=LayoutSaveFixture::new();
        let path_a=fixture.root().join(crate::infrastructure::layout_save_fixture::SCENE_REL);
        let path_b=fixture.root().join("assets/scenes/second.scene");
        std::fs::write(&path_b,fixture.bytes()).unwrap();
        let settings=fixture.root().join("user-recovery");
        let store=||FsSceneRecoveryStore::for_project(&settings,fixture.root());
        let repo=FsSceneRepository{paths:ProjectPaths{root:fixture.root().to_owned()}};
        let gui=egui::Context::default();
        let mut app=EditorApp::new(&gui,Some(fixture.root().join("unused.png")),None,None,
            LaunchOptions {project:Some(fixture.root().to_owned()),initial_scene:Some(SCENE_URL.into()),..Default::default()});
        app.ctx.set_scene_recovery_store(Box::new(store()));
        let route=|app:&mut EditorApp,message:&str,args:serde_json::Value|{app.ctx.post(message,args);app.router.pump(&mut app.ctx);};
        app.ctx.refresh_assets();
        let a=app.ctx.active_scene_document_id();
        app.ctx.execute(Box::new(SetNodeField::new(NodeId(4),NodeField::Name("Local A".into()))));
        assert!(app.ctx.open_scene_document(B));
        let b=app.ctx.active_scene_document_id();
        app.ctx.execute(Box::new(SetNodeField::new(NodeId(4),NodeField::Name("Local B".into()))));
        // Same-size whitespace change is detected by exact raw bytes, not mtime/asset size.
        let before=std::fs::read(&path_a).unwrap();
        let mut changed=before.clone();
        let index=changed.iter().position(|v|*v==b' ').unwrap();
        changed[index]=b'\t';
        assert_eq!(changed.len(),before.len());
        std::fs::write(&path_a,&changed).unwrap();
        route(&mut app,"check-scene-files",serde_json::json!({}));
        assert_eq!(app.ctx.scene_document_info().iter().find(|d|d.id==a).unwrap().disk_state,SceneDiskState::Changed);
        assert!(!app.ctx.save_all_scene_documents()); // parked A conflicts, B saves
        assert_eq!(std::fs::read(&path_a).unwrap(),changed);
        assert_eq!(app.ctx.active_scene_document_id(),b);
        assert!(!app.ctx.history.is_dirty());
        assert_eq!(repo.load(B).unwrap().node(NodeId(4)).unwrap().name,"Local B");
        // Exercise actual timed editor autosave with an injected elapsed clock.
        let screenshot=app.screenshot.take();
        app.recovery_checked=std::time::Instant::now()-std::time::Duration::from_secs(31);
        frame(&gui,&mut app,vec![]);
        app.screenshot=screenshot;
        assert_eq!(app.ctx.list_scene_recovery().unwrap().records.len(),1);
        // Stale disk review cannot reload a later file revision.
        let first=app.ctx.compare_scene_document(a).unwrap();
        assert!(first.changed>0);
        let mut external=repo.load(SCENE_URL).unwrap();
        external.node_mut(NodeId(4)).unwrap().name="External A".into();
        repo.save(SCENE_URL,&external).unwrap();
        let external_bytes=std::fs::read(&path_a).unwrap();
        assert!(!app.ctx.reload_scene_document(first.review));
        // Save As Copy on an inactive tab preserves active B and disk A.
        assert!(app.ctx.save_scene_document_copy(a));
        assert_eq!(app.ctx.active_scene_document_id(),b);
        let copy_url=app.ctx.scene_document_info().iter().find(|x|x.id==a).unwrap().url.clone().unwrap();
        assert_ne!(copy_url,SCENE_URL);
        assert_eq!(std::fs::read(&path_a).unwrap(),external_bytes);
        assert_eq!(repo.load(&copy_url).unwrap().node(NodeId(4)).unwrap().name,"Local A");
        assert!(app.ctx.list_scene_recovery().unwrap().records.is_empty());
        // Missing named scene may not be recreated by normal Save.
        app.ctx.execute(Box::new(SetNodeField::new(NodeId(4),NodeField::Name("B after delete".into()))));
        std::fs::remove_file(&path_b).unwrap();
        route(&mut app,"check-scene-files",serde_json::json!({}));
        assert_eq!(app.ctx.scene_document_info().iter().find(|r|r.id==b).unwrap().disk_state,SceneDiskState::Missing);
        app.ctx.save_scene();
        assert!(!path_b.exists());
        assert!(app.ctx.history.is_dirty());
        assert!(app.ctx.save_scene_document_copy(b));
        assert!(!path_b.exists());
        // New open of original A follows real external file. Make local dirty,
        // review, reject stale local edit, then explicitly reload with archive.
        app.ctx.refresh_assets();
        assert!(app.ctx.open_scene_document(SCENE_URL));
        let original_id=app.ctx.active_scene_document_id();
        assert_ne!(a,original_id);
        app.ctx.execute(Box::new(SetNodeField::new(NodeId(4),NodeField::Name("Recover me".into()))));
        let review=app.ctx.compare_scene_document(original_id).unwrap();
        app.ctx.execute(Box::new(SetNodeField::new(NodeId(4),NodeField::Name("Recover newest".into()))));
        assert!(!app.ctx.reload_scene_document(review.review));
        let review=app.ctx.compare_scene_document(original_id).unwrap();
        route(&mut app,"reload-scene-document",serde_json::to_value(review.review).unwrap());
        assert_eq!(app.ctx.scene.node(NodeId(4)).unwrap().name,"External A");
        assert!(!app.ctx.history.is_dirty());
        assert_eq!(std::fs::read(&path_a).unwrap(),external_bytes);
        let archive=app.ctx.list_scene_recovery().unwrap().records;
        assert_eq!(archive.len(),1);
        let archived_key=archive[0].key.clone();
        // Recovery persists in same project, not another. Restore does not
        // overwrite source and yields a new untitled identity with no history.
        let other=FsSceneRecoveryStore::for_project(&settings,&fixture.root().join("different-project"));
        use crate::application::scene_recovery::SceneRecoveryStore;
        assert!(other.list().unwrap().records.is_empty());
        let mut reopened=EditorApp::new(&egui::Context::default(),Some(fixture.root().join("unused2.png")),None,None,
            LaunchOptions {project:Some(fixture.root().to_owned()),initial_scene:Some(SCENE_URL.into()),..Default::default()});
        reopened.ctx.set_scene_recovery_store(Box::new(store()));
        assert_eq!(reopened.ctx.list_scene_recovery().unwrap().records[0].key,archived_key);
        route(&mut reopened,"restore-scene-recovery",serde_json::json!({"key":archived_key}));
        assert!(reopened.ctx.scene_url.is_none());
        assert_eq!(reopened.ctx.scene.node(NodeId(4)).unwrap().name,"Recover newest");
        assert!(reopened.ctx.workspace_has_dirty_documents());
        assert_eq!(std::fs::read(&path_a).unwrap(),external_bytes);
        assert!(reopened.ctx.capture_scene_recovery());
        assert!(reopened.ctx.capture_scene_recovery()); // no duplicate for same revision
        assert_eq!(reopened.ctx.list_scene_recovery().unwrap().records.len(),2);
        // Invalid checksum/snapshot is never loaded as a graph.
        let disk_store=store();
        std::fs::write(disk_store.directory.join("broken.json"),br#"{"schema":1}"#).unwrap();
        assert!(!reopened.ctx.restore_scene_recovery("broken"));
        let mut corrupt=disk_store.load(&archived_key).unwrap();
        corrupt.key="corrupt-checksum".into();
        corrupt.revision=crate::application::ports::SceneRevision([0;32]);
        std::fs::write(disk_store.directory.join("corrupt-checksum.json"),serde_json::to_vec(&corrupt).unwrap()).unwrap();
        assert!(!reopened.ctx.restore_scene_recovery("corrupt-checksum"));
        assert_eq!(reopened.ctx.list_scene_recovery().unwrap().warnings.len(),2);
        route(&mut reopened,"delete-scene-recovery",serde_json::json!({"key":archived_key}));
        assert_eq!(reopened.ctx.list_scene_recovery().unwrap().records.len(),1);
        // User entry point registered and available.
        app.ctx.post("open-panel",serde_json::json!({"panel":"scene-safety"}));
        frame(&gui,&mut app,vec![]);frame(&gui,&mut app,vec![]);
        assert!(app.workbench.is_open("scene-safety"));
    }

    #[test]
    fn display_preferences_and_dock_keyboard_work_at_injected_windows_dpi() {
        use crate::application::settings::SettingsScope;
        let fixture=LayoutSaveFixture::new();
        let gui=egui::Context::default();
        let mut app=EditorApp::new(&gui,Some(fixture.root().join("unused.png")),None,None,
            LaunchOptions {project:Some(fixture.root().to_owned()),initial_scene:Some(SCENE_URL.into()),..Default::default()});
        let bind_store=|| Box::new(crate::infrastructure::fs_repos::FsSettingsStore {
            user_dir:fixture.root().join("display-prefs"),project:crate::infrastructure::fs_repos::ProjectPaths{root:fixture.root().to_owned()}
        });
        app.ctx.set_settings_store(bind_store());
        app.ctx.execute(Box::new(SetNodeField::new(NodeId(4),NodeField::Name("Dirty Left".into()))));
        app.ctx.selection.select_node(NodeId(4));
        let scene=app.ctx.scene.clone();
        let selection=app.ctx.selection.current().clone();
        let revision=app.ctx.history.version();
        let dock_ids=app.workbench.layout.panel_ids();
        let scaled_frame=|gui:&egui::Context, app:&mut EditorApp, dpi:f32, events:Vec<Event>| {
            let mut raw=RawInput {screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1440./dpi,900./dpi))),
                focused:true,events,..Default::default()};
            raw.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point=Some(dpi);
            let mut output=gui.run_ui(raw,|ui|app.draw(ui));
            // No GPU renderer in this fixture: acknowledge intentionally
            // discarded font texture updates, as the other UI tests do.
            output.textures_delta.clear();
        };
        assert!(app.ctx.set_setting("ui_scale",serde_json::json!("100%")));
        for dpi in [1.,1.5,2.] {
            scaled_frame(&gui,&mut app,dpi,vec![]);
            scaled_frame(&gui,&mut app,dpi,vec![]);
            assert!((gui.pixels_per_point()-dpi).abs()<0.001);
            app.ctx.post("command-palette",serde_json::json!({}));
            for _ in 0..3 {scaled_frame(&gui,&mut app,dpi,vec![]);}
            assert!(app.palette.is_open());
            let search=gui.read_response(egui::Id::new("editor-command-palette-search")).unwrap();
            assert!(gui.content_rect().expand(1.0).contains_rect(search.rect),"search reachable at DPI {dpi}: {:?}",search.rect);
            let start=app.palette.selected_key().unwrap().to_owned();
            scaled_frame(&gui,&mut app,dpi,vec![Event::Key{key:Key::PageDown,physical_key:None,pressed:true,repeat:false,modifiers:Modifiers::NONE}]);
            assert_ne!(app.palette.selected_key(),Some(start.as_str()));
            scaled_frame(&gui,&mut app,dpi,vec![Event::Key{key:Key::PageUp,physical_key:None,pressed:true,repeat:false,modifiers:Modifiers::NONE}]);
            assert_eq!(app.palette.selected_key(),Some(start.as_str()));
            scaled_frame(&gui,&mut app,dpi,vec![Event::Key{key:Key::Escape,physical_key:None,pressed:true,repeat:false,modifiers:Modifiers::NONE},
                Event::Key{key:Key::PageDown,physical_key:None,pressed:false,repeat:false,modifiers:Modifiers::NONE},
                Event::Key{key:Key::PageUp,physical_key:None,pressed:false,repeat:false,modifiers:Modifiers::NONE},
                Event::Key{key:Key::Escape,physical_key:None,pressed:false,repeat:false,modifiers:Modifiers::NONE}]);
            assert!(!app.palette.is_open());
        }
        app.ctx.post("set-ui-scale",serde_json::json!({"scale":"150%"}));
        for _ in 0..3 {scaled_frame(&gui,&mut app,2.,vec![]);}
        assert!((gui.pixels_per_point()-3.).abs()<0.001);
        assert_eq!(app.ctx.setting("ui_scale"),serde_json::json!("150%"));
        let saved=app.ctx.setting("ui_scale");
        assert!(!app.ctx.set_setting("ui_scale",serde_json::json!("999%")));
        app.ctx.set_settings_store(bind_store());
        app.ctx.load_settings();
        assert_eq!(app.ctx.setting("ui_scale"),saved);
        // Reset scale through the registered menu message and navigate tabs.
        app.ctx.post("set-ui-scale",serde_json::json!({"scale":"100%"}));
        app.ctx.post("open-panel",serde_json::json!({"panel":"scene"}));
        frame(&gui,&mut app,vec![]);
        frame(&gui,&mut app,vec![]);
        let mods=Modifiers{ctrl:true,alt:true,..Modifiers::NONE};
        key(&gui,&mut app,Key::ArrowRight,mods);
        assert_eq!(app.workbench.focused.as_deref(),Some("game"));
        key(&gui,&mut app,Key::ArrowLeft,mods);
        assert_eq!(app.workbench.focused.as_deref(),Some("scene"));
        // Wrap from first dock item to last, then back; no duplicate panels.
        app.ctx.post("open-panel",serde_json::json!({"panel":dock_ids.first().unwrap()}));
        frame(&gui,&mut app,vec![]);
        key(&gui,&mut app,Key::ArrowLeft,mods);
        assert_eq!(app.workbench.focused.as_ref(),dock_ids.last());
        key(&gui,&mut app,Key::ArrowRight,mods);
        assert_eq!(app.workbench.focused.as_ref(),dock_ids.first());
        assert_eq!(app.workbench.layout.panel_ids(),dock_ids);
        assert_eq!(app.ctx.scene,scene);
        assert_eq!(app.ctx.selection.current(),&selection);
        assert_eq!(app.ctx.history.version(),revision);
        assert!(app.ctx.history.is_dirty());
        let store=bind_store();
        use crate::application::ports::SettingsStore;
        assert_eq!(store.load(SettingsScope::Preferences).unwrap()["ui_scale"],"100%");
        store.save(SettingsScope::Preferences,&serde_json::json!({"ui_scale":"broken","scene":{"grid_visible":false}})).unwrap();
        app.ctx.load_settings();
        assert_eq!(app.ctx.setting("ui_scale"),serde_json::json!("100%"));
        assert!(!app.ctx.profile.scene.grid_visible);
    }

    #[test]
    fn workspace_focus_and_presets_preserve_dirty_document_and_custom_docks() {
        let fixture=LayoutSaveFixture::new();
        let gui=egui::Context::default();
        let mut app=EditorApp::new(&gui,Some(fixture.root().join("unused.png")),None,None,
            LaunchOptions {project:Some(fixture.root().to_owned()),initial_scene:Some(SCENE_URL.into()),..Default::default()});
        app.ctx.execute(Box::new(SetNodeField::new(NodeId(4),NodeField::Name("Dirty Left".into()))));
        app.ctx.selection.select_node(NodeId(4));
        app.ctx.post("open-panel",serde_json::json!({"panel":"layout-import"}));
        frame(&gui,&mut app,vec![]);
        let custom=app.workbench.to_json();
        let original_focus=app.workbench.focused.clone();
        let selection=app.ctx.selection.current().clone();
        let scene=app.ctx.scene.clone();
        let revision=app.ctx.history.version();
        let keys=Modifiers {ctrl:true,shift:true,..Modifiers::NONE};
        frame(&gui,&mut app,vec![Event::Key { key:Key::F,physical_key:None,pressed:true,repeat:false,modifiers:keys }]);
        assert!(app.workbench.scene_focused());
        frame(&gui,&mut app,vec![Event::Key { key:Key::F,physical_key:None,pressed:true,repeat:true,modifiers:keys }]);
        assert!(app.workbench.scene_focused(),"held shortcut must not toggle again");
        assert_eq!(app.workbench.to_json(),custom);
        frame(&gui,&mut app,vec![Event::Key { key:Key::F,physical_key:None,pressed:false,repeat:false,modifiers:keys }]);
        key(&gui,&mut app,Key::F,keys);
        assert!(!app.workbench.scene_focused());
        assert_eq!(app.workbench.focused,original_focus);
        assert_eq!(app.workbench.to_json(),custom);
        app.ctx.post("workspace-game",serde_json::json!({}));
        frame(&gui,&mut app,vec![]);
        assert_eq!(app.workbench.focused.as_deref(),Some("game"));
        assert!(!app.workbench.is_open("layout-import"));
        let saved=app.workbench.to_json();
        let mut reopened=Workbench::new(loader::load_layout());
        reopened.restore(&saved);
        assert_eq!(reopened.to_json(),saved);
        assert_eq!(reopened.focused.as_deref(),Some("game"));
        app.ctx.ui_requests.push(crate::application::UiRequest::RestoreCustomWorkspace);
        reopened.handle_requests(&mut app.ctx,&app.reg);
        assert_eq!(reopened.to_json(),custom);
        app.ctx.post("workspace-scene",serde_json::json!({}));
        frame(&gui,&mut app,vec![]);
        assert_eq!(app.workbench.focused.as_deref(),Some("scene"));
        app.ctx.post("workspace-restore",serde_json::json!({}));
        frame(&gui,&mut app,vec![]);
        assert_eq!(app.workbench.to_json(),custom);
        key(&gui,&mut app,Key::F,keys);
        app.ctx.post("open-panel",serde_json::json!({"panel":"inspector"}));
        frame(&gui,&mut app,vec![]);
        assert!(!app.workbench.scene_focused());
        assert_eq!(app.workbench.focused.as_deref(),Some("inspector"));
        assert_eq!(app.ctx.scene,scene);
        assert_eq!(app.ctx.selection.current(),&selection);
        assert_eq!(app.ctx.history.version(),revision);
        assert!(app.ctx.history.is_dirty());
        app.ctx.post("workspace-game",serde_json::json!({}));
        app.ctx.post("reset-layout",serde_json::json!({}));
        frame(&gui,&mut app,vec![]);
        assert_eq!(app.workbench.layout,loader::load_layout());
        assert!(app.workbench.to_json().get("custom").is_none());
        let old=serde_json::json!({"layout":loader::load_layout(),"floating":["layout-import"]});
        reopened.restore(&old);
        assert!(reopened.is_open("layout-import"));
        assert!(!reopened.scene_focused());
    }

    #[test]
    fn creation_palettes_are_explicit_and_batch_components_undo_together() {
        let fixture=LayoutSaveFixture::new();
        let gui=egui::Context::default();
        let mut app=EditorApp::new(&gui,Some(fixture.root().join("unused.png")),None,None,
            LaunchOptions {project:Some(fixture.root().to_owned()),initial_scene:Some(SCENE_URL.into()),..Default::default()});
        let original=app.ctx.scene.len();
        let ctrl_shift=Modifiers {ctrl:true,shift:true,..Modifiers::NONE};
        let mut ids=Vec::new();
        for _ in 0..2 {
            app.ctx.selection.clear();
            frame(&gui,&mut app,vec![]);
            key(&gui,&mut app,Key::N,ctrl_shift);
            assert!(app.palette.is_open());
            frame(&gui,&mut app,vec![]);frame(&gui,&mut app,vec![]);
            frame(&gui,&mut app,vec![Event::Text("empty node".into())]);
            assert_eq!(app.ctx.scene.len(),original+ids.len());
            key(&gui,&mut app,Key::Enter,Modifiers::NONE);
            assert!(!app.palette.is_open());
            ids.push(app.ctx.selection.nodes()[0]);
            assert_eq!(app.ctx.scene.len(),original+ids.len());
        }
        app.ctx.selection.set(Selection::Nodes(ids.clone()));
        let before=app.ctx.scene.clone();
        frame(&gui,&mut app,vec![]);
        key(&gui,&mut app,Key::A,ctrl_shift);
        frame(&gui,&mut app,vec![]);frame(&gui,&mut app,vec![]);
        frame(&gui,&mut app,vec![Event::Text("cc.Sprite".into())]);
        assert_eq!(app.ctx.scene,before);
        key(&gui,&mut app,Key::Enter,Modifiers::NONE);
        assert!(!app.palette.is_open());
        for id in &ids {
            let node=app.ctx.scene.node(*id).unwrap();
            assert!(node.component("cc.Sprite").is_some());
            assert!(node.component("cc.UITransform").is_some());
        }
        assert_eq!(app.ctx.history.len(),3);
        app.ctx.undo();
        for id in &ids {assert!(app.ctx.scene.node(*id).unwrap().components.is_empty());}
        app.ctx.redo();
        let after=app.ctx.scene.clone();
        let version=app.ctx.history.version();
        frame(&gui,&mut app,vec![]);
        key(&gui,&mut app,Key::A,ctrl_shift);
        frame(&gui,&mut app,vec![]);frame(&gui,&mut app,vec![]);
        frame(&gui,&mut app,vec![Event::Text("cc.Sprite".into())]);
        key(&gui,&mut app,Key::Enter,Modifiers::NONE);
        assert!(app.palette.is_open(),"duplicate component must be disabled");
        key(&gui,&mut app,Key::Escape,Modifiers::NONE);
        assert_eq!(app.ctx.scene,after);
        assert_eq!(app.ctx.history.version(),version);
    }

}
