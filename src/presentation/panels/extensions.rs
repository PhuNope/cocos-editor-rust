//! Extension Manager: every loaded extension with what it contributed, the message map,
//! and the undo history. Useful when writing custom editors.

use egui::{RichText, Ui};

use crate::extension::api::{Panel, PanelEnv};

#[derive(Default)]
pub struct ExtensionsPanel {
    tab: usize,
}

impl Panel for ExtensionsPanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        ui.horizontal(|ui| {
            for (i, t) in ["Extensions", "Components", "Messages"].iter().enumerate() {
                if ui.selectable_label(self.tab == i, *t).clicked() {
                    self.tab = i;
                }
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match self.tab {
            0 => {
                for e in &env.reg.extensions {
                    let title = format!("{}  {}", e.title, if e.builtin { "(built-in)" } else { "" });
                    egui::CollapsingHeader::new(RichText::new(title).strong()).id_salt(&e.name).show(ui, |ui| {
                        if !e.description.is_empty() {
                            ui.label(&e.description);
                        }
                        ui.label(RichText::new(format!("name: {}   version: {}   author: {}", e.name, e.version, e.author)).weak());
                        ui.label(RichText::new(format!("from: {}", e.origin)).weak().small());
                        ui.label(e.summary.join(", "));
                        egui::CollapsingHeader::new("Contributions").id_salt((&e.name, "c")).show(ui, |ui| {
                            for (k, d) in &e.items {
                                ui.label(format!("{k}: {d}"));
                            }
                        });
                    });
                }
                ui.add_space(6.0);
                ui.label(RichText::new("Add an extension by creating extensions/<name>/package.json and restarting.").weak().small());
            }
            1 => {
                egui::Grid::new("schemas").striped(true).num_columns(4).show(ui, |ui| {
                    for h in ["Id", "Category", "Properties", "From"] {
                        ui.label(RichText::new(h).strong());
                    }
                    ui.end_row();
                    for s in env.ctx.schemas.iter() {
                        ui.label(&s.id);
                        ui.label(&s.category);
                        ui.label(s.properties.len().to_string());
                        ui.label(&s.source);
                        ui.end_row();
                    }
                });
            }
            _ => {
                egui::Grid::new("msgs").striped(true).num_columns(2).show(ui, |ui| {
                    for (m, owners) in env.ctx_router_listing() {
                        ui.label(RichText::new(m).monospace());
                        ui.label(owners.join(", "));
                        ui.end_row();
                    }
                });
            }
        });
    }
}

/// The router lives outside the context; the shell copies its listing into the store.
trait RouterListing {
    fn ctx_router_listing(&self) -> Vec<(String, Vec<String>)>;
}

impl RouterListing for PanelEnv<'_> {
    fn ctx_router_listing(&self) -> Vec<(String, Vec<String>)> {
        self.ctx
            .store
            .get("__messages")
            .and_then(|j| serde_json::from_value::<Vec<(String, Vec<String>)>>(j.clone()).ok())
            .unwrap_or_default()
    }
}

#[derive(Default)]
pub struct HistoryPanel;

impl Panel for HistoryPanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        ui.horizontal(|ui| {
            if ui.add_enabled(env.ctx.history.can_undo(), egui::Button::new("⟲ Undo")).clicked() {
                env.ctx.undo();
            }
            if ui.add_enabled(env.ctx.history.can_redo(), egui::Button::new("⟳ Redo")).clicked() {
                env.ctx.redo();
            }
        });
        ui.separator();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if let Some(r) = env.ctx.history.redo_label() {
                ui.label(RichText::new(format!("next redo: {r}")).weak().italics());
            }
            for (v, l) in env.ctx.history.labels() {
                ui.label(format!("#{v}  {l}"));
            }
            if env.ctx.history.is_empty() {
                ui.label(RichText::new("No changes yet").weak());
            }
        });
    }
}
