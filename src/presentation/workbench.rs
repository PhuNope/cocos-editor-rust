//! Dock layout: a tree of rows/columns with tabbed groups, read from data in the original's
//! `layout-web.json` format. Splitters resize; tabs can be dragged to another group (as a tab or
//! split to a side) or out to float; every tab has a close button; long or many tabs shrink and
//! are ellipsized; each group has a ⋮ menu (Close Panel, Choose Panel, Float, Reset Layout).
//! The layout is saved per user and restored on start.

use std::collections::BTreeMap;

use egui::{Align2, Color32, FontId, Id, LayerId, Order, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde::{Deserialize, Serialize};

use crate::application::{EditorContext, UiRequest};
use crate::extension::api::{Panel, PanelEnv};
use crate::extension::model::{DockHint, DropZone, LayoutNode};
use crate::extension::registry::Registries;
use crate::presentation::theme;

const SPLIT: f32 = 4.0;
const MENU_W: f32 = 24.0;
const TAB_MIN: f32 = 56.0;
const TAB_MAX: f32 = 180.0;
const CLOSE_W: f32 = 16.0;

/// Drag payload for a panel tab.
#[derive(Clone, Debug)]
pub struct TabDrag(pub String);

/// Changes to the layout, collected while drawing and applied afterwards.
enum LayoutOp {
    Dock { panel: String, path: Vec<usize>, zone: DropZone },
    Close(String),
    CloseOthers { path: Vec<usize>, keep: String },
    Float(String),
    Reset,
}

#[derive(Clone, Serialize, Deserialize)]
struct DockSnapshot {
    layout: LayoutNode,
    #[serde(default)]
    floating: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    focused: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct SavedLayout {
    #[serde(flatten)]
    current: DockSnapshot,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    custom: Option<DockSnapshot>,
}

pub struct Workbench {
    pub layout: LayoutNode,
    default_layout: LayoutNode,
    workspaces: BTreeMap<String, LayoutNode>,
    custom: Option<DockSnapshot>,
    focus_return: Option<Option<String>>,
    floating: Vec<String>,
    instances: BTreeMap<String, Box<dyn Panel>>,
    pub focused: Option<String>,
    ops: Vec<LayoutOp>,
    /// Set when the layout changed and should be saved.
    pub dirty: bool,
    center: egui::Pos2,
    document_epoch: Option<u64>,
    audio_drawn:bool,
}

impl Workbench {
    pub fn new(layout: LayoutNode) -> Self {
        Self {
            default_layout: layout.clone(),
            workspaces: crate::infrastructure::loader::load_workspaces(),
            custom: None,
            focus_return: None,
            layout,
            floating: Vec::new(),
            instances: BTreeMap::new(),
            focused: Some("scene".into()),
            ops: Vec::new(),
            dirty: false,
            center: pos2(700.0, 450.0),
            document_epoch: None,
            audio_drawn:false,
        }
    }

    /// Restore a saved layout (unknown panels are dropped when drawn).
    pub fn restore(&mut self, saved: &serde_json::Value) {
        if let Ok(s) = serde_json::from_value::<SavedLayout>(saved.clone()) {
            self.exit_scene_focus();
            self.layout = s.current.layout;
            self.floating = s.current.floating;
            self.custom = s.custom;
            self.layout.prune();
            self.focused = s.current.focused.filter(|p| self.is_open(p))
                .or_else(|| self.layout.panel_ids().into_iter().find(|p| p == "scene"))
                .or_else(|| self.layout.panel_ids().into_iter().next());
        }
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::to_value(SavedLayout { current: self.snapshot(), custom: self.custom.clone() }).unwrap_or_default()
    }

    fn snapshot(&self) -> DockSnapshot {
        DockSnapshot {
            layout: self.layout.clone(),
            floating: self.floating.clone(),
            focused: self.focus_return.as_ref().unwrap_or(&self.focused).clone(),
        }
    }

    pub fn scene_focused(&self) -> bool { self.focus_return.is_some() }

    fn exit_scene_focus(&mut self) {
        if let Some(previous) = self.focus_return.take() {
            self.focused = previous;
        }
    }

    fn toggle_scene_focus(&mut self) {
        if self.scene_focused() {
            self.exit_scene_focus();
        } else {
            self.focus_return = Some(self.focused.clone());
            self.focused = Some("scene".into());
        }
    }

    fn select_workspace(&mut self, id: &str) {
        let Some(layout) = self.workspaces.get(id).cloned() else { return };
        self.exit_scene_focus();
        if self.custom.is_none() {
            self.custom = Some(self.snapshot());
        }
        self.layout = layout;
        self.floating.clear();
        self.focused = Some(id.to_owned());
        self.dirty = true;
    }

    fn restore_custom_workspace(&mut self) {
        self.exit_scene_focus();
        if let Some(custom) = self.custom.take() {
            self.layout = custom.layout;
            self.floating = custom.floating;
            self.focused = custom.focused.filter(|p| self.is_open(p))
                .or_else(|| self.layout.panel_ids().into_iter().find(|p| p == "scene"))
                .or_else(|| self.layout.panel_ids().into_iter().next());
            self.dirty = true;
        }
    }

    /// Keyboard cycle visits existing dock tabs in visual tree order only.
    /// Floating windows keep their own focus and never get recreated.
    fn cycle_dock_focus(&mut self, backwards: bool, reg: &Registries) {
        self.exit_scene_focus();
        let mut seen = std::collections::BTreeSet::new();
        let tabs: Vec<_> = self.layout.panel_ids().into_iter()
            .filter(|id| reg.panel(id).is_some() && seen.insert(id.clone())).collect();
        if tabs.is_empty() { return; }
        let index = self.focused.as_ref().and_then(|id| tabs.iter().position(|p| p == id));
        let next = match (index, backwards) {
            (Some(i), true) => (i + tabs.len() - 1) % tabs.len(),
            (Some(i), false) => (i + 1) % tabs.len(),
            (None, true) => tabs.len() - 1,
            (None, false) => 0,
        };
        let id = &tabs[next];
        if let Some(panel) = reg.panel(id) {
            self.layout.open(id, panel.dock);
            self.focused = Some(id.clone());
            self.dirty = true;
        }
    }

    #[cfg(test)] pub(crate) fn has_instance(&self,id:&str)->bool{self.instances.contains_key(id)}
    pub(crate) fn unload_panels(&mut self,ids:&[String]){
        if ids.is_empty(){return}
        self.exit_scene_focus();
        for id in ids{
            if let Some(mut panel)=self.instances.remove(id){panel.on_hidden();}
            self.layout.close(id);self.floating.retain(|f|f!=id);
            if let Some(custom)=&mut self.custom{custom.layout.close(id);custom.floating.retain(|f|f!=id);if custom.focused.as_ref()==Some(id){custom.focused=None;}}
            if self.focused.as_ref()==Some(id){self.focused=Some("scene".into());}
        }
        self.dirty=true;
    }

    pub fn handle_requests(&mut self, ctx: &mut EditorContext, reg: &Registries) {
        let mut keep = Vec::new();
        for r in std::mem::take(&mut ctx.ui_requests) {
            match r {
                UiRequest::OpenPanel(id) => match reg.panel(&id) {
                    Some(p) => {
                        if self.scene_focused() && id != "scene" { self.exit_scene_focus(); }
                        if self.scene_focused() { continue; }
                        if self.floating.contains(&id) {
                            // Reopening a floating panel must not create a
                            // duplicate docked instance of the same panel.
                        } else if self.layout.contains_panel(&id) {
                            self.layout.open(&id, p.dock);
                        } else if p.dock == DockHint::Float {
                            self.floating.push(id.clone());
                        } else {
                            self.layout.open(&id, p.dock);
                        }
                        self.focused = Some(id);
                        self.dirty = true;
                    }
                    None => ctx.console.warn(format!("No panel named '{id}'")),
                },
                UiRequest::ClosePanel(id) => { self.exit_scene_focus(); self.ops.push(LayoutOp::Close(id)); },
                UiRequest::ResetLayout => { self.exit_scene_focus(); self.ops.push(LayoutOp::Reset); },
                UiRequest::SelectWorkspace(id) => { self.apply_ops(); self.select_workspace(&id); },
                UiRequest::RestoreCustomWorkspace => { self.apply_ops(); self.restore_custom_workspace(); },
                UiRequest::ToggleSceneFocus => { self.apply_ops(); self.toggle_scene_focus(); },
                UiRequest::CycleDockFocus(backwards) => { self.apply_ops(); self.cycle_dock_focus(backwards, reg); },
                other => keep.push(other),
            }
        }
        ctx.ui_requests = keep;
        self.apply_ops();
        if !self.is_open("layout-import") { ctx.discard_layout_import_preview(); }
        if !self.is_open("hierarchy-batch"){self.instances.remove("hierarchy-batch");}
        if !self.is_open("animation"){self.instances.remove("animation");}
        if !self.is_open("scene-3d"){self.instances.remove("scene-3d");}
        if !self.is_open("audio-mixer"){if let Some(panel)=self.instances.get_mut("audio-mixer"){panel.on_hidden();}}
    }

    pub fn show(&mut self, ui: &mut Ui, ctx: &mut EditorContext, reg: &Registries) {
        self.audio_drawn=false;
        let epoch = ctx.scene_document_epoch();
        if self.document_epoch.replace(epoch).is_some_and(|old| old != epoch) {
            // Local NodeIds can repeat across documents. Recreate panels
            // that own drag/rename/inspector/preview state, not their docks.
            for id in ["scene", "hierarchy", "inspector", "layout-import", "layout-export", "hierarchy-batch", "reusable-content", "signals", "asset-identity"] {
                self.instances.remove(id);
            }
            egui::DragAndDrop::clear_payload(ui.ctx());
            crate::presentation::ping::clear_node_requests(ui.ctx());
            ui.ctx().memory_mut(|m| {
                if let Some(id) = m.focused() { m.surrender_focus(id); }
            });
        }
        ctx.refresh_layout_import_preview();
        if !self.is_open("layout-import") { ctx.discard_layout_import_preview(); }
        if self.scene_focused() {
            if let Some(panel)=self.instances.get_mut("audio-mixer"){panel.on_hidden();}
            let restore = ui.horizontal(|ui| {
                ui.label("Scene Focus");
                ui.button("Restore Workspace").clicked()
            }).inner;
            let rect = ui.available_rect_before_wrap();
            ui.allocate_rect(rect, Sense::hover());
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect)
                .id_salt(("panel", "scene")).layout(egui::Layout::top_down(egui::Align::Min)));
            child.set_clip_rect(rect);
            self.show_panel(&mut child, "scene", ctx, reg);
            if restore {
                self.exit_scene_focus();
                ui.ctx().request_repaint();
            }
            return;
        }
        let rect = ui.available_rect_before_wrap();
        self.center = rect.center();
        ui.allocate_rect(rect, Sense::hover());
        let mut layout = std::mem::take(&mut self.layout);
        self.node(ui, rect, &mut layout, &mut Vec::new(), ctx, reg);
        self.layout = layout;
        self.show_floating(ui, ctx, reg);

        // A dragged tab: ghost label under the pointer; dropped outside any group, it floats.
        if let Some(p) = egui::DragAndDrop::payload::<TabDrag>(ui.ctx()) {
            if let Some(pos) = ui.ctx().pointer_hover_pos() {
                let title = reg.panel(&p.0).map(|x| x.title.clone()).unwrap_or_else(|| p.0.clone());
                let painter = ui.ctx().layer_painter(LayerId::new(Order::Tooltip, Id::unique("tab-ghost")));
                let pal = theme::palette(ui);
                let g = painter.layout_no_wrap(title, FontId::proportional(12.0), pal.text);
                let r = Rect::from_min_size(pos + vec2(12.0, 8.0), g.size() + vec2(16.0, 8.0));
                painter.rect_filled(r, 3.0, pal.fill_important);
                painter.rect_stroke(r, 3.0, Stroke::new(1.0, pal.focus), egui::StrokeKind::Inside);
                painter.galley(r.min + vec2(8.0, 4.0), g, pal.text);
            }
            if ui.input(|i| i.pointer.any_released())
                && let Some(p) = egui::DragAndDrop::take_payload::<TabDrag>(ui.ctx())
            {
                self.ops.push(LayoutOp::Float(p.0.clone()));
            }
        }
        self.apply_ops();
        if !self.is_open("layout-import") && ctx.discard_layout_import_preview() { ui.ctx().request_repaint(); }
        if !self.is_open("hierarchy-batch"){self.instances.remove("hierarchy-batch");}
        if !self.is_open("animation"){self.instances.remove("animation");}
        if !self.audio_drawn||!self.is_open("audio-mixer"){if let Some(panel)=self.instances.get_mut("audio-mixer"){panel.on_hidden();}}
    }

    fn apply_ops(&mut self) {
        if self.ops.is_empty() {
            return;
        }
        for op in std::mem::take(&mut self.ops) {
            match op {
                LayoutOp::Dock { panel, path, zone } => {
                    self.floating.retain(|f| *f != panel);
                    self.layout.dock(&panel, &path, zone);
                    self.focused = Some(panel);
                }
                LayoutOp::Close(id) => {
                    self.floating.retain(|f| *f != id);
                    self.layout.close(&id);
                }
                LayoutOp::CloseOthers { path, keep } => {
                    let others: Vec<String> = self.layout.node_at_mut(&path).map(|n| n.panels.iter().filter(|p| **p != keep).cloned().collect()).unwrap_or_default();
                    for o in others {
                        self.layout.close(&o);
                    }
                }
                LayoutOp::Float(id) => {
                    self.layout.close(&id);
                    if !self.floating.contains(&id) {
                        self.floating.push(id);
                    }
                }
                LayoutOp::Reset => {
                    self.layout = self.default_layout.clone();
                    self.floating.clear();
                    self.custom = None;
                    self.focused = Some("scene".into());
                }
            }
        }
        self.dirty = true;
    }

    fn node(&mut self, ui: &mut Ui, rect: Rect, n: &mut LayoutNode, path: &mut Vec<usize>, ctx: &mut EditorContext, reg: &Registries) {
        if n.is_leaf() {
            self.leaf(ui, rect, n, path, ctx, reg);
            return;
        }
        let row = n.direction.as_deref() == Some("row");
        let total = if row { rect.width() } else { rect.height() } - SPLIT * (n.children.len() as f32 - 1.0);
        // Children without a percent share what the others leave.
        let given: f32 = n.children.iter().filter_map(|c| c.percent).sum();
        let missing = n.children.iter().filter(|c| c.percent.is_none()).count() as f32;
        let fill = if missing > 0.0 { ((1.0 - given).max(0.0) / missing).max(0.05) } else { 0.0 };
        let mut fracs: Vec<f32> = n.children.iter().map(|c| c.percent.unwrap_or(fill)).collect();
        let sum: f32 = fracs.iter().sum::<f32>().max(1e-3);
        fracs.iter_mut().for_each(|f| *f /= sum);

        let mut start = if row { rect.left() } else { rect.top() };
        let count = n.children.len();
        for i in 0..count {
            let len = total * fracs[i];
            let r = if row { Rect::from_min_size(pos2(start, rect.top()), vec2(len, rect.height())) } else { Rect::from_min_size(pos2(rect.left(), start), vec2(rect.width(), len)) };
            path.push(i);
            self.node(ui, r, &mut n.children[i], path, ctx, reg);
            path.pop();
            start += len;
            if i + 1 < count {
                let sr = if row { Rect::from_min_size(pos2(start, rect.top()), vec2(SPLIT, rect.height())) } else { Rect::from_min_size(pos2(rect.left(), start), vec2(rect.width(), SPLIT)) };
                let resp = ui.interact(sr, Id::unique(("split", path.clone(), i)), Sense::drag());
                let pal = theme::palette(ui);
                ui.painter().rect_filled(sr, 0.0, if resp.dragged() || resp.hovered() { pal.focus } else { pal.border });
                if resp.hovered() || resp.dragged() {
                    ui.ctx().set_cursor_icon(if row { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::ResizeVertical });
                }
                if resp.dragged() {
                    let d = if row { resp.drag_delta().x } else { resp.drag_delta().y } / total.max(1.0);
                    let min = 0.05;
                    let (a, b) = (fracs[i], fracs[i + 1]);
                    let na = (a + d).clamp(min, a + b - min);
                    fracs[i] = na;
                    fracs[i + 1] = a + b - na;
                    for (c, f) in n.children.iter_mut().zip(&fracs) {
                        c.percent = Some(*f);
                    }
                    self.dirty = true;
                }
                start += SPLIT;
            }
        }
    }

    fn leaf(&mut self, ui: &mut Ui, rect: Rect, n: &mut LayoutNode, path: &[usize], ctx: &mut EditorContext, reg: &Registries) {
        let pal = theme::palette(ui);
        let tab_h = ctx.profile.theme.tab_height;
        let tabs_rect = Rect::from_min_size(rect.min, vec2(rect.width(), tab_h));
        let body = Rect::from_min_max(tabs_rect.left_bottom(), rect.max);
        ui.painter().rect_filled(tabs_rect, 0.0, pal.fill_emphasis);
        ui.painter().rect_filled(body, 0.0, pal.fill);
        // Panels whose extension is gone are dropped from the layout.
        n.panels.retain(|p| reg.panel(p).is_some());
        if !n.panels.is_empty() {
            n.active = n.active.min(n.panels.len() - 1);
        }

        self.tabs(ui, tabs_rect, n, path, reg);
        self.group_menu(ui, tabs_rect, n, path, reg);
        self.drop_target(ui, tabs_rect, body, path);

        if n.panels.is_empty() {
            ui.painter().text(body.center(), Align2::CENTER_CENTER, "No panel here — use the ⋮ menu to choose one", FontId::proportional(12.0), pal.text_weak);
            return;
        }
        let id = n.panels[n.active].clone();
        // Clicking anywhere inside gives the panel focus (scopes shortcuts).
        if ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| body.contains(p))) {
            self.focused = Some(id.clone());
        }
        let inner = if id == "scene" { body } else { body.shrink2(vec2(6.0, 4.0)) };
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).id_salt(("panel", &id)).layout(egui::Layout::top_down(egui::Align::Min)));
        child.set_clip_rect(inner);
        self.show_panel(&mut child, &id, ctx, reg);
    }

    fn show_panel(&mut self, ui: &mut Ui, id: &str, ctx: &mut EditorContext, reg: &Registries) {
        if id=="audio-mixer"{self.audio_drawn=true;}
        let panel = match self.instances.entry(id.to_owned()) {
            std::collections::btree_map::Entry::Occupied(o) => o.into_mut(),
            std::collections::btree_map::Entry::Vacant(v) => match reg.panel(id) {
                Some(p) => v.insert((p.factory)()),
                None => return,
            },
        };
        let mut env = PanelEnv { ctx, reg, focused: self.focused.as_deref() == Some(id) };
        panel.ui(ui, &mut env);
    }

    /// Tabs: shrink to fit, ellipsize long titles, keep the active tab visible, close buttons,
    /// middle-click to close, drag to move.
    fn tabs(&mut self, ui: &mut Ui, bar: Rect, n: &mut LayoutNode, path: &[usize], reg: &Registries) {
        if n.panels.is_empty() {
            return;
        }
        let pal = theme::palette(ui);
        let font = FontId::proportional(12.0);
        let avail = (bar.width() - MENU_W).max(TAB_MIN);
        let titles: Vec<String> = n.panels.iter().map(|id| reg.panel(id).map(|p| p.title.clone()).unwrap_or_else(|| id.clone())).collect();
        let mut widths: Vec<f32> = titles
            .iter()
            .map(|t| (ui.painter().layout_no_wrap(t.clone(), font.clone(), pal.text).size().x + 20.0 + CLOSE_W).clamp(TAB_MIN, TAB_MAX))
            .collect();
        let total: f32 = widths.iter().sum();
        if total > avail {
            let each = (avail / widths.len() as f32).max(TAB_MIN);
            widths.iter_mut().for_each(|w| *w = w.min(each));
        }
        // Too many to show: a window of tabs that contains the active one (the rest are in ⋮).
        let mut first = 0;
        while widths[first..=n.active.max(first)].iter().sum::<f32>() > avail && first < n.active {
            first += 1;
        }
        let mut x = bar.left();
        for i in first..n.panels.len() {
            let w = widths[i];
            if x + w > bar.left() + avail + 0.5 {
                // Mark that tabs are hidden.
                ui.painter().text(pos2(bar.left() + avail - 6.0, bar.center().y), Align2::RIGHT_CENTER, "»", font.clone(), pal.text_weak);
                break;
            }
            let id = n.panels[i].clone();
            let tr = Rect::from_min_size(pos2(x, bar.top()), vec2(w, bar.height()));
            let resp = ui.interact(tr, Id::unique(("tab", &id)), Sense::click_and_drag()).on_hover_text(&titles[i]);
            let close_r = Rect::from_center_size(pos2(tr.right() - CLOSE_W / 2.0 - 3.0, tr.center().y), vec2(CLOSE_W - 2.0, CLOSE_W - 2.0));
            let close = ui.interact(close_r, Id::unique(("tab-close", &id)), Sense::click()).on_hover_text("Close");
            let active = i == n.active;
            let focused = self.focused.as_deref() == Some(id.as_str());
            let bg = if active { pal.fill } else if resp.hovered() { pal.fill_important } else { pal.fill_emphasis };
            ui.painter().rect_filled(tr, 0.0, bg);
            if active && focused {
                ui.painter().line_segment([tr.left_top(), tr.right_top()], Stroke::new(2.0, pal.focus));
            }
            ui.painter().line_segment([tr.right_top(), tr.right_bottom()], (1.0, pal.border));
            let color = if active && focused { pal.focus } else if active { pal.text } else { pal.text_weak };
            let text = ellipsize(ui, &titles[i], &font, w - 16.0 - CLOSE_W);
            ui.painter().text(pos2(tr.left() + 8.0, tr.center().y), Align2::LEFT_CENTER, text, font.clone(), color);
            if active || resp.hovered() || close.hovered() {
                if close.hovered() {
                    ui.painter().rect_filled(close_r, 2.0, Color32::from_white_alpha(30));
                }
                ui.painter().text(close_r.center(), Align2::CENTER_CENTER, "×", FontId::proportional(14.0), if close.hovered() { pal.text } else { pal.text_weak });
            }
            if close.clicked() || resp.middle_clicked() {
                self.ops.push(LayoutOp::Close(id.clone()));
            } else if resp.clicked() {
                n.active = i;
                self.focused = Some(id.clone());
                self.dirty = true;
            }
            resp.dnd_set_drag_payload(TabDrag(id.clone()));
            resp.context_menu(|ui| {
                if ui.button("Close Panel").clicked() {
                    self.ops.push(LayoutOp::Close(id.clone()));
                    ui.close();
                }
                if ui.button("Close Other Panels").clicked() {
                    self.ops.push(LayoutOp::CloseOthers { path: path.to_vec(), keep: id.clone() });
                    ui.close();
                }
                if ui.button("Float Panel").clicked() {
                    self.ops.push(LayoutOp::Float(id.clone()));
                    ui.close();
                }
            });
            x += w;
        }
    }

    /// The ⋮ button at the right of a group's tab bar.
    fn group_menu(&mut self, ui: &mut Ui, bar: Rect, n: &mut LayoutNode, path: &[usize], reg: &Registries) {
        // Fits the tab bar: a square a few pixels smaller than the bar's height.
        let side = (bar.height() - 4.0).max(12.0);
        let r = Rect::from_center_size(pos2(bar.right() - MENU_W / 2.0, bar.center().y), vec2(side.min(MENU_W - 2.0), side));
        let active = n.panels.get(n.active).cloned();
        theme::kebab_menu(ui, Some(r), ("group-menu", path.to_vec()), |ui| {
            ui.set_min_width(200.0);
            if let Some(a) = &active {
                let title = reg.panel(a).map(|p| p.title.clone()).unwrap_or_else(|| a.clone());
                if ui.button(format!("Close Panel ({title})")).clicked() {
                    self.ops.push(LayoutOp::Close(a.clone()));
                    ui.close();
                }
                if ui.add_enabled(n.panels.len() > 1, egui::Button::new("Close Other Panels")).clicked() {
                    self.ops.push(LayoutOp::CloseOthers { path: path.to_vec(), keep: a.clone() });
                    ui.close();
                }
                if ui.button("Float Panel").clicked() {
                    self.ops.push(LayoutOp::Float(a.clone()));
                    ui.close();
                }
                ui.separator();
            }
            if n.panels.len() > 1 {
                ui.menu_button("Tabs in this group", |ui| {
                    for (i, p) in n.panels.clone().iter().enumerate() {
                        let title = reg.panel(p).map(|x| x.title.clone()).unwrap_or_else(|| p.clone());
                        if ui.selectable_label(i == n.active, title).clicked() {
                            n.active = i;
                            self.focused = Some(p.clone());
                            ui.close();
                        }
                    }
                });
            }
            ui.menu_button("Choose Panel", |ui| {
                let mut all: Vec<_> = reg.panels.iter().collect();
                all.sort_by(|a, b| a.title.cmp(&b.title));
                for p in all {
                    let here = n.panels.contains(&p.id);
                    let label = if here { format!("✔ {}", p.title) } else { p.title.clone() };
                    if ui.button(label).on_hover_text(format!("from '{}'", p.owner)).clicked() {
                        self.ops.push(LayoutOp::Dock { panel: p.id.clone(), path: path.to_vec(), zone: DropZone::Center });
                        ui.close();
                    }
                }
            });
            ui.separator();
            if ui.button("Reset Layout").clicked() {
                self.ops.push(LayoutOp::Reset);
                ui.close();
            }
        });
    }

    /// While a tab is dragged over this group: show where it would go and take it on release.
    fn drop_target(&mut self, ui: &mut Ui, bar: Rect, body: Rect, path: &[usize]) {
        if !egui::DragAndDrop::has_payload_of_type::<TabDrag>(ui.ctx()) {
            return;
        }
        let Some(pos) = ui.ctx().pointer_hover_pos() else { return };
        let whole = bar.union(body);
        if !whole.contains(pos) {
            return;
        }
        let zone = if bar.contains(pos) {
            DropZone::Center
        } else {
            let fx = (pos.x - body.left()) / body.width().max(1.0);
            let fy = (pos.y - body.top()) / body.height().max(1.0);
            if fx < 0.25 {
                DropZone::Left
            } else if fx > 0.75 {
                DropZone::Right
            } else if fy < 0.25 {
                DropZone::Top
            } else if fy > 0.75 {
                DropZone::Bottom
            } else {
                DropZone::Center
            }
        };
        let preview = match zone {
            DropZone::Center => whole,
            DropZone::Left => Rect::from_min_max(body.min, pos2(body.center().x, body.max.y)),
            DropZone::Right => Rect::from_min_max(pos2(body.center().x, body.min.y), body.max),
            DropZone::Top => Rect::from_min_max(body.min, pos2(body.max.x, body.center().y)),
            DropZone::Bottom => Rect::from_min_max(pos2(body.min.x, body.center().y), body.max),
        };
        let pal = theme::palette(ui);
        let painter = ui.ctx().layer_painter(LayerId::new(Order::Foreground, Id::unique("dock-preview")));
        painter.rect_filled(preview, 2.0, Color32::from_rgba_unmultiplied(pal.focus.r(), pal.focus.g(), pal.focus.b(), 50));
        painter.rect_stroke(preview, 2.0, Stroke::new(2.0, pal.focus), egui::StrokeKind::Inside);
        if ui.input(|i| i.pointer.any_released())
            && let Some(p) = egui::DragAndDrop::take_payload::<TabDrag>(ui.ctx())
        {
            self.ops.push(LayoutOp::Dock { panel: p.0.clone(), path: path.to_vec(), zone });
        }
    }

    fn show_floating(&mut self, ui: &mut Ui, ctx: &mut EditorContext, reg: &Registries) {
        for id in self.floating.clone() {
            let Some(entry) = reg.panel(&id) else { continue };
            let mut open = true;
            let title = entry.title.clone();
            let hint = entry.dock;
            egui::Window::new(&title)
                .id(Id::unique(("float", &id)))
                .open(&mut open)
                .default_size([560.0, 460.0])
                .default_pos(self.center - vec2(280.0, 230.0))
                .resizable(true)
                .collapsible(false)
                .show(ui.ctx(), |ui| {
                    ui.horizontal(|ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            theme::kebab_menu(ui, None, ("float-menu", &id), |ui| {
                                if ui.button("Dock Panel").clicked() {
                                    self.floating.retain(|f| *f != id);
                                    let target = if hint == DockHint::Float { DockHint::Bottom } else { hint };
                                    self.layout.open(&id, target);
                                    self.dirty = true;
                                    ui.close();
                                }
                                if ui.button("Close Panel").clicked() {
                                    self.ops.push(LayoutOp::Close(id.clone()));
                                    ui.close();
                                }
                            });
                        });
                    });
                    if ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|p| ui.max_rect().contains(p))) {
                        self.focused = Some(id.clone());
                    }
                    self.show_panel(ui, &id, ctx, reg);
                });
            if !open {
                self.ops.push(LayoutOp::Close(id.clone()));
            }
        }
    }

    pub(crate) fn panel_focused(&self,id:&str)->bool{self.focused.as_deref()==Some(id)}
    /// Whether a panel is docked or floating.
    pub fn is_open(&self, id: &str) -> bool {
        self.layout.contains_panel(id) || self.floating.iter().any(|f| f == id)
    }
}

/// Cut `text` to fit `max_w`, ending with "…".
fn ellipsize(ui: &Ui, text: &str, font: &FontId, max_w: f32) -> String {
    let width = |s: &str| ui.painter().layout_no_wrap(s.to_owned(), font.clone(), Color32::WHITE).size().x;
    if width(text) <= max_w {
        return text.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let s: String = chars[..mid].iter().collect::<String>() + "…";
        if width(&s) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars[..lo].iter().collect::<String>() + "…"
}
