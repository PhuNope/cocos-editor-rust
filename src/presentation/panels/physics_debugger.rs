//! Reusable read-only debugger window. Caller owns worker, polling,
//! visibility and session selection; this view never starts/stops a process.
use egui::{Align2, Color32, Context, FontId, Pos2, Sense, Stroke, Ui, vec2, pos2};
use crate::{
    application::physics_debug_session::{DebugLineRole, DebugPoint},
    infrastructure::physics_debug_worker::DebugWorkerStatus,
    presentation::{
        physics_debugger::{DebugLayer, PhysicsDebuggerViewModel},
        physics_debug_viewport::{DebugViewport, ViewportSize},
    },
};

#[derive(Default)]
pub struct PhysicsDebuggerWindow {
    camera: DebugViewport,
}

impl PhysicsDebuggerWindow {
    pub fn show(&mut self, ctx: &Context, open: &mut bool, model: &mut PhysicsDebuggerViewModel) {
        egui::Window::new("Physics Debugger")
            .id(egui::Id::new("physics-debugger-window"))
            .open(open).default_size(vec2(640., 420.))
            .show(ctx, |ui| self.ui(ui, model));
    }

    pub fn ui(&mut self, ui: &mut Ui, model: &mut PhysicsDebuggerViewModel) {
        ui.horizontal_wrapped(|ui| {
            ui.strong(status_label(model.status()));
            ui.separator();
            ui.label(match model.sequence() {
                Some(sequence) => format!("Frame {sequence}"),
                None => "No frame".to_owned(),
            });
            ui.label(format!("{}/{} lines", model.visible_count(), model.stats().total()));
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button("Show all").clicked() { model.settings_mut().set_all(true); }
            if ui.button("Hide all").clicked() { model.settings_mut().set_all(false); }
        });
        ui.horizontal_wrapped(|ui| {
            for layer in DebugLayer::ALL {
                let mut visible = model.settings().is_visible(layer);
                let count = model.stats().count(layer);
                let label = format!("{} ({count})", layer.label());
                if ui.checkbox(&mut visible, egui::RichText::new(label).color(layer_color(layer))).changed() {
                    model.settings_mut().set_visible(layer, visible);
                }
            }
        });
        let mut fit = false;
        ui.horizontal_wrapped(|ui| {
            fit = ui.add_enabled(model.visible_count() > 0, egui::Button::new("Fit visible")).clicked();
            if ui.button("Reset camera").clicked() { self.camera.reset(); }
            ui.label(format!("{:.3} px/gu", self.camera.scale()));
            ui.weak("Drag to pan · Scroll to zoom");
        });
        ui.separator();

        // Do not expand indefinitely inside a parent scroll area.
        let available = ui.available_size();
        let width = available.x.clamp(1., 1600.);
        let height = available.y.clamp(120., 800.);
        let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::drag());
        let Some(size) = ViewportSize::new(f64::from(rect.width()), f64::from(rect.height())) else { return; };
        if fit {
            if let Some(bounds) = model.visible_bounds() { self.camera.fit(bounds, size); }
        }
        if response.dragged_by(egui::PointerButton::Primary) {
            let delta = ui.input(|input| input.pointer.delta());
            self.camera.pan(DebugPoint { x: f64::from(delta.x), y: f64::from(delta.y) });
        }
        if response.hovered() {
            let scroll = ui.input(|input| input.smooth_scroll_delta.y);
            if scroll.is_finite() && scroll != 0. {
                if let Some(pointer) = ui.ctx().pointer_hover_pos() {
                    let local = pointer - rect.min;
                    let factor = (f64::from(scroll) * 0.005).clamp(-4., 4.).exp();
                    self.camera.zoom_at(DebugPoint { x: f64::from(local.x), y: f64::from(local.y) }, factor, size);
                }
            }
        }
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 3., Color32::from_rgb(18, 24, 34));
        let screen = |p: DebugPoint| -> Pos2 { pos2(rect.min.x + p.x as f32, rect.min.y + p.y as f32) };
        for line in model.visible_lines() {
            if let Some([a, b]) = self.camera.segment(line.from, line.to, size) {
                painter.line_segment([screen(a), screen(b)], Stroke::new(1.5, role_color(line.role)));
            }
        }
        if model.visible_count() == 0 {
            let message = if model.sequence().is_some() {
                if model.stats().total() == 0 { "Frame has no geometry" } else { "All geometry hidden" }
            } else { "No runtime frame available" };
            painter.text(rect.center(), Align2::CENTER_CENTER, message,
                FontId::proportional(13.), Color32::LIGHT_GRAY);
        }
    }
}

fn status_label(status: Option<&DebugWorkerStatus>) -> &'static str {
    match status {
        None => "Snapshot unavailable",
        Some(DebugWorkerStatus::Starting) => "Starting",
        Some(DebugWorkerStatus::AwaitingPeer) => "Awaiting peer",
        Some(DebugWorkerStatus::Connected) => "Connected",
        Some(DebugWorkerStatus::Stopping) => "Stopping",
        Some(DebugWorkerStatus::Stopped) => "Stopped",
        Some(DebugWorkerStatus::Disconnected) => "Disconnected",
        Some(DebugWorkerStatus::Failed(_)) => "Failed",
    }
}

fn layer_color(layer: DebugLayer) -> Color32 {
    match layer {
        DebugLayer::BodyOrigins => Color32::from_rgb(100, 180, 255),
        DebugLayer::Colliders => Color32::from_rgb(75, 210, 145),
        DebugLayer::Sensors => Color32::from_rgb(45, 212, 191),
        DebugLayer::Aabb => Color32::from_rgb(240, 190, 80),
        DebugLayer::Joints => Color32::from_rgb(192, 132, 252),
    }
}

fn role_color(role: DebugLineRole) -> Color32 {
    layer_color(DebugLayer::from_role(role))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn status_labels_distinguish_unavailable_and_empty_connected() {
        assert_eq!(status_label(None), "Snapshot unavailable");
        assert_eq!(status_label(Some(&DebugWorkerStatus::Connected)), "Connected");
        assert_eq!(status_label(Some(&DebugWorkerStatus::Stopping)), "Stopping");
        assert_ne!(status_label(Some(&DebugWorkerStatus::Disconnected)), status_label(None));
    }
}
