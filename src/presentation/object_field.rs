//! Object field: the Inspector's reference slot for assets, nodes and components (Unity's
//! ObjectField). One widget for every reference drawer:
//! - shows the icon, the name and the expected type, or `None (Type)`;
//! - drag target: a compatible payload lights the field up, an incompatible one shows why
//!   and a no-drop cursor;
//! - click pings the referenced object, double-click opens it;
//! - the target button opens a searchable picker. Candidates are only built while the picker
//!   is open, and only the visible rows are drawn, so big projects stay fast.

use std::any::Any;

use egui::{Align2, Color32, CursorIcon, FontId, Id, Popup, PopupCloseBehavior, Rect, Response, Sense, SetOpenCommand, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::presentation::theme;

/// One entry of the picker.
#[derive(Clone, Debug)]
pub struct PickItem<K> {
    pub key: K,
    pub label: String,
    /// Shown dimmed after the label (a path or url); searched too.
    pub detail: String,
    pub icon: String,
    pub tint: Color32,
}

/// What the person did with the field this frame.
pub struct FieldResponse<K> {
    /// `Some(new)` when the reference changed (`Some(None)` cleared it).
    pub picked: Option<Option<K>>,
    /// Clicked: highlight the referenced object where it lives.
    pub ping: bool,
    /// Double-clicked: open or select the referenced object.
    pub open: bool,
    /// The field itself, for context menus and tooltips.
    pub response: Response,
}

/// How the field looks right now.
pub struct ObjectField<'a> {
    id: Id,
    icon: &'a str,
    tint: Color32,
    name: Option<String>,
    missing: bool,
    type_label: String,
    enabled: bool,
}

const ROW_H: f32 = 22.0;

impl<'a> ObjectField<'a> {
    pub fn new(id: Id, type_label: impl Into<String>) -> Self {
        Self { id, icon: "", tint: Color32::GRAY, name: None, missing: false, type_label: type_label.into(), enabled: true }
    }

    /// The referenced object's name; `None` shows `None (Type)`.
    pub fn value(mut self, name: Option<String>, icon: &'a str, tint: Color32) -> Self {
        self.name = name;
        self.icon = icon;
        self.tint = tint;
        self
    }

    /// The reference points at something that no longer exists.
    pub fn missing(mut self, missing: bool) -> Self {
        self.missing = missing;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Draw the field. `accept` turns a dragged payload into a key (or says why it doesn't fit);
    /// `items` lists the picker's candidates and is only called while the picker is open.
    pub fn show<P, K>(self, ui: &mut Ui, accept: impl Fn(&P) -> Result<K, String>, items: impl FnOnce() -> Vec<PickItem<K>>) -> FieldResponse<K>
    where
        P: Any + Send + Sync,
        K: Clone,
    {
        let pal = theme::palette(ui);
        let h = ui.spacing().interact_size.y.max(18.0);
        let (rect, resp) = ui.allocate_exact_size(vec2((ui.available_width() - 4.0).max(60.0), h), if self.enabled { Sense::click() } else { Sense::hover() });
        let mut out = FieldResponse { picked: None, ping: false, open: false, response: resp.clone() };

        // Drag and drop.
        let hovering = if self.enabled { resp.dnd_hover_payload::<P>().map(|p| accept(&p)) } else { None };
        if let Some(Err(_)) = &hovering {
            ui.ctx().set_cursor_icon(CursorIcon::NoDrop);
        }
        if self.enabled
            && let Some(p) = crate::presentation::dnd::released::<P>(&resp)
            && let Ok(k) = accept(&p)
        {
            out.picked = Some(Some(k));
        }

        // Frame.
        let v = ui.visuals();
        let (fill, stroke) = match &hovering {
            Some(Ok(_)) => (pal.focus.gamma_multiply(0.22), Stroke::new(1.5, pal.focus)),
            Some(Err(_)) => (v.extreme_bg_color, Stroke::new(1.5, pal.error)),
            None if resp.hovered() => (v.extreme_bg_color, v.widgets.hovered.bg_stroke),
            None => (v.extreme_bg_color, Stroke::new(1.0, pal.border)),
        };
        let painter = ui.painter_at(rect.expand(1.0));
        painter.rect(rect, 3.0, fill, stroke, StrokeKind::Inside);

        // Picker button (Unity's target circle) on the right.
        let pick_rect = Rect::from_min_max(pos2(rect.right() - h, rect.top()), rect.right_bottom());
        let pick = ui.interact(pick_rect, self.id.with("pick"), if self.enabled { Sense::click() } else { Sense::hover() });
        let pick_col = if pick.hovered() { pal.focus } else { pal.text_weak };
        if pick.hovered() {
            painter.rect_filled(pick_rect.shrink(2.0), 2.0, pal.hover);
        }
        painter.line_segment([pos2(pick_rect.left(), rect.top() + 4.0), pos2(pick_rect.left(), rect.bottom() - 4.0)], Stroke::new(1.0, pal.border));
        painter.circle_stroke(pick_rect.center(), 4.5, Stroke::new(1.2, pick_col));
        painter.circle_filled(pick_rect.center(), 1.6, pick_col);
        let pick = pick.on_hover_text(format!("Choose a {}", self.type_label));

        // Icon, name and type.
        let text_rect = Rect::from_min_max(rect.min + vec2(5.0, 0.0), pos2(pick_rect.left() - 3.0, rect.bottom()));
        let clip = ui.painter_at(text_rect);
        let mut x = text_rect.left();
        let y = rect.center().y;
        let font = FontId::proportional(12.0);
        // While an incompatible object is dragged over, the field says why it doesn't fit.
        if let Some(Err(why)) = &hovering {
            clip.text(pos2(x, y), Align2::LEFT_CENTER, why, font, pal.warn);
            return self.finish(ui, rect, pick, out, items);
        }
        let (text, color) = match (&self.name, self.missing) {
            (_, true) => (format!("Missing ({})", self.type_label), pal.error),
            (Some(n), false) => (n.clone(), if self.enabled { pal.text } else { pal.text_weak }),
            (None, false) => (format!("None ({})", self.type_label), pal.text_weak),
        };
        if self.name.is_some() && !self.missing && !self.icon.is_empty() {
            let r = clip.text(pos2(x, y), Align2::LEFT_CENTER, self.icon, font.clone(), self.tint);
            x = r.right() + 4.0;
        }
        let r = clip.text(pos2(x, y), Align2::LEFT_CENTER, &text, font.clone(), color);
        if self.name.is_some() && !self.missing {
            clip.text(pos2(r.right() + 4.0, y), Align2::LEFT_CENTER, format!("({})", self.type_label), FontId::proportional(11.0), pal.text_weak);
        }

        out.ping = resp.clicked() && !pick.hovered();
        out.open = resp.double_clicked();
        self.finish(ui, rect, pick, out, items)
    }

    /// The searchable picker under the field.
    fn finish<K: Clone>(self, ui: &mut Ui, rect: Rect, pick: Response, mut out: FieldResponse<K>, items: impl FnOnce() -> Vec<PickItem<K>>) -> FieldResponse<K> {
        let pal = theme::palette(ui);
        let popup_id = self.id.with("picker");
        let query_id = popup_id.with("query");
        if pick.clicked() {
            ui.data_mut(|d| d.insert_temp(query_id, String::new()));
        }
        let just_opened = pick.clicked();
        let width = rect.width().max(260.0);
        Popup::new(popup_id, ui.ctx().clone(), rect, ui.layer_id())
            .open_memory(pick.clicked().then_some(SetOpenCommand::Toggle))
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .width(width)
            .gap(2.0)
            .show(|ui| {
                let mut query: String = ui.data(|d| d.get_temp(query_id)).unwrap_or_default();
                let te = ui.add(egui::TextEdit::singleline(&mut query).hint_text(format!("Search {}", self.type_label)).desired_width(f32::INFINITY));
                if just_opened {
                    te.request_focus();
                }
                let q = query.to_lowercase();
                let all = items();
                let shown: Vec<&PickItem<K>> = all.iter().filter(|i| q.is_empty() || i.label.to_lowercase().contains(&q) || i.detail.to_lowercase().contains(&q)).collect();
                if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    if let Some(first) = shown.first() {
                        out.picked = Some(Some(first.key.clone()));
                    }
                    Popup::close_id(ui.ctx(), popup_id);
                }
                ui.add_space(2.0);
                if picker_row(ui, "", Color32::TRANSPARENT, "None", "", pal).clicked() {
                    out.picked = Some(None);
                    Popup::close_id(ui.ctx(), popup_id);
                }
                ui.separator();
                if shown.is_empty() {
                    ui.label(egui::RichText::new(if all.is_empty() { format!("No {} in the project", self.type_label) } else { "Nothing matches".to_owned() }).weak());
                }
                egui::ScrollArea::vertical().max_height(280.0).auto_shrink([false, true]).show_rows(ui, ROW_H, shown.len(), |ui, range| {
                    for item in &shown[range] {
                        if picker_row(ui, &item.icon, item.tint, &item.label, &item.detail, pal).clicked() {
                            out.picked = Some(Some(item.key.clone()));
                            Popup::close_id(ui.ctx(), popup_id);
                        }
                    }
                });
                ui.data_mut(|d| d.insert_temp(query_id, query));
            });
        out
    }
}

fn picker_row(ui: &mut Ui, icon: &str, tint: Color32, label: &str, detail: &str, pal: theme::Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), Sense::click());
    let p = ui.painter_at(rect);
    if resp.hovered() {
        p.rect_filled(rect, 2.0, pal.selection);
    }
    let mut x = rect.left() + 4.0;
    if !icon.is_empty() {
        let r = p.text(pos2(x, rect.center().y), Align2::LEFT_CENTER, icon, FontId::proportional(12.0), tint);
        x = r.right() + 5.0;
    }
    let r = p.text(pos2(x, rect.center().y), Align2::LEFT_CENTER, label, FontId::proportional(12.5), pal.text);
    if !detail.is_empty() {
        p.text(pos2(r.right() + 8.0, rect.center().y), Align2::LEFT_CENTER, detail, FontId::proportional(10.5), pal.text_weak);
    }
    if !detail.is_empty() { resp.on_hover_text(detail) } else { resp }
}
