//! Dark egui theme (shared by the editor and the Dashboard) built from the profile's colours (estimated from the original's look; its
//! theme values live in encrypted code).

use egui::{Color32, Context, CornerRadius, Id, Stroke, Ui};

use crate::style::ThemeProfile;

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub fill: Color32,
    pub fill_emphasis: Color32,
    pub fill_important: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_weak: Color32,
    pub focus: Color32,
    pub selection: Color32,
    pub hover: Color32,
    pub icon: Color32,
    pub warn: Color32,
    pub error: Color32,
    pub info: Color32,
}

fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

impl Palette {
    pub fn from_profile(t: &ThemeProfile) -> Self {
        let focus = rgb(t.focus);
        Self {
            fill: rgb(t.fill),
            fill_emphasis: rgb(t.fill_emphasis),
            fill_important: rgb(t.fill_important),
            border: rgb(t.border),
            text: rgb(t.text),
            text_weak: rgb(t.text_weak),
            focus,
            selection: Color32::from_rgba_unmultiplied(focus.r(), focus.g(), focus.b(), 90),
            hover: Color32::from_rgba_unmultiplied(255, 255, 255, 14),
            icon: Color32::from_rgb(150, 180, 210),
            warn: rgb(t.warn),
            error: rgb(t.error),
            info: rgb(t.info),
        }
    }
}

const PALETTE_ID: &str = "editor-palette";

pub fn install(ctx: &Context, t: &ThemeProfile) {
    let p = Palette::from_profile(t);
    ctx.data_mut(|d| d.insert_temp(Id::unique(PALETTE_ID), p));
    ctx.set_visuals(egui::Visuals::dark());
    let mut style = (*ctx.global_style()).clone();
    let v = &mut style.visuals;
    v.panel_fill = p.fill;
    v.window_fill = p.fill;
    v.extreme_bg_color = Color32::from_rgb(26, 26, 26);
    v.faint_bg_color = p.fill_important;
    v.override_text_color = Some(p.text);
    v.selection.bg_fill = p.selection;
    v.selection.stroke = Stroke::new(1.0, p.focus);
    v.hyperlink_color = p.focus;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(60, 60, 60);
    v.widgets.inactive.bg_fill = Color32::from_rgb(60, 60, 60);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgb(72, 72, 72);
    v.widgets.active.weak_bg_fill = Color32::from_rgb(80, 80, 80);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(2);
    }
    style.spacing.item_spacing = egui::vec2(6.0, 4.0);
    style.spacing.interact_size.y = 20.0;
    for (_, f) in style.text_styles.iter_mut() {
        f.size = f.size.min(t.font_size + 2.0).max(t.font_size - 2.0);
    }
    ctx.set_global_style(style);
}

pub fn palette(ui: &Ui) -> Palette {
    palette_ctx(ui.ctx())
}

pub fn palette_ctx(ctx: &Context) -> Palette {
    ctx.data(|d| d.get_temp::<Palette>(Id::unique(PALETTE_ID))).unwrap_or_else(|| Palette::from_profile(&ThemeProfile::default()))
}

pub fn c32(c: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

/// Tree expand arrow drawn as a triangle (doesn't depend on font glyphs).
pub fn tree_arrow(painter: &egui::Painter, center: egui::Pos2, open: bool, color: Color32) {
    let s = 3.5;
    let pts = if open {
        vec![center + egui::vec2(-s, -s * 0.6), center + egui::vec2(s, -s * 0.6), center + egui::vec2(0.0, s * 0.8)]
    } else {
        vec![center + egui::vec2(-s * 0.6, -s), center + egui::vec2(s * 0.8, 0.0), center + egui::vec2(-s * 0.6, s)]
    };
    painter.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

/// A square button with a trash-can icon drawn as shapes (no font glyph needed); turns red
/// when hovered.
pub fn trash_button(ui: &mut Ui, size: f32, tooltip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::click());
    let pal = palette(ui);
    let hot = resp.hovered();
    if hot {
        ui.painter().rect_filled(rect, 4.0, pal.error.gamma_multiply(0.25));
    }
    let c = if hot { pal.error } else { pal.text_weak };
    let st = Stroke::new(1.4, c);
    let p = ui.painter();
    let o = rect.center();
    let s = size / 26.0;
    let v = |x: f32, y: f32| o + egui::vec2(x * s, y * s);
    // Lid, handle, body and two ribs.
    p.line_segment([v(-7.0, -5.0), v(7.0, -5.0)], st);
    p.line_segment([v(-2.5, -5.0), v(-2.5, -7.5)], st);
    p.line_segment([v(-2.5, -7.5), v(2.5, -7.5)], st);
    p.line_segment([v(2.5, -7.5), v(2.5, -5.0)], st);
    p.add(egui::Shape::closed_line(vec![v(-5.5, -3.5), v(5.5, -3.5), v(4.5, 7.5), v(-4.5, 7.5)], st));
    p.line_segment([v(-1.8, -1.0), v(-1.5, 5.0)], st);
    p.line_segment([v(1.8, -1.0), v(1.5, 5.0)], st);
    resp.on_hover_text(tooltip)
}

/// A "⋮" menu button (three vertical dots drawn as shapes, independent of fonts).
/// Drawn inside `rect` (sized to the title bar it sits in), or a small square in the layout.
pub fn kebab_menu<R>(ui: &mut Ui, rect: Option<egui::Rect>, id_salt: impl std::hash::Hash + std::fmt::Debug, add_contents: impl FnOnce(&mut Ui) -> R) -> egui::Response {
    let rect = rect.unwrap_or_else(|| ui.allocate_exact_size(egui::vec2(18.0, 18.0), egui::Sense::hover()).0);
    let resp = ui.interact(rect, egui::Id::unique(("kebab", id_salt)), egui::Sense::click()).on_hover_text("More");
    let pal = palette(ui);
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    if resp.hovered() || open {
        ui.painter().rect_filled(rect.shrink(1.0), 3.0, Color32::from_white_alpha(if open { 34 } else { 22 }));
    }
    let c = if resp.hovered() || open { pal.text } else { pal.text_weak };
    let gap = (rect.height() * 0.17).clamp(2.5, 4.0);
    for k in [-1.0, 0.0, 1.0] {
        ui.painter().circle_filled(rect.center() + egui::vec2(0.0, k * gap), 1.5, c);
    }
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(200.0);
        add_contents(ui)
    });
    resp
}
