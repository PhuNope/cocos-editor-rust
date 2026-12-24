//! Native layout import panel. Paste the viewer's JSON, preview, then apply.
//! The application owns validation and the one-step scene command.
use egui::{RichText, Ui};
use crate::application::layout_import::LayoutImportPlan;
use crate::domain::Vec3;
use crate::extension::api::{Panel, PanelEnv};

#[derive(Default)]
pub struct LayoutImportPanel {
    text: String,
    plan: Option<LayoutImportPlan>,
    status: String,
}

fn coordinates(v: Vec3) -> String {
    format!("({:.3}, {:.3}, {:.3})", v.x, v.y, v.z)
}

impl Panel for LayoutImportPanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        ui.heading("Import Viewer Layout (JSON v1)");
        ui.label("Open the original saved scene. Paste the exported JSON, preview the changes, then Apply.");
        ui.label(env.ctx.scene_url.as_deref().unwrap_or("Unsaved scene"));
        ui.label("World XY only · Z, rotation, mesh and material stay unchanged · Save Scene is separate.");
        let response = ui.add(egui::TextEdit::multiline(&mut self.text)
            .desired_rows(8).desired_width(f32::INFINITY).code_editor()
            .hint_text("Paste cocos-rust-layout JSON here"));
        if response.changed() {
            self.plan = None;
            self.status.clear();
        }
        ui.horizontal(|ui| {
            if ui.add_enabled(!self.text.trim().is_empty(), egui::Button::new("Preview")).clicked() {
                self.plan = None;
                match LayoutImportPlan::prepare(env.ctx, &self.text) {
                    Ok(plan) => {
                        self.status = format!("{} owner(s) validated, {} changed", plan.owner_count(), plan.changes().len());
                        self.plan = Some(plan);
                    }
                    Err(error) => self.status = error,
                }
            }
            if ui.button("Cancel preview").clicked() {
                self.plan = None;
                self.status = "Preview discarded. Scene unchanged.".into();
            }
        });
        if let Some(plan) = &self.plan {
            let current = plan.is_current(env.ctx);
            if !current { ui.colored_label(egui::Color32::LIGHT_RED, "Scene changed or editor busy. Preview again."); }
            egui::ScrollArea::vertical().max_height(210.0).show(ui, |ui| {
                egui::Grid::new("viewer-layout-changes").striped(true).show(ui, |ui| {
                    ui.strong("Owner"); ui.strong("Before (X,Y,Z)"); ui.strong("After (X,Y,Z)"); ui.end_row();
                    for row in plan.changes() {
                        ui.label(&row.name); ui.label(coordinates(row.before)); ui.label(coordinates(row.after)); ui.end_row();
                    }
                });
            });
            let changed = !plan.changes().is_empty();
            if ui.add_enabled(current && changed, egui::Button::new("Apply as one Undo step")).clicked() {
                let plan = self.plan.take().expect("preview exists");
                self.status = match plan.apply(env.ctx) {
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
    use crate::application::{EditorContext, profile::EditorProfile};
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

    fn click(gui: &Context, panel: &mut LayoutImportPanel, env: &mut PanelEnv, label: &str) {
        fn find(shape: &egui::epaint::Shape, label: &str) -> Option<Pos2> {
            match shape {
                egui::epaint::Shape::Text(t) if t.galley.job.text == label => Some(t.pos + t.galley.size() * 0.5),
                egui::epaint::Shape::Vec(items) => items.iter().find_map(|s| find(s, label)),
                _ => None,
            }
        }
        let view = frame(gui, panel, env, vec![]);
        let pos = view.shapes.iter().find_map(|s| find(&s.shape, label)).expect("button label");
        frame(gui, panel, env, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(gui, panel, env, vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() }]);
        }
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
        assert!(panel.plan.is_some());
        assert_eq!(env.ctx.scene, original);
        assert!(env.ctx.history.is_empty());
        click(&gui, &mut panel, &mut env, "Cancel preview");
        assert!(panel.plan.is_none());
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
