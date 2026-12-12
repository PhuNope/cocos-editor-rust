//! Reusable read-only debugger window. Caller owns worker, polling,
//! visibility and session selection; this view never starts/stops a process.
use egui::{Align2, Color32, Context, FontId, Pos2, Sense, Stroke, Ui, vec2, pos2};
use crate::{
    application::physics_debug_session::{DebugLineRole, DebugPoint},
    infrastructure::physics_debug_worker::DebugWorkerStatus,
    presentation::{
        physics_debugger::{DebugLayer, PhysicsDebuggerViewModel, PreviewSettingsView},
        physics_debug_viewport::{DebugViewport, ViewportSize, clip_segment},
    },
};

#[derive(Default)]
pub struct PhysicsDebuggerWindow {
    camera: DebugViewport,
    #[cfg(test)]
    hitboxes: std::collections::BTreeMap<String, egui::Rect>,
}

impl PhysicsDebuggerWindow {
    pub fn show(&mut self, ctx: &Context, open: &mut bool, model: &mut PhysicsDebuggerViewModel) {
        egui::Window::new("Physics Debugger")
            .id(egui::Id::unique("physics-debugger-window"))
            .open(open).default_size(vec2(640., 420.))
            .show(ctx, |ui| self.ui(ui, model));
    }

    fn record(&mut self, _key: &str, response: egui::Response) -> egui::Response {
        #[cfg(test)]
        self.hitboxes.insert(_key.to_owned(), response.rect);
        response
    }

    pub fn ui(&mut self, ui: &mut Ui, model: &mut PhysicsDebuggerViewModel) {
        #[cfg(test)]
        self.hitboxes.clear();
        ui.horizontal_wrapped(|ui| {
            ui.strong(status_label(model.status()));
            ui.separator();
            ui.label(match model.sequence() {
                Some(sequence) => format!("Frame {sequence}"),
                None => "No frame".to_owned(),
            });
            ui.label(format!("{}/{} lines", model.visible_count(), model.stats().total()));
        });
        if let Some(DebugWorkerStatus::Failed(error)) = model.status() {
            ui.label(egui::RichText::new(format!("{error:?}")).color(Color32::LIGHT_RED));
        }
        ui.horizontal_wrapped(|ui| {
            if self.record("show-all", ui.button("Show all")).clicked() { model.settings_mut().set_all(true); }
            if self.record("hide-all", ui.button("Hide all")).clicked() { model.settings_mut().set_all(false); }
        });
        ui.horizontal_wrapped(|ui| {
            for layer in DebugLayer::ALL {
                let mut visible = model.settings().is_visible(layer);
                let count = model.stats().count(layer);
                let label = format!("{} ({count})", layer.label());
                if self.record(layer.label(), ui.checkbox(&mut visible, egui::RichText::new(label).color(layer_color(layer)))).changed() {
                    model.settings_mut().set_visible(layer, visible);
                }
            }
        });
        let mut fit = false;
        ui.horizontal_wrapped(|ui| {
            fit = self.record("fit", ui.add_enabled(model.visible_count() > 0, egui::Button::new("Fit visible"))).clicked();
            if self.record("reset", ui.button("Reset camera")).clicked() { self.camera.reset(); }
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

/// The registered debugger panel and the actual owned-session oracle use
/// this same read-only widget. Never label staged inputs as live solver state.
pub(crate) fn draw_preview_settings(ui: &mut Ui, settings: Option<&PreviewSettingsView>) {
    let Some(view) = settings else {
        ui.weak("Verified staged physics settings unavailable");
        return;
    };
    ui.strong("Verified staged physics settings");
    ui.weak("Preview inputs only; live solver state and current package bytes are not checked.");
    use crate::infrastructure::physics_debug_worker::SettingsDrift;
    match view.drift() {
        Some(SettingsDrift::Matching) => { ui.label("Project config matched at last check"); }
        Some(SettingsDrift::Changed) => {
            ui.label(egui::RichText::new("Project config changed; restart Preview to apply").color(Color32::YELLOW));
        }
        Some(SettingsDrift::Unavailable) | None => { ui.weak("Current project config comparison unavailable"); }
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(format!("Mode: {}", view.mode_label()));
        ui.label(format!("Backend: {}", view.backend().unwrap_or("Unavailable")));
        for (key, label) in [("capacity", "Body capacity"), ("solverSubsteps", "Solver substeps"), ("timeoutMs", "Timeout (ms)")] {
            ui.label(format!("{label}: {}", view.solver_setting(key).map(|n| n.to_string())
                .unwrap_or_else(|| "Unavailable".into())));
        }
    });
    egui::CollapsingHeader::new("Staged input fingerprints and collision matrix")
        .id_salt("physics-preview-settings-provenance").show(ui, |ui| {
            let proof = view.proof();
            for (label, digest) in [("Scene SHA-256", proof.scene_sha256()),
                ("Config SHA-256", proof.config_sha256()),
                ("Solver manifest SHA-256", proof.solver_manifest_sha256())] {
                ui.label(label);
                ui.monospace(digest);
            }
            ui.label("Collision matrix (staged)");
            match view.collision_matrix() {
                Some(value) => { ui.monospace(value.to_string()); }
                None => { ui.weak("Unavailable"); }
            }
        });
}

/// Same role colors and filtered immutable geometry as the independent
/// window. Scene origin/zoom are supplied by the existing scene camera.
pub(super) fn draw_scene_runtime_overlay(painter: &egui::Painter, rect: egui::Rect,
    model: &PhysicsDebuggerViewModel, origin: Pos2, zoom: f64) -> usize {
    let Some(size) = ViewportSize::new(f64::from(rect.width()), f64::from(rect.height())) else { return 0; };
    let local_origin = origin - rect.min;
    let project = |p: DebugPoint| DebugPoint {
        x: f64::from(local_origin.x) + p.x * zoom,
        y: f64::from(local_origin.y) - p.y * zoom,
    };
    let screen = |p: DebugPoint| pos2(rect.min.x + p.x as f32, rect.min.y + p.y as f32);
    let mut drawn = 0;
    if zoom.is_finite() && zoom > 0. && origin.x.is_finite() && origin.y.is_finite() {
        for line in model.visible_lines() {
            if let Some([a,b]) = clip_segment(project(line.from), project(line.to), size) {
                painter.line_segment([screen(a), screen(b)], Stroke::new(1.5, role_color(line.role)));
                drawn += 1;
            }
        }
    }
    let label = match model.sequence() {
        Some(sequence) => format!("Runtime physics · frame {sequence} · {} lines (associated snapshot)", model.visible_count()),
        None => format!("Runtime physics · {}", status_label(model.status())),
    };
    painter.text(rect.left_top() + vec2(8.,8.), Align2::LEFT_TOP, label,
        FontId::proportional(11.), Color32::from_rgb(100, 180, 255));
    drawn
}

fn status_label(status: Option<&DebugWorkerStatus>) -> &'static str {
    match status {
        None => "Snapshot unavailable",
        Some(DebugWorkerStatus::Starting) => "Starting",
        Some(DebugWorkerStatus::Building) => "Building physics preview",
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
    use crate::application::physics_debug_session::DebugLine;
    use crate::infrastructure::physics_debug_worker::DebugWorkerSnapshot;
    use egui::{Event, PointerButton, RawInput, Rect};
    use std::sync::Arc;

    struct Harness {
        gui: Context,
        window: PhysicsDebuggerWindow,
        model: PhysicsDebuggerViewModel,
    }

    impl Harness {
        fn new() -> Self {
            let mut model = PhysicsDebuggerViewModel::default();
            model.update(Some(DebugWorkerSnapshot {
                status: DebugWorkerStatus::Connected,
                sequence: Some(1),
                lines: Arc::from([
                    DebugLine { role: DebugLineRole::ColliderOutline,
                        from: DebugPoint { x: -10., y: 0. }, to: DebugPoint { x: 10., y: 0. } },
                    DebugLine { role: DebugLineRole::GeometryAabb,
                        from: DebugPoint { x: -20., y: -20. }, to: DebugPoint { x: 20., y: 20. } },
                ]),
            }));
            Self { gui: Context::default(), window: PhysicsDebuggerWindow::default(), model }
        }

        fn frame(&mut self, events: Vec<Event>) {
            let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 800.))),
                events, focused: true, ..Default::default() };
            let (window, model) = (&mut self.window, &mut self.model);
            let mut output = self.gui.run_ui(input, |ui| window.ui(ui, model));
            output.textures_delta.clear();
        }

        fn click(&mut self, key: &str) {
            self.frame(vec![]);
            self.frame(vec![]);
            let pos = self.window.hitboxes[key].center();
            self.frame(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                self.frame(vec![Event::PointerButton { pos, button: PointerButton::Primary,
                    pressed, modifiers: Default::default() }]);
            }
            self.frame(vec![]);
        }
    }

    #[test]
    fn actual_pointer_layer_filters_fit_reset_and_empty_frame() {
        let mut h = Harness::new();
        h.click("AABB");
        assert!(!h.model.settings().is_visible(DebugLayer::Aabb));
        assert_eq!(h.model.visible_count(), 1);
        h.click("fit");
        assert!(h.window.camera.scale() > 1.);
        h.click("reset");
        assert_eq!(h.window.camera.scale(), 1.);
        h.click("hide-all");
        assert_eq!(h.model.visible_count(), 0);
        h.click("fit"); // disabled: no visible bounds
        assert_eq!(h.window.camera.scale(), 1.);
        h.click("show-all");
        assert_eq!(h.model.visible_count(), 2);
        h.model.update(Some(DebugWorkerSnapshot { status: DebugWorkerStatus::Connected,
            sequence: Some(2), lines: Arc::from([]) }));
        h.frame(vec![]);
        assert_eq!(h.model.sequence(), Some(2));
        assert_eq!(h.model.visible_count(), 0);
        h.click("fit");
        assert_eq!(h.window.camera.scale(), 1.);
    }

    #[test]
    fn scene_overlay_clips_and_filters_using_shared_model() {
        let mut h = Harness::new();
        let render = |h: &Harness, origin: Pos2, zoom: f64| {
            let mut count = 0;
            let mut output = h.gui.run_ui(RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400., 300.))), ..Default::default() }, |ui| {
                let rect = Rect::from_min_size(pos2(20., 30.), vec2(200., 100.));
                count = draw_scene_runtime_overlay(&ui.painter_at(rect), rect, &h.model, origin, zoom);
            });
            output.textures_delta.clear();
            count
        };
        assert_eq!(render(&h, pos2(120., 80.), 1.), 2);
        h.click("AABB");
        assert_eq!(render(&h, pos2(120., 80.), 1.), 1);
        assert_eq!(render(&h, pos2(-1000., 80.), 1.), 0);
        assert_eq!(render(&h, pos2(120., 80.), f64::NAN), 0);
        h.model.update(Some(DebugWorkerSnapshot { status: DebugWorkerStatus::Connected,
            sequence: Some(2), lines: Arc::from([]) }));
        assert_eq!(render(&h, pos2(120., 80.), 1.), 0);
        h.model.clear();
        assert_eq!(render(&h, pos2(120., 80.), 1.), 0);
    }

    #[test]
    fn status_labels_distinguish_unavailable_and_empty_connected() {
        assert_eq!(status_label(None), "Snapshot unavailable");
        assert_eq!(status_label(Some(&DebugWorkerStatus::Connected)), "Connected");
        assert_eq!(status_label(Some(&DebugWorkerStatus::Building)), "Building physics preview");
        assert_eq!(status_label(Some(&DebugWorkerStatus::Stopping)), "Stopping");
        assert_ne!(status_label(Some(&DebugWorkerStatus::Disconnected)), status_label(None));
    }
}
