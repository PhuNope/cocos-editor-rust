//! Native export of the current authored layout, separate from import preview.
use crate::application::layout_import::export_layout;
use crate::extension::api::{Panel, PanelEnv};
use crate::infrastructure::layout_file::write_layout_file;
use egui::{RichText, Ui};
use std::path::Path;

#[derive(Default)]
pub struct LayoutExportPanel {
    file_path: String,
    status: Option<Result<String, String>>,
}

impl Panel for LayoutExportPanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        ui.heading("Export current authored layout (JSON v1)");
        ui.label(env.ctx.scene_url.as_deref().unwrap_or("Unsaved scene"));
        ui.label("All eligible mesh owners, including off-camera owners. Pending import previews are excluded.");
        ui.label("Choose a new .json file. Existing files and the scene are not overwritten.");
        if ui.add(egui::TextEdit::singleline(&mut self.file_path)
            .hint_text("Absolute destination JSON path")
            .desired_width(f32::INFINITY)).changed() {
            self.status = None;
        }
        #[cfg(windows)]
        if ui.button("Choose destination...").clicked() {
            match crate::infrastructure::layout_file::choose_layout_export_file() {
                Ok(Some(path)) => {
                    match path.to_str() {
                        Some(path) => { self.file_path = path.to_owned(); self.status = None; }
                        None => self.status = Some(Err("Destination path is not valid Unicode".into())),
                    }
                }
                Ok(None) => {},
                Err(error) => self.status = Some(Err(error)),
            }
            ui.ctx().request_repaint();
        }
        if ui.add_enabled(!self.file_path.trim().is_empty(), egui::Button::new("Export JSON")).clicked() {
            let path = Path::new(self.file_path.trim());
            // Evaluate the current scene at the explicit click, not when the panel
            // first opened or the path was chosen.
            self.status = Some(export_layout(env.ctx)
                .and_then(|json| write_layout_file(path, &json))
                .map(|()| format!("Exported {}. Import this file in the viewer.", path.display())));
            ui.ctx().request_repaint();
        }
        match &self.status {
            Some(Ok(status)) => { ui.label(RichText::new(status)); }
            Some(Err(error)) => { ui.colored_label(egui::Color32::LIGHT_RED, error); }
            None => {},
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::{EditorContext, layout_import::LayoutImportPlan, profile::EditorProfile};
    use crate::domain::NodeId;
    use crate::extension::registry::Registries;
    use crate::infrastructure::fs_repos::{FsAssetRepository, FsSceneRepository, ProjectPaths};
    use egui::{Context, Event, PointerButton, Pos2, RawInput, Rect, vec2};
    use std::{fs, path::PathBuf};

    fn frame(gui: &Context, panel: &mut LayoutExportPanel, env: &mut PanelEnv, events: Vec<Event>) -> egui::FullOutput {
        let mut out = gui.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900., 500.))), events, ..Default::default() }, |ui| panel.ui(ui, env));
        out.textures_delta.clear();
        out
    }

    fn click_export(gui: &Context, panel: &mut LayoutExportPanel, env: &mut PanelEnv) {
        fn find(shape: &egui::epaint::Shape) -> Option<Pos2> {
            match shape {
                egui::epaint::Shape::Text(t) if t.galley.job.text == "Export JSON" => Some(t.pos + t.galley.size() * 0.5),
                egui::epaint::Shape::Vec(items) => items.iter().find_map(find),
                _ => None,
            }
        }
        let out = frame(gui, panel, env, vec![]);
        let pos = out.shapes.iter().find_map(|s| find(&s.shape)).expect("Export JSON button visible");
        frame(gui, panel, env, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(gui, panel, env, vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() }]);
        }
    }

    #[test]
    fn layout_export_panel_writes_current_scene_without_applying_pending_preview() {
        let paths = ProjectPaths { root: PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("sample-project") };
        let mut ctx = EditorContext::new(EditorProfile::default(), Box::new(FsSceneRepository { paths: paths.clone() }),
            Box::new(FsAssetRepository { paths, types: Default::default(), max_entries: 0 }));
        ctx.open_scene("db://assets/scenes/runtime-shared-mesh.scene");
        ctx.selection.select_node(NodeId(6));
        let selection = ctx.selection.nodes().to_vec();
        let before = ctx.scene.clone();
        let fixture = include_str!("../../../tests/fixtures/viewer-layout-v1.json");
        ctx.prepare_layout_import_preview(fixture).unwrap();
        let dir = std::env::temp_dir().join(format!("cocos-layout-export-panel-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        struct Cleanup(PathBuf);
        impl Drop for Cleanup { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }
        let _cleanup = Cleanup(dir.clone());
        let mut panel = LayoutExportPanel::default();
        let gui = Context::default();
        let reg = Registries::default();
        let first = dir.join("before.json");
        panel.file_path = first.to_string_lossy().into_owned();
        click_export(&gui, &mut panel, &mut PanelEnv { ctx: &mut ctx, reg: &reg, focused: true });
        assert!(matches!(panel.status, Some(Ok(_))), "{:?}", panel.status);
        let original_file = fs::read_to_string(&first).unwrap();
        assert!(LayoutImportPlan::prepare(&ctx, &original_file).unwrap().changes().is_empty());
        assert!(ctx.layout_import_preview().unwrap().is_current(&ctx));
        assert_eq!(ctx.scene, before);
        assert!(ctx.history.is_empty());
        assert_eq!(ctx.selection.nodes(), selection.as_slice());
        ctx.apply_layout_import_preview().unwrap();
        let after = ctx.scene.clone();
        let version = ctx.history.version();
        // Existing file is never overwritten, even if the live scene changed.
        click_export(&gui, &mut panel, &mut PanelEnv { ctx: &mut ctx, reg: &reg, focused: true });
        assert!(matches!(panel.status, Some(Err(_))));
        assert_eq!(fs::read_to_string(&first).unwrap(), original_file);
        let second = dir.join("after.json");
        panel.file_path = second.to_string_lossy().into_owned();
        click_export(&gui, &mut panel, &mut PanelEnv { ctx: &mut ctx, reg: &reg, focused: true });
        assert!(matches!(panel.status, Some(Ok(_))), "{:?}", panel.status);
        assert_eq!(fs::read_to_string(second).unwrap(), export_layout(&ctx).unwrap());
        assert_eq!(ctx.scene, after);
        assert_eq!(ctx.history.version(), version);
        assert!(ctx.history.is_dirty());
        ctx.playing = true;
        let blocked = dir.join("blocked.json");
        panel.file_path = blocked.to_string_lossy().into_owned();
        click_export(&gui, &mut panel, &mut PanelEnv { ctx: &mut ctx, reg: &reg, focused: true });
        assert!(matches!(panel.status, Some(Err(_))));
        assert!(!blocked.exists());
    }
}
