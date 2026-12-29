//! Local Scene View pivot and mesh layout controls. Application owns preflight and
//! commands; this widget owns the disposable preview, never authored state.
use crate::application::{EditorContext, layout_import::{SelectionLayoutAnchor as Anchor, SelectionLayoutOperation as Op, SelectionLayoutPlan}};
use egui::Ui;

pub(super) struct SelectionLayoutTools {
    open: bool,
    plan: Option<SelectionLayoutPlan>,
    status: String,
    frame_requested: bool,
    gap_text: String,
    target_text: String,
    anchor: Anchor,
}

impl Default for SelectionLayoutTools {
    fn default() -> Self {
        Self { open: false, plan: None, status: String::new(), frame_requested: false,
            gap_text: "2".into(), target_text: "0".into(), anchor: Anchor::Center }
    }
}

fn parse_gap(text: &str) -> Result<f64, &'static str> {
    let number = text.trim().parse::<f64>().map_err(|_| "Enter a numeric gap")?;
    if !number.is_finite() || number < 0. || !(number as f32).is_finite() {
        return Err("Gap must be finite, non-negative and within Float32 range");
    }
    Ok(number)
}

fn parse_target(text: &str) -> Result<f64, &'static str> {
    let number = text.trim().parse::<f64>().map_err(|_| "Enter a numeric world coordinate")?;
    if !number.is_finite() || !(number as f32).is_finite() {
        return Err("Target must be finite and within Float32 range");
    }
    Ok(number)
}

impl SelectionLayoutTools {
    pub(super) fn invalidate_editor_state(&mut self){
        if self.plan.take().is_some(){self.status="Editor visibility/lock/filter changed; preview again.".into();}
        self.frame_requested=false;
    }
    pub(super) fn toggle(&mut self, ui: &mut Ui) {
        if ui.selectable_label(self.open, "Layout").on_hover_text("Align, space or center selected mesh bounds").clicked() {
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

    fn preview(&mut self, ctx: &EditorContext, op: Op) {
        self.plan = None;
        self.frame_requested = false;
        match SelectionLayoutPlan::prepare(ctx, op) {
            Ok(plan) => {
                self.status = format!("{}: {} changed pivot(s). Apply to edit.", op.label(), plan.changes().len());
                self.plan = Some(plan);
            }
            Err(error) => self.status = error,
        }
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
                    self.preview(ctx, op);
                    ui.ctx().request_repaint();
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Gap (world units)");
            let edited = ui.add_enabled(available,
                egui::TextEdit::singleline(&mut self.gap_text).desired_width(78.0)).changed();
            let mut anchor_changed = false;
            for anchor in Anchor::ALL {
                if ui.add_enabled(available, egui::Button::selectable(self.anchor == anchor, anchor.label())).clicked()
                    && self.anchor != anchor
                {
                    self.anchor = anchor;
                    anchor_changed = true;
                }
            }
            if edited || anchor_changed {
                self.plan = None;
                self.frame_requested = false;
                self.status = "Gap settings changed. Preview again.".into();
                ui.ctx().request_repaint();
            }
            let parsed = parse_gap(&self.gap_text);
            let enabled = available && count >= 2 && parsed.is_ok();
            ui.label("Pivot:");
            for (label, x_axis) in [("Gap X", true), ("Gap Y", false)] {
                if ui.add_enabled(enabled, egui::Button::new(label)).clicked()
                    && let Ok(gap) = parsed
                {
                    let op = if x_axis { Op::GapX { gap, anchor: self.anchor } }
                        else { Op::GapY { gap, anchor: self.anchor } };
                    self.preview(ctx, op);
                    ui.ctx().request_repaint();
                }
            }
            ui.label("Mesh edges:");
            for (label, x_axis) in [("Edge Gap X", true), ("Edge Gap Y", false)] {
                if ui.add_enabled(enabled, egui::Button::new(label)).clicked()
                    && let Ok(gap) = parsed
                {
                    let op = if x_axis { Op::EdgeGapX { gap, anchor: self.anchor } }
                        else { Op::EdgeGapY { gap, anchor: self.anchor } };
                    self.preview(ctx, op);
                    ui.ctx().request_repaint();
                }
            }
            if let Err(error) = parsed { ui.colored_label(super::super::theme::palette(ui).error, error); }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Mesh bounds · align edge/center to first selected");
            for op in [Op::BoundsX {anchor:self.anchor}, Op::BoundsY {anchor:self.anchor}] {
                if ui.add_enabled(available && count>=2,egui::Button::new(op.label())).clicked() {
                    self.preview(ctx,op);
                    ui.ctx().request_repaint();
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Mesh edges · equal gaps within original outer bounds");
            for op in [Op::DistributeEdgesX,Op::DistributeEdgesY] {
                if ui.add_enabled(available && count>=op.minimum(),egui::Button::new(op.label())).clicked() {
                    self.preview(ctx,op);
                    ui.ctx().request_repaint();
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Group Center · absolute world coordinate");
            if ui.add_enabled(available,egui::TextEdit::singleline(&mut self.target_text)
                .desired_width(78.0)).changed() {
                self.plan = None;
                self.frame_requested = false;
                self.status = "Group center target changed. Preview again.".into();
                ui.ctx().request_repaint();
            }
            let parsed = parse_target(&self.target_text);
            for (label,x_axis) in [("Group Center X",true),("Group Center Y",false)] {
                if ui.add_enabled(available && count>=2 && parsed.is_ok(),egui::Button::new(label)).clicked()
                    && let Ok(target)=parsed
                {
                    self.preview(ctx,if x_axis {Op::GroupCenterX {target}} else {Op::GroupCenterY {target}});
                    ui.ctx().request_repaint();
                }
            }
            if let Err(error)=parsed { ui.colored_label(super::super::theme::palette(ui).error,error); }
        });
        ui.horizontal_wrapped(|ui| {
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


#[cfg(test)]
mod tests {
    use super::{parse_gap,parse_target};
    #[test]
    fn group_center_input_accepts_signed_world_coordinates_only() {
        for value in ["", "bad", "NaN", "Infinity", "3.5e39"] {
            assert!(parse_target(value).is_err(), "{value}");
        }
        assert_eq!(parse_target(" -1.25 ").unwrap(),-1.25);
        assert_eq!(parse_target("0").unwrap(),0.);
    }
    #[test]
    fn gap_input_rejects_invalid_text_and_accepts_decimal_zero() {
        for value in ["", "bad", "-0.2", "NaN", "Infinity", "3.5e39"] {
            assert!(parse_gap(value).is_err(), "{value}");
        }
        assert_eq!(parse_gap(" 1.25 ").unwrap(),1.25);
        assert_eq!(parse_gap("0").unwrap(),0.);
    }
}
