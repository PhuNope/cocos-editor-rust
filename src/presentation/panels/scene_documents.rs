//! Scene workspace entry point for GD2a.1. Native scene tabs follow in GD2b.
use crate::extension::api::{Panel, PanelEnv};
use egui::Ui;
use serde_json::json;

#[derive(Default)]
pub struct SceneDocumentsPanel { search: String }

impl Panel for SceneDocumentsPanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        ui.heading("Scene Documents");
        ui.label("Each scene keeps its own Undo, selection and camera. Save writes only the active scene.");
        let reason=env.ctx.scene_document_switch_reason();
        if let Some(reason)=reason {ui.label(egui::RichText::new(reason).weak());}
        let rows=env.ctx.scene_document_info();
        ui.add_enabled_ui(reason.is_none(), |ui| {
            ui.horizontal(|ui| {
                if ui.add_enabled(env.ctx.history.is_dirty(), egui::Button::new("Save Active")).clicked() {
                    env.ctx.post("save-scene", json!({}));
                }
            });
            egui::ScrollArea::vertical().id_salt("open-scene-documents").max_height(160.).show(ui, |ui| {
                for row in &rows {
                    ui.horizontal(|ui| {
                        let title=row.url.as_deref().map(|u|u.trim_start_matches("db://assets/")).unwrap_or(&row.name);
                        let label=format!("{}{}", title, if row.dirty {" *"} else {""});
                        if ui.selectable_label(row.active, label).on_hover_text(row.url.as_deref().unwrap_or("Untitled")).clicked() && !row.active {
                            env.ctx.post("activate-scene-document",json!({"id":row.id.0}));
                        }
                        if !row.active && ui.add_enabled(!row.dirty,egui::Button::new("Close")).on_hover_text("Close inactive clean scene").clicked() {
                            env.ctx.post("close-scene-document",json!({"id":row.id.0}));
                        }
                    });
                }
            });
            ui.separator();
            ui.label("Open another scene (keeps the active one in memory)");
            ui.text_edit_singleline(&mut self.search);
            let query=self.search.to_lowercase();
            let mut urls:Vec<_>=env.ctx.assets.iter().filter(|a|!a.is_dir && a.asset_type=="scene"
                && a.url.to_lowercase().contains(&query)
                && !rows.iter().any(|d|d.url.as_deref()==Some(a.url.as_str())))
                .map(|a|a.url.clone()).collect();
            urls.sort();
            egui::ScrollArea::vertical().id_salt("scene-document-assets").max_height(220.).show(ui, |ui| {
                for url in urls.into_iter().take(100) {
                    if ui.button(url.trim_start_matches("db://assets/")).on_hover_text(&url).clicked() {
                        env.ctx.post("open-scene-document",json!({"url":url}));
                    }
                }
            });
        });
        ui.label(egui::RichText::new("Dirty inactive scenes must be activated and saved or undone before closing.").small().weak());
    }
}
