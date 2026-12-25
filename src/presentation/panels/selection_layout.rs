//! Local Scene View pivot layout controls. Application owns preflight and
//! commands; this widget owns the disposable preview, never authored state.
use crate::application::{EditorContext, layout_import::{SelectionLayoutOperation as Op, SelectionLayoutPlan}};
use egui::Ui;

#[derive(Default)]
pub(super) struct SelectionLayoutTools {
    open: bool,
    plan: Option<SelectionLayoutPlan>,
    status: String,
    frame_requested: bool,
}

impl SelectionLayoutTools {
    pub(super) fn toggle(&mut self, ui: &mut Ui) {
        if ui.selectable_label(self.open, "Layout").on_hover_text("Align and distribute selected mesh pivots").clicked() {
            self.open = !self.open;
            self.plan = None;
            self.status.clear();
            self.frame_requested = false;
        }
    }

    pub(super) fn current(&self, ctx: &EditorContext) -> Option<&SelectionLayoutPlan> {
        self.plan.as_ref().filter(|plan| self.open && plan.is_current(ctx))
    }

    pub(super) fn take_frame_request(&mut self) -> bool {
        std::mem::take(&mut self.frame_requested)
    }

    pub(super) fn ui(&mut self, ui: &mut Ui, ctx: &mut EditorContext, locked: bool, focused: bool) {
        if !self.open { return; }
        if self.plan.is_some() && (locked || self.current(ctx).is_none()) {
            self.plan = None;
            self.frame_requested = false;
            self.status = "Layout preview discarded: selection, scene or editor state changed.".into();
        }
        if focused && !ui.ctx().egui_wants_keyboard_input() && ui.input(|i| i.key_pressed(egui::Key::Escape))
            && self.plan.take().is_some()
        {
            self.frame_requested = false;
            self.status = "Layout preview cancelled. Scene unchanged.".into();
        }
        let available = !locked && SelectionLayoutPlan::available(ctx);
        let count = ctx.selection.nodes().len();
        ui.separator();
        ui.label("World pivots · Align to first selected · Distribute between extreme pivots");
        ui.horizontal_wrapped(|ui| {
            for op in Op::ALL {
                if ui.add_enabled(available && count >= op.minimum(), egui::Button::new(op.label())).clicked() {
                    self.plan = None;
                    self.frame_requested = false;
                    match SelectionLayoutPlan::prepare(ctx, op) {
                        Ok(plan) => {
                            self.status = format!("{}: {} changed pivot(s). Apply to edit.", op.label(), plan.changes().len());
                            self.plan = Some(plan);
                        }
                        Err(error) => self.status = error,
                    }
                    ui.ctx().request_repaint();
                }
            }
            let changed = self.current(ctx).is_some_and(|p| !p.changes().is_empty());
            if ui.add_enabled(available && changed, egui::Button::new("Frame Layout")).clicked() {
                self.frame_requested = true;
                ui.ctx().request_repaint();
            }
            if ui.add_enabled(available && changed, egui::Button::new("Apply Layout")).clicked() {
                if let Some(plan) = self.plan.take() {
                    self.status = match plan.apply(ctx) {
                        Ok(n) => format!("Applied {n} pivot(s). Undo in one step; Save Scene separately."),
                        Err(error) => error,
                    };
                }
                self.frame_requested = false;
                ui.ctx().request_repaint();
            }
            if ui.add_enabled(self.plan.is_some(), egui::Button::new("Cancel Layout")).clicked() {
                self.plan = None;
                self.frame_requested = false;
                self.status = "Layout preview cancelled. Scene unchanged.".into();
                ui.ctx().request_repaint();
            }
        });
        if !available {
            ui.label("Stop preview/build, finish the gesture, exit Prefab Edit or cancel viewer import first.");
        } else if count < 2 {
            ui.label("Select two or more static mesh owners.");
        }
        if !self.status.is_empty() { ui.label(&self.status); }
        ui.separator();
    }
}
