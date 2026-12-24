//! Native layout import panel. Read or paste viewer JSON, preview, then apply.
//! The application owns validation and the one-step scene command.
use egui::{RichText, Ui};
use crate::domain::Vec3;
use crate::application::{EditorContext, UiRequest};
use crate::infrastructure::layout_file::read_layout_file;
use std::path::{Path, PathBuf};
use crate::extension::api::{Panel, PanelEnv};

#[derive(Default)]
pub struct LayoutImportPanel {
    text: String,
    file_path: String,
    source_name: Option<String>,
    had_preview: bool,
    status: String,
}

fn coordinates(v: Vec3) -> String {
    format!("({:.3}, {:.3}, {:.3})", v.x, v.y, v.z)
}

impl LayoutImportPanel {
    fn preview(&mut self, ctx: &mut EditorContext) {
        self.had_preview = false;
        match ctx.prepare_layout_import_preview(&self.text) {
            Ok((owners, changed)) => {
                self.status = format!("{owners} owner(s) validated, {changed} changed");
                self.had_preview = true;
            }
            Err(error) => self.status = error,
        }
    }

    fn reject_file(&mut self, ctx: &mut EditorContext, error: String) {
        ctx.discard_layout_import_preview();
        self.had_preview = false;
        self.text.clear();
        self.source_name = None;
        self.status = error;
    }

    fn load_file(&mut self, ctx: &mut EditorContext, path: PathBuf) {
        self.file_path = path.to_string_lossy().into_owned();
        match read_layout_file(&path) {
            Ok(text) => {
                self.text = text;
                self.source_name = path.file_name().map(|name| name.to_string_lossy().into_owned());
                self.preview(ctx);
            }
            Err(error) => self.reject_file(ctx, error),
        }
    }
}

impl Panel for LayoutImportPanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        env.ctx.refresh_layout_import_preview();
        if self.had_preview && env.ctx.layout_import_preview().is_none() {
            self.had_preview = false;
            self.status = "Preview discarded. Preview again.".into();
        }
        ui.heading("Import Viewer Layout (JSON v1)");
        ui.label("Open the original saved scene. Load or paste the exported JSON, preview, then Apply.");
        ui.label(env.ctx.scene_url.as_deref().unwrap_or("Unsaved scene"));
        ui.label("World XY only · Z, rotation, mesh and material stay unchanged · Save Scene is separate.");
        ui.horizontal(|ui| {
            #[cfg(windows)]
            if ui.button("Browse JSON...").clicked() {
                ui.ctx().request_repaint();
                match crate::infrastructure::layout_file::choose_layout_file() {
                    Ok(Some(path)) => self.load_file(env.ctx, path),
                    Ok(None) => {}, // User cancelled: keep existing preview and text.
                    Err(error) => self.reject_file(env.ctx, error),
                }
            }
            ui.add(egui::TextEdit::singleline(&mut self.file_path).hint_text("Absolute JSON file path").desired_width((ui.available_width() - 90.0).max(60.0)));
            if ui.add_enabled(!self.file_path.trim().is_empty(), egui::Button::new("Load JSON")).clicked() {
                let path = Path::new(self.file_path.trim()).to_path_buf();
                self.load_file(env.ctx, path);
                ui.ctx().request_repaint();
            }
        });

        let zone = ui.add_sized([ui.available_width(), 36.0],
            egui::Button::new("Drop one layout JSON here").sense(egui::Sense::hover()));
        let over_zone = ui.rect_contains_pointer(zone.rect);
        // Native integrations may omit pointer coordinates on OS file drop.
        // Accept that case only in the focused, visible import panel.
        let no_pointer = ui.input(|i| i.pointer.interact_pos().is_none());
        if over_zone || (no_pointer && env.focused) {
            let dropped = ui.input_mut(|input| std::mem::take(&mut input.raw.dropped_files));
            if !dropped.is_empty() { ui.ctx().request_repaint(); }
            match dropped.as_slice() {
                [] => {},
                [file] => self.load_file(env.ctx, file.path().to_path_buf()),
                _ => self.reject_file(env.ctx, "Drop exactly one .json layout file".into()),
            }
        }
        if let Some(name) = &self.source_name {
            ui.label(format!("Loaded file: {name}"));
        }

        // Pretty-printed exports can contain hundreds of lines. Keep the editor
        // bounded so the preview/Apply controls are not pushed off the panel.
        let response = egui::ScrollArea::vertical().id_salt("viewer-layout-json")
            .max_height(118.0).auto_shrink([false, true]).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut self.text)
                    .desired_rows(5).desired_width(f32::INFINITY).code_editor()
                    .hint_text("Paste cocos-rust-layout JSON here"))
            }).inner;
        if response.changed() {
            ui.ctx().request_repaint();
            env.ctx.discard_layout_import_preview();
            self.had_preview = false;
            self.source_name = None;
            self.status.clear();
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(!self.text.trim().is_empty(), egui::Button::new("Preview")).clicked() {
                self.preview(env.ctx);
                ui.ctx().request_repaint();
            }
            if ui.button("Cancel preview").clicked() {
                env.ctx.discard_layout_import_preview();
                self.had_preview = false;
                self.status = "Preview discarded. Scene unchanged.".into();
                ui.ctx().request_repaint();
            }
        });
        if let Some(plan) = env.ctx.layout_import_preview() {
            let current = plan.is_current(env.ctx);
            if !current { ui.colored_label(egui::Color32::LIGHT_RED, "Scene changed or editor busy. Preview again."); }
            egui::ScrollArea::vertical().id_salt("viewer-layout-rows").max_height(116.0).show(ui, |ui| {
                egui::Grid::new("viewer-layout-changes").striped(true).show(ui, |ui| {
                    ui.strong("Owner"); ui.strong("Before (X,Y,Z)"); ui.strong("After (X,Y,Z)"); ui.end_row();
                    for row in plan.changes() {
                        ui.label(&row.name); ui.label(coordinates(row.before)); ui.label(coordinates(row.after)); ui.end_row();
                    }
                });
            });
            let changed = !plan.changes().is_empty();
            let (frame, apply) = ui.horizontal(|ui| {
                let frame = ui.add_enabled(current && changed, egui::Button::new("Frame Preview")).clicked();
                let apply = ui.add_enabled(current && changed, egui::Button::new("Apply as one Undo step")).clicked();
                (frame, apply)
            }).inner;
            if frame {
                env.ctx.ui_requests.push(UiRequest::OpenPanel("scene".into()));
                env.ctx.ui_requests.push(UiRequest::FrameLayoutImportPreview);
                ui.ctx().request_repaint();
            }
            if apply {
                ui.ctx().request_repaint();
                self.had_preview = false;
                self.status = match env.ctx.apply_layout_import_preview() {
                    Ok(n) => format!("Applied {n} owners. Undo restores the previous positions. Save Scene when ready."),
                    Err(error) => error,
                };
            }
        }
        if !self.status.is_empty() { ui.label(RichText::new(&self.status)); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::profile::EditorProfile;
    use crate::domain::NodeId;
    use crate::extension::registry::Registries;
    use crate::infrastructure::fs_repos::{FsAssetRepository, FsSceneRepository, ProjectPaths};
    use egui::{Context, Event, PointerButton, Pos2, RawInput, Rect, vec2};
    use std::path::PathBuf;

    fn frame(gui: &Context, panel: &mut LayoutImportPanel, env: &mut PanelEnv, events: Vec<Event>) -> egui::FullOutput {
        let mut out = gui.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900., 700.))), events, ..Default::default() },
            |ui| panel.ui(ui, env));
        out.textures_delta.clear(); // headless UI test intentionally does not paint textures
        out
    }

    fn label_pos(gui: &Context, panel: &mut LayoutImportPanel, env: &mut PanelEnv, label: &str) -> Pos2 {
        fn find(shape: &egui::epaint::Shape, label: &str) -> Option<Pos2> {
            match shape {
                egui::epaint::Shape::Text(t) if t.galley.job.text == label => Some(t.pos + t.galley.size() * 0.5),
                egui::epaint::Shape::Vec(items) => items.iter().find_map(|s| find(s, label)),
                _ => None,
            }
        }
        let view = frame(gui, panel, env, vec![]);
        view.shapes.iter().find_map(|s| find(&s.shape, label)).unwrap_or_else(|| panic!("missing visible target {label}"))
    }

    #[derive(Debug)]
    struct TestDroppedFile(PathBuf);
    impl egui::DroppedFile for TestDroppedFile {
        fn path(&self) -> &std::path::Path { &self.0 }
        fn bytes(&self) -> Result<Vec<u8>, String> { panic!("must use bounded native file reader") }
    }

    fn drop_files(gui: &Context, panel: &mut LayoutImportPanel, env: &mut PanelEnv, pos: Pos2, paths: Vec<PathBuf>) {
        let mut out = gui.run_ui(RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900., 700.))),
            events: vec![Event::PointerMoved(pos)],
            dropped_files: paths.into_iter().map(|path| std::sync::Arc::new(TestDroppedFile(path)) as egui::DroppedFileHandle).collect(),
            ..Default::default()
        }, |ui| panel.ui(ui, env));
        out.textures_delta.clear();
    }

    #[test]
    fn layout_import_panel_drop_file_previews_then_applies_one_command() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let paths = ProjectPaths { root: root.join("sample-project") };
        let mut ctx = EditorContext::new(EditorProfile::default(), Box::new(FsSceneRepository { paths: paths.clone() }),
            Box::new(FsAssetRepository { paths, types: Default::default(), max_entries: 0 }));
        ctx.open_scene("db://assets/scenes/runtime-shared-mesh.scene");
        let original = ctx.scene.clone();
        let mut panel = LayoutImportPanel::default();
        let gui = Context::default();
        let reg = Registries::default();
        let mut env = PanelEnv { ctx: &mut ctx, reg: &reg, focused: true };
        let fixture = root.join("tests/fixtures/viewer-layout-v1.json");
        let target = label_pos(&gui, &mut panel, &mut env, "Drop one layout JSON here");
        drop_files(&gui, &mut panel, &mut env, Pos2::new(898., 698.), vec![fixture.clone()]);
        assert!(env.ctx.layout_import_preview().is_none(), "outside drop must not load");
        drop_files(&gui, &mut panel, &mut env, target, vec![fixture.clone()]);
        assert!(env.ctx.layout_import_preview().is_some(), "valid file should preflight immediately");
        assert_eq!(env.ctx.scene, original);
        assert!(env.ctx.history.is_empty());
        // Multiple files must not leave the old plan actionable.
        drop_files(&gui, &mut panel, &mut env, target, vec![fixture.clone(), fixture.clone()]);
        assert!(env.ctx.layout_import_preview().is_none());
        assert!(env.ctx.history.is_empty());
        // Path field and real Load button re-run the same preflight.
        panel.file_path = fixture.to_string_lossy().into_owned();
        click(&gui, &mut panel, &mut env, "Load JSON");
        assert!(env.ctx.layout_import_preview().is_some());
        assert_eq!(panel.source_name.as_deref(), Some("viewer-layout-v1.json"));
        // A missing replacement cannot accidentally apply the preceding plan.
        panel.file_path = root.join("missing-layout.json").to_string_lossy().into_owned();
        click(&gui, &mut panel, &mut env, "Load JSON");
        assert!(env.ctx.layout_import_preview().is_none());
        assert!(panel.text.is_empty());
        assert!(env.ctx.history.is_empty());
        drop_files(&gui, &mut panel, &mut env, target, vec![fixture]);
        assert!(env.ctx.layout_import_preview().is_some());
        click(&gui, &mut panel, &mut env, "Apply as one Undo step");
        assert_eq!(env.ctx.history.len(), 1);
        assert_eq!(env.ctx.scene.node(NodeId(4)).unwrap().position.x, -9.25);
        env.ctx.undo();
        assert_eq!(env.ctx.scene, original);
    }

    fn click(gui: &Context, panel: &mut LayoutImportPanel, env: &mut PanelEnv, label: &str) {
        let pos = label_pos(gui, panel, env, label);
        frame(gui, panel, env, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(gui, panel, env, vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() }]);
        }
    }

    fn scene_preview_labels(ctx: &mut EditorContext, reg: &Registries, scene: &mut super::super::scene::ScenePanel, gui: &Context) -> Vec<String> {
        fn collect(shape: &egui::epaint::Shape, labels: &mut Vec<String>) {
            match shape {
                egui::epaint::Shape::Text(t) => labels.push(t.galley.job.text.clone()),
                egui::epaint::Shape::Vec(items) => for item in items { collect(item, labels); },
                _ => {},
            }
        }
        let mut output = gui.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 700.))), ..Default::default() },
            |ui| scene.ui(ui, &mut PanelEnv { ctx, reg, focused: true }));
        output.textures_delta.clear();
        let mut labels = Vec::new();
        for clipped in &output.shapes { collect(&clipped.shape, &mut labels); }
        labels
    }

    #[test]
    fn layout_import_scene_ghost_is_read_only_and_clears_on_cancel_apply_and_stale() {
        let paths = ProjectPaths { root: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("sample-project") };
        let mut ctx = EditorContext::new(EditorProfile::default(), Box::new(FsSceneRepository { paths: paths.clone() }),
            Box::new(FsAssetRepository { paths, types: Default::default(), max_entries: 0 }));
        ctx.open_scene("db://assets/scenes/runtime-shared-mesh.scene");
        let original = ctx.scene.clone();
        ctx.selection.select_node(NodeId(4));
        let selected = ctx.selection.nodes().to_vec();
        let mut panel = LayoutImportPanel::default();
        panel.text = include_str!("../../../tests/fixtures/viewer-layout-v1.json").to_owned();
        let gui = Context::default();
        let scene_gui = Context::default();
        let reg = Registries::default();
        let mut scene = super::super::scene::ScenePanel::default();
        let visible = |labels: Vec<String>| labels.iter().any(|label| label.starts_with("Layout preview:"));
        assert!(!visible(scene_preview_labels(&mut ctx, &reg, &mut scene, &scene_gui)));
        click(&gui, &mut panel, &mut PanelEnv { ctx: &mut ctx, reg: &reg, focused: true }, "Preview");
        assert!(visible(scene_preview_labels(&mut ctx, &reg, &mut scene, &scene_gui)), "Scene View must render imported positions after Preview");
        assert_eq!(ctx.scene, original);
        assert!(ctx.history.is_empty());
        assert_eq!(ctx.selection.nodes(), selected.as_slice());
        click(&gui, &mut panel, &mut PanelEnv { ctx: &mut ctx, reg: &reg, focused: true }, "Frame Preview");
        let labels = scene_preview_labels(&mut ctx, &reg, &mut scene, &scene_gui);
        for expected in ["Left (import)", "Center (import)", "Right (import)"] {
            assert!(labels.iter().any(|label| label == expected), "Frame Preview must show {expected}");
        }
        assert_eq!(ctx.scene, original);
        assert!(ctx.history.is_empty());
        assert_eq!(ctx.selection.nodes(), selected.as_slice());
        click(&gui, &mut panel, &mut PanelEnv { ctx: &mut ctx, reg: &reg, focused: true }, "Cancel preview");
        assert!(!visible(scene_preview_labels(&mut ctx, &reg, &mut scene, &scene_gui)));
        click(&gui, &mut panel, &mut PanelEnv { ctx: &mut ctx, reg: &reg, focused: true }, "Preview");
        click(&gui, &mut panel, &mut PanelEnv { ctx: &mut ctx, reg: &reg, focused: true }, "Apply as one Undo step");
        assert!(!visible(scene_preview_labels(&mut ctx, &reg, &mut scene, &scene_gui)));
        assert_eq!(ctx.history.len(), 1);
        ctx.undo();
        assert_eq!(ctx.scene, original);
        click(&gui, &mut panel, &mut PanelEnv { ctx: &mut ctx, reg: &reg, focused: true }, "Preview");
        ctx.playing = true;
        assert!(!visible(scene_preview_labels(&mut ctx, &reg, &mut scene, &scene_gui)));
        ctx.playing = false;
        assert!(!visible(scene_preview_labels(&mut ctx, &reg, &mut scene, &scene_gui)), "invalidated preview must not reappear");
        assert_eq!(ctx.scene, original);
        click(&gui, &mut panel, &mut PanelEnv { ctx: &mut ctx, reg: &reg, focused: true }, "Preview");
        let mut workbench = crate::presentation::workbench::Workbench::new(crate::extension::model::LayoutNode {
            panels: vec!["scene".into(), "layout-import".into()], active: 0, ..Default::default()
        });
        workbench.handle_requests(&mut ctx, &reg);
        assert!(ctx.layout_import_preview().is_some(), "switching tabs does not close the importer");
        ctx.ui_requests.push(UiRequest::ClosePanel("layout-import".into()));
        workbench.handle_requests(&mut ctx, &reg);
        assert!(ctx.layout_import_preview().is_none(), "closing the importer discards its pending plan");
        assert!(!visible(scene_preview_labels(&mut ctx, &reg, &mut scene, &scene_gui)));
        assert_eq!(ctx.scene, original);
    }

    #[test]
    fn layout_import_panel_preview_cancel_and_apply_use_native_history() {
        let paths = ProjectPaths { root: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("sample-project") };
        let mut ctx = EditorContext::new(EditorProfile::default(), Box::new(FsSceneRepository { paths: paths.clone() }),
            Box::new(FsAssetRepository { paths, types: Default::default(), max_entries: 0 }));
        ctx.open_scene("db://assets/scenes/runtime-shared-mesh.scene");
        let original = ctx.scene.clone();
        let mut panel = LayoutImportPanel::default();
        panel.text = serde_json::json!({
            "format":"cocos-rust-layout","version":1,"space":"world",
            "scene":{"uuid":"5e747522-2bfb-b29f-7c7b-68e0816f4e78","name":"Shared Crystals"},
            "nodes":[
                {"uuid":"5e747022-2bfb-aa20-817b-70bf816f56f7","name":"Left","position":{"x":-9,"y":0,"z":0}},
                {"uuid":"5e747222-2bfb-ad86-837b-73e5816f5a5d","name":"Center","position":{"x":0,"y":2,"z":0}},
                {"uuid":"5e747c22-2bfb-be84-757b-5ddb816f4293","name":"Right","position":{"x":9,"y":0,"z":0}}
            ]
        }).to_string();
        let gui = Context::default();
        let reg = Registries::default();
        let mut env = PanelEnv { ctx: &mut ctx, reg: &reg, focused: true };
        click(&gui, &mut panel, &mut env, "Preview");
        assert!(env.ctx.layout_import_preview().is_some());
        assert_eq!(env.ctx.scene, original);
        assert!(env.ctx.history.is_empty());
        click(&gui, &mut panel, &mut env, "Cancel preview");
        assert!(env.ctx.layout_import_preview().is_none());
        assert_eq!(env.ctx.scene, original);
        click(&gui, &mut panel, &mut env, "Preview");
        click(&gui, &mut panel, &mut env, "Apply as one Undo step");
        assert_eq!(env.ctx.history.len(), 1);
        assert_eq!(env.ctx.scene.node(NodeId(4)).unwrap().position.x, -9.);
        assert_eq!(env.ctx.scene.node(NodeId(6)).unwrap().position.y, 2.);
        env.ctx.undo();
        assert_eq!(env.ctx.scene, original);
    }
}
