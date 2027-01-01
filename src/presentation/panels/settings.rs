//! Settings windows. `SettingsPanel` draws any data-defined page (Preferences, Project
//! Settings, or a page an extension adds); `ShortcutsPanel` rebinds keyboard shortcuts.
//! Changes apply live and are saved when the mouse is released.

use egui::{Color32, RichText, Stroke, Ui};
use serde_json::Value as Json;

use crate::application::EditorContext;
use crate::application::profile::EditorProfile;
use crate::application::settings::{FieldKind, SettingField, SettingsScope};
use crate::extension::api::{Panel, PanelEnv};
use crate::presentation::menus::pretty_shortcut;
use crate::presentation::{shortcuts, theme};

pub struct SettingsPanel {
    page_id: String,
    section: usize,
    search: String,
    dirty: bool,
    defaults: EditorProfile,
}

impl SettingsPanel {
    pub fn new(page_id: &str, defaults: EditorProfile) -> Self {
        Self { page_id: page_id.into(), section: 0, search: String::new(), dirty: false, defaults }
    }
}

impl Panel for SettingsPanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        let Some(page) = env.reg.settings_page(&self.page_id).cloned() else {
            ui.label(format!("No settings page '{}'", self.page_id));
            return;
        };
        if self.page_id=="project-settings"&&ui.button("Feature Build Profiles (FC2)").clicked(){env.ctx.ui_requests.push(crate::application::UiRequest::OpenPanel("feature-build-profiles".into()));}
        let pal = theme::palette(ui);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search settings").desired_width(220.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Reset to defaults").on_hover_text("Every setting on this page").clicked() {
                    env.ctx.reset_settings(page.scope, &self.defaults);
                    theme::install(ui.ctx(), &env.ctx.profile.theme);
                }
            });
        });
        ui.separator();
        let search = self.search.to_lowercase();
        let avail_h = (ui.available_height() - 24.0).clamp(160.0, 520.0);
        ui.horizontal_top(|ui| {
            // Section list (left), like Unity's settings windows.
            if search.is_empty() {
                let col = ui.vertical(|ui| {
                    ui.set_width(150.0);
                    ui.set_height(avail_h);
                    for (i, s) in page.sections.iter().enumerate() {
                        if ui.selectable_label(self.section == i, &s.title).clicked() {
                            self.section = i;
                        }
                    }
                });
                let r = col.response.rect;
                ui.painter().vline(r.right() + 4.0, r.y_range(), Stroke::new(1.0, pal.border));
                ui.add_space(8.0);
            }
            egui::ScrollArea::vertical().max_height(avail_h).auto_shrink([false, false]).show(ui, |ui| ui.vertical(|ui| {
                let sections: Vec<_> = if search.is_empty() {
                    page.sections.get(self.section.min(page.sections.len().saturating_sub(1))).into_iter().collect()
                } else {
                    page.sections.iter().collect()
                };
                for s in sections {
                    let fields: Vec<&SettingField> =
                        s.fields.iter().filter(|f| search.is_empty() || f.label().to_lowercase().contains(&search) || f.key.contains(&search)).collect();
                    if fields.is_empty() {
                        continue;
                    }
                    ui.label(RichText::new(&s.title).strong().size(14.0));
                    ui.add_space(2.0);
                    egui::Grid::new(("settings", &s.title)).num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
                        for f in fields {
                            let l = ui.label(f.label());
                            if let Some(t) = &f.tooltip {
                                l.on_hover_text(t);
                            }
                            if field_ui(ui, env.ctx, f) {
                                self.dirty = true;
                                if f.key.starts_with("theme.") {
                                    theme::install(ui.ctx(), &env.ctx.profile.theme);
                                }
                            }
                            ui.end_row();
                        }
                    });
                    ui.add_space(10.0);
                }
            }));
        });
        ui.label(RichText::new(format!("Saved to {}", env.ctx.settings_location(page.scope))).small().color(pal.text_weak));
        if self.dirty && !ui.input(|i| i.pointer.any_down()) {
            self.dirty = false;
            env.ctx.save_settings(page.scope);
        }
    }
}

/// One field; returns true when it changed.
fn field_ui(ui: &mut Ui, ctx: &mut EditorContext, f: &SettingField) -> bool {
    let cur = ctx.setting(&f.key);
    let new: Option<Json> = match f.kind {
        FieldKind::Bool => {
            let mut b = cur.as_bool().unwrap_or(false);
            ui.checkbox(&mut b, "").changed().then(|| Json::from(b))
        }
        FieldKind::Int | FieldKind::Float => {
            let mut v = cur.as_f64().unwrap_or(0.0);
            let mut d = egui::DragValue::new(&mut v).speed(f.step.unwrap_or(if f.kind == FieldKind::Int { 1.0 } else { 0.01 }));
            if f.min.is_some() || f.max.is_some() {
                d = d.range(f.min.unwrap_or(f64::MIN)..=f.max.unwrap_or(f64::MAX));
            }
            if f.kind == FieldKind::Int {
                d = d.max_decimals(0);
            }
            ui.add(d).changed().then(|| if f.kind == FieldKind::Int { Json::from(v.round() as i64) } else { Json::from(v) })
        }
        FieldKind::String => {
            let mut s = cur.as_str().unwrap_or_default().to_owned();
            ui.add(egui::TextEdit::singleline(&mut s).desired_width(240.0)).changed().then(|| Json::from(s))
        }
        FieldKind::Enum => {
            let s = cur.as_str().unwrap_or_default().to_owned();
            let mut sel = s.clone();
            egui::ComboBox::from_id_salt(&f.key).selected_text(&sel).show_ui(ui, |ui| {
                for o in &f.options {
                    ui.selectable_value(&mut sel, o.clone(), o);
                }
            });
            (sel != s).then(|| Json::from(sel))
        }
        FieldKind::Color => {
            let a: Vec<u8> = cur.as_array().map(|a| a.iter().map(|x| x.as_u64().unwrap_or(0).min(255) as u8).collect()).unwrap_or_default();
            let has_alpha = a.len() >= 4;
            let g = |i: usize| a.get(i).copied().unwrap_or(255);
            let mut c = Color32::from_rgba_unmultiplied(g(0), g(1), g(2), if has_alpha { g(3) } else { 255 });
            let changed = egui::color_picker::color_edit_button_srgba(ui, &mut c, if has_alpha { egui::color_picker::Alpha::OnlyBlend } else { egui::color_picker::Alpha::Opaque }).changed();
            changed.then(|| {
                let [r, g, b, al] = c.to_srgba_unmultiplied();
                if has_alpha { Json::from(vec![r, g, b, al]) } else { Json::from(vec![r, g, b]) }
            })
        }
        FieldKind::StringList => {
            let mut items: Vec<String> = cur.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_default();
            let mut changed = false;
            ui.vertical(|ui| {
                let mut remove = None;
                for (i, it) in items.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        changed |= ui.add(egui::TextEdit::singleline(it).desired_width(180.0)).changed();
                        if ui.small_button("×").on_hover_text("Remove").clicked() {
                            remove = Some(i);
                        }
                    });
                }
                if let Some(i) = remove {
                    items.remove(i);
                    changed = true;
                }
                if ui.small_button("+ Add").clicked() {
                    items.push(format!("Item{}", items.len() + 1));
                    changed = true;
                }
            });
            changed.then(|| Json::from(items))
        }
        FieldKind::LayerList => {
            let mut layers: Vec<(String, i64)> = cur
                .as_array()
                .map(|a| a.iter().map(|l| (l["name"].as_str().unwrap_or_default().to_owned(), l["value"].as_i64().unwrap_or(0))).collect())
                .unwrap_or_default();
            let mut changed = false;
            ui.vertical(|ui| {
                let mut remove = None;
                for (i, (name, value)) in layers.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("bit {:>2}", value.trailing_zeros())).monospace().small());
                        changed |= ui.add(egui::TextEdit::singleline(name).desired_width(160.0)).changed();
                        if ui.small_button("×").on_hover_text("Remove layer").clicked() {
                            remove = Some(i);
                        }
                    });
                }
                if let Some(i) = remove {
                    layers.remove(i);
                    changed = true;
                }
                // User layers use the free bits 0..19 (the engine keeps the upper bits).
                let free = (0..20).map(|b| 1i64 << b).find(|v| !layers.iter().any(|(_, x)| x == v));
                if ui.add_enabled(free.is_some(), egui::Button::new("+ Add layer").small()).clicked()
                    && let Some(v) = free
                {
                    layers.push((format!("Layer{}", v.trailing_zeros()), v));
                    changed = true;
                }
            });
            changed.then(|| Json::from(layers.into_iter().map(|(n, v)| serde_json::json!({ "name": n, "value": v })).collect::<Vec<_>>()))
        }
    };
    match new {
        Some(v) => ctx.set_setting(&f.key, v),
        None => false,
    }
}

// ---- shortcuts ----------------------------------------------------------------------------------

#[derive(Default)]
pub struct ShortcutsPanel {
    search: String,
    recording: Option<String>,
    only_conflicts: bool,
}

impl Panel for ShortcutsPanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        let pal = theme::palette(ui);
        let conflicts = env.ctx.keymap.conflicts();
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search command or key").desired_width(220.0));
            ui.checkbox(&mut self.only_conflicts, format!("Conflicts ({})", conflicts.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Reset all").clicked() {
                    env.ctx.keymap.reset_all();
                    env.ctx.save_settings(SettingsScope::Shortcuts);
                }
            });
        });
        ui.label(RichText::new("Click a shortcut, then press the new keys (Esc cancels). Scope limits a shortcut to some panels.").small().color(pal.text_weak));
        ui.separator();

        // While recording, the editor must not run other shortcuts with these keys.
        env.ctx.store_set("__recording_shortcut", Json::from(self.recording.is_some()));
        if let Some(id) = self.recording.clone() {
            let (esc, chord) = ui.input(|i| (i.key_pressed(egui::Key::Escape) && i.modifiers.is_none(), shortcuts::recorded_chord(i)));
            if esc {
                self.recording = None;
            } else if let Some(c) = chord {
                env.ctx.keymap.set(&id, &c);
                env.ctx.save_settings(SettingsScope::Shortcuts);
                self.recording = None;
            }
        }

        let search = self.search.to_lowercase();
        let bindings = env.ctx.keymap.bindings();
        let label_of = |m: &str, a: &Json| {
            env.reg
                .menus
                .iter()
                .find(|x| x.message == m && (x.args == *a || a.is_null()))
                .map(|x| format!("{}/{}", x.path, x.label))
                .unwrap_or_else(|| if a.is_null() { m.to_owned() } else { format!("{m} {a}") })
        };
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("shortcuts").num_columns(5).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
                for h in ["Command", "Shortcut", "Scope", "From", ""] {
                    ui.label(RichText::new(h).strong());
                }
                ui.end_row();
                let mut changes: Vec<(String, Option<String>)> = Vec::new();
                for (id, b) in &bindings {
                    let label = label_of(&b.message, &b.args);
                    if !search.is_empty() && !label.to_lowercase().contains(&search) && !b.key.contains(&search) && !b.message.contains(&search) {
                        continue;
                    }
                    let clash = conflicts.contains(id);
                    if self.only_conflicts && !clash {
                        continue;
                    }
                    ui.label(RichText::new(&label).color(if clash { pal.warn } else { pal.text }));
                    let recording = self.recording.as_deref() == Some(id.as_str());
                    let text = if recording {
                        "Press keys…".to_owned()
                    } else if b.key.is_empty() {
                        "—".to_owned()
                    } else {
                        pretty_shortcut(&b.key)
                    };
                    let mut btn = egui::Button::new(RichText::new(text).monospace()).min_size(egui::vec2(130.0, 0.0));
                    if recording {
                        btn = btn.fill(pal.selection);
                    }
                    let mut r = ui.add(btn);
                    if clash {
                        let others: Vec<String> =
                            bindings.iter().filter(|(oid, o)| oid != id && b.clashes_with(o)).map(|(_, o)| label_of(&o.message, &o.args)).collect();
                        r = r.on_hover_text(format!("Same keys as: {}", others.join(", ")));
                    }
                    if r.clicked() {
                        self.recording = if recording { None } else { Some(id.clone()) };
                    }
                    ui.label(RichText::new(b.when.clone().unwrap_or_else(|| "everywhere".into())).small().color(pal.text_weak));
                    ui.label(RichText::new(&b.owner).small().color(pal.text_weak));
                    ui.horizontal(|ui| {
                        if ui.add_enabled(env.ctx.keymap.is_overridden(id), egui::Button::new("↺").small()).on_hover_text("Back to default").clicked() {
                            changes.push((id.clone(), None));
                        }
                        if ui.add_enabled(!b.key.is_empty(), egui::Button::new("×").small()).on_hover_text("Remove shortcut").clicked() {
                            changes.push((id.clone(), Some(String::new())));
                        }
                    });
                    ui.end_row();
                }
                if !changes.is_empty() {
                    for (id, k) in changes {
                        match k {
                            Some(k) => env.ctx.keymap.set(&id, &k),
                            None => env.ctx.keymap.reset(&id),
                        }
                    }
                    env.ctx.save_settings(SettingsScope::Shortcuts);
                }
            });
        });
    }
}
