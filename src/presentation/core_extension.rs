//! The editor's own features, contributed through the public extension API: built-in panels,
//! property drawers, scene drawers and a few custom component inspectors written in Rust.
//! (Components, templates, menus and shortcuts come from the built-in JSON manifest.)

use std::rc::Rc;

use egui::{Align2, Color32, FontId, Painter, Pos2, Stroke, Ui};

use crate::domain::{Value, ValueKind, Vec2};
use crate::extension::api::{ComponentEditor, ComponentView, SceneDraw, SceneDrawer};
use crate::extension::model::DockHint;
use crate::extension::registry::{EditorExtension, ExtensionHost, ExtensionInfo};
use crate::infrastructure::loader;
use crate::presentation::drawers::*;
use crate::presentation::panels::build::BuildPanel;
use crate::presentation::panels::game::GamePanel;
use crate::presentation::panels::settings::{SettingsPanel, ShortcutsPanel};
use crate::presentation::panels::{assets::AssetsPanel, console::ConsolePanel, extensions::*, hierarchy::HierarchyPanel, inspector::InspectorPanel, scene::ScenePanel};

pub struct CoreExtension;

/// Composition root variant supplying the same session to Scene View.
pub struct CoreExtensionWithDebugger(pub crate::presentation::physics_debug_session_owner::SharedPhysicsDebugger);

impl EditorExtension for CoreExtensionWithDebugger {
    fn info(&self) -> ExtensionInfo { CoreExtension.info() }
    fn activate(&self, h: &mut ExtensionHost) { activate_core(h, Some(self.0.clone())); }
}

impl EditorExtension for CoreExtension {
    fn info(&self) -> ExtensionInfo {
        ExtensionInfo {
            name: "core".into(),
            title: "Editor Core".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            author: "built-in".into(),
            description: "Panels, property drawers, scene drawers and inspectors written in Rust.".into(),
            origin: "compiled in".into(),
            builtin: true,
            ..Default::default()
        }
    }

    fn activate(&self, h: &mut ExtensionHost) { activate_core(h, None); }
}

fn activate_core(h: &mut ExtensionHost, runtime_debugger: Option<crate::presentation::physics_debug_session_owner::SharedPhysicsDebugger>) {
        h.register_panel("hierarchy", "Hierarchy", DockHint::Left, Rc::new(|| Box::new(HierarchyPanel::default())));
        h.register_panel("assets", "Assets", DockHint::Left, Rc::new(|| Box::new(AssetsPanel::default())));
        h.register_panel("scene-safety", "Scene Safety", DockHint::Float,
        Rc::new(|| Box::new(crate::presentation::panels::scene_safety::SceneSafetyPanel::default())));
    h.register_panel("asset-identity","Asset Identity",DockHint::Float,
        Rc::new(||Box::new(crate::presentation::panels::asset_identity::AssetIdentityPanel::default())));
    h.register_panel("asset-bundles","Asset Bundles",DockHint::Float,
        Rc::new(||Box::new(crate::presentation::panels::asset_bundles::BundlePanel::default())));
    h.register_panel("addressables","Addressables",DockHint::Float, Rc::new(||Box::new(crate::presentation::panels::addressables::AddressablesPanel::default())));
    h.register_panel("asset-import","Import Queue",DockHint::Float,
        Rc::new(||Box::new(crate::presentation::panels::asset_import::AssetImportPanel::default())));
    h.register_panel("reusable-content","Reusable Content",DockHint::Float,
        Rc::new(||Box::new(crate::presentation::panels::reusable_content::ReusableContentPanel::default())));
    h.register_panel("hierarchy-batch","Batch Hierarchy Edit",DockHint::Float,
        Rc::new(||Box::new(crate::presentation::panels::hierarchy_batch::HierarchyBatchPanel::default())));
    h.register_panel("tile-authoring","TileSet / TileMap",DockHint::Float,
        Rc::new(||Box::new(crate::presentation::panels::tile_authoring::TilePanel::default())));
    h.register_panel("scene-documents", "Scene Documents", DockHint::Float,
        Rc::new(|| Box::new(crate::presentation::panels::scene_documents::SceneDocumentsPanel::default())));
    h.register_panel("scene", "Scene", DockHint::Center, Rc::new(move || Box::new(ScenePanel::with_runtime_debugger(runtime_debugger.clone()))));
        h.register_panel("console", "Console", DockHint::Bottom, Rc::new(|| Box::new(ConsolePanel::default())));
        h.register_panel("inspector", "Inspector", DockHint::Right, Rc::new(|| Box::new(InspectorPanel::default())));
        h.register_panel("extensions", "Extension Manager", DockHint::Bottom, Rc::new(|| Box::new(ExtensionsPanel::default())));
        h.register_panel("history", "History", DockHint::Bottom, Rc::new(|| Box::new(HistoryPanel)));
        h.register_panel("layout-import", "Import Viewer Layout", DockHint::Float,
            Rc::new(|| Box::new(crate::presentation::panels::layout_import::LayoutImportPanel::default())));
        h.register_panel("layout-export", "Export Viewer Layout", DockHint::Float,
            Rc::new(|| Box::new(crate::presentation::panels::layout_export::LayoutExportPanel::default())));
        // Settings windows open floating, like Unity's.
        h.register_panel("preferences", "Preferences", DockHint::Float, Rc::new(|| Box::new(SettingsPanel::new("preferences", loader::default_profile()))));
        h.register_panel("project-settings", "Project Settings", DockHint::Float, Rc::new(|| Box::new(SettingsPanel::new("project-settings", loader::default_profile()))));
        h.register_panel("physics-matrix", "Physics Collision Matrix", DockHint::Float,
            Rc::new(|| Box::new(crate::presentation::panels::physics_matrix::PhysicsMatrixPanel::default())));
        h.register_panel("physics-group-names", "Physics Group Names", DockHint::Float,
            Rc::new(|| Box::new(crate::presentation::panels::physics_group_names::PhysicsGroupNamesPanel::default())));
        h.register_panel("scene-3d", "Scene 3D", DockHint::Center, Rc::new(|| Box::new(crate::presentation::panels::scene3d::Scene3dPanel::default())));
        h.register_panel("game", "Game", DockHint::Center, Rc::new(|| Box::new(GamePanel::default())));
        h.register_panel("audio-mixer","Audio Mixer",DockHint::Float,Rc::new(||Box::new(crate::presentation::panels::audio_mixer::AudioMixerPanel::default())));
        h.register_panel("runtime-systems","Runtime Systems",DockHint::Float,Rc::new(||Box::new(crate::presentation::panels::runtime_systems::RuntimeSystemsPanel::default())));
        h.register_panel("rendering-authoring","Rendering Authoring",DockHint::Float,Rc::new(||Box::new(crate::presentation::panels::rendering_authoring::RenderingAuthoringPanel::default())));
        h.register_panel("ui-authoring","UI Authoring",DockHint::Float,Rc::new(||Box::new(crate::presentation::panels::ui_authoring::UiAuthoringPanel::default())));
        h.register_panel("animation","Animation",DockHint::Bottom,Rc::new(||Box::new(crate::presentation::panels::animation::AnimationPanel::default())));
        h.register_panel("remote-inspector","Remote Inspector",DockHint::Right,Rc::new(||Box::new(crate::presentation::panels::game_debug::RemoteInspectorPanel::default())));
        h.register_panel("game-profiler","Game Profiler",DockHint::Bottom,Rc::new(||Box::new(crate::presentation::panels::game_debug::GameProfilerPanel::default())));
        h.register_panel("project-git","Project Git",DockHint::Float,Rc::new(||Box::new(crate::presentation::panels::project_git::ProjectGitPanel::default())));
        h.register_panel("production-readiness","Production Readiness",DockHint::Float,Rc::new(||Box::new(crate::presentation::panels::production_readiness::ProductionReadinessPanel::default())));
        h.register_panel("advanced-tools","Advanced Authoring",DockHint::Float,Rc::new(||Box::new(crate::presentation::panels::advanced_tools::AdvancedToolsPanel::default())));
        h.register_panel("project-health","Project Health",DockHint::Float,Rc::new(||Box::new(crate::presentation::panels::project_health::ProjectHealthPanel::default())));
        h.register_panel("build", "Build", DockHint::Float, Rc::new(|| Box::new(BuildPanel::default())));
        h.register_panel("feature-build-profiles","Feature Build Profiles",DockHint::Float,Rc::new(||Box::new(crate::presentation::panels::feature_build_profiles::FeatureBuildProfilesPanel::default())));
        h.register_panel("shortcuts", "Shortcuts", DockHint::Float, Rc::new(|| Box::new(ShortcutsPanel::default())));

        h.register_kind_drawer(ValueKind::Bool, Rc::new(BoolDrawer));
        h.register_kind_drawer(ValueKind::Int, Rc::new(NumberDrawer));
        h.register_kind_drawer(ValueKind::Float, Rc::new(NumberDrawer));
        h.register_kind_drawer(ValueKind::String, Rc::new(StringDrawer));
        h.register_kind_drawer(ValueKind::Vec2, Rc::new(Vec2Drawer));
        h.register_kind_drawer(ValueKind::Vec3, Rc::new(Vec3Drawer));
        h.register_kind_drawer(ValueKind::Color, Rc::new(ColorDrawer));
        h.register_kind_drawer(ValueKind::Enum, Rc::new(EnumDrawer));
        h.register_kind_drawer(ValueKind::Asset, Rc::new(AssetDrawer));
        h.register_kind_drawer(ValueKind::Node, Rc::new(NodeRefDrawer));
        h.register_kind_drawer(ValueKind::Array, Rc::new(ArrayDrawer));
        h.register_kind_drawer(ValueKind::Object, Rc::new(ObjectDrawer));
        h.register_drawer("slider", Rc::new(SliderDrawer));
        h.register_drawer("angle", Rc::new(AngleDrawer));
        h.register_drawer("layer-mask", Rc::new(BitmaskDrawer));
        h.register_drawer("curve", Rc::new(crate::presentation::drawers::curves::CurveDrawer));
        h.register_drawer("gradient", Rc::new(crate::presentation::drawers::curves::GradientDrawer));
        h.register_drawer(crate::application::physics_inspection::COLLISION_GROUP_DRAWER, Rc::new(CollisionGroupDrawer));

        h.register_scene_drawer("cc.Canvas", Rc::new(CanvasFrame));
        h.register_scene_drawer("cc.Sprite", Rc::new(SpriteDrawer));
        h.register_scene_drawer("cc.Label", Rc::new(LabelDrawer));
        h.register_scene_drawer("cc.Graphics", Rc::new(GraphicsDrawer));
        h.register_scene_drawer("cc.Camera", Rc::new(IconDrawer("🎥")));
        h.register_scene_drawer("cc.DirectionalLight", Rc::new(IconDrawer("☀")));
        h.register_scene_drawer("cc.ParticleSystem2D", Rc::new(ParticleDrawer));
        h.register_scene_drawer("cc.Widget", Rc::new(WidgetGizmo));
        crate::presentation::panels::scene3d_gizmos::register(h);

        h.register_component_editor("cc.UITransform", Rc::new(AnchorPresets));
        h.register_component_editor("cc.Label", Rc::new(LabelPreview));
}

// ---- scene drawers ----------------------------------------------------------------------------

fn color_of(d: &SceneDraw, key: &str) -> Color32 {
    let c = d.component.get(key).and_then(Value::as_color).unwrap_or_default();
    let mut col = Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a);
    if !d.active {
        col = col.gamma_multiply(0.35);
    }
    col
}

/// The design-resolution frame of a Canvas.
struct CanvasFrame;
impl SceneDrawer for CanvasFrame {
    fn draw(&self, p: &Painter, d: &SceneDraw) {
        let c = d.rect_corners((1280.0, 720.0));
        p.add(egui::Shape::closed_line(c.to_vec(), Stroke::new(1.5, Color32::from_rgb(160, 110, 230))));
        p.text(c[3] + egui::vec2(4.0, -2.0), Align2::LEFT_BOTTOM, &d.node.name, FontId::proportional(11.0), Color32::from_rgb(160, 110, 230));
    }
    fn editor_only(&self) -> bool {
        true
    }
}

struct SpriteDrawer;
impl SceneDrawer for SpriteDrawer {
    fn draw(&self, p: &Painter, d: &SceneDraw) {
        let c = d.rect_corners((40.0, 40.0));
        let tint = color_of(d, "color");
        let tex = d.component.get("spriteFrame").and_then(|v| if let Value::Asset(Some(u)) = v { Some(u.clone()) } else { None }).and_then(|u| texture(p.ctx(), &u, d));
        match tex {
            Some(t) => {
                let mut mesh = egui::Mesh::with_texture(t);
                let uv = [Pos2::new(0.0, 1.0), Pos2::new(1.0, 1.0), Pos2::new(1.0, 0.0), Pos2::new(0.0, 0.0)];
                for (pt, uv) in c.iter().zip(uv) {
                    mesh.vertices.push(egui::epaint::Vertex { pos: *pt, uv, color: tint });
                }
                mesh.add_triangle(0, 1, 2);
                mesh.add_triangle(0, 2, 3);
                p.add(mesh);
            }
            None => {
                p.add(egui::Shape::convex_polygon(c.to_vec(), tint, Stroke::NONE));
            }
        }
    }
}

fn texture(ctx: &egui::Context, uuid: &str, d: &SceneDraw) -> Option<egui::TextureId> {
    let key = egui::Id::unique(("scene-tex", uuid));
    if let Some(t) = ctx.data(|m| m.get_temp::<Option<egui::TextureHandle>>(key)) {
        return t.map(|t| t.id());
    }
    let handle = (d.asset_path)(uuid).and_then(|path| image::open(path).ok()).map(|img| {
        let rgba = img.thumbnail(1024, 1024).to_rgba8();
        let ci = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw());
        ctx.load_texture(format!("scene:{uuid}"), ci, egui::TextureOptions::LINEAR)
    });
    let id = handle.as_ref().map(|h| h.id());
    ctx.data_mut(|m| m.insert_temp(key, handle));
    id
}

struct LabelDrawer;
impl SceneDrawer for LabelDrawer {
    fn draw(&self, p: &Painter, d: &SceneDraw) {
        let text = d.component.get("string").and_then(Value::as_str).unwrap_or("").to_owned();
        let size = d.component.get("fontSize").and_then(Value::as_f64).unwrap_or(40.0) as f32;
        let h_align = d.component.get("horizontalAlign").and_then(Value::as_f64).unwrap_or(1.0) as i32;
        let c = d.rect_corners((text.chars().count() as f64 * size as f64 * 0.6, size as f64 * 1.2));
        let center = Pos2::new((c[0].x + c[2].x) / 2.0, (c[0].y + c[2].y) / 2.0);
        let (pos, align) = match h_align {
            0 => (Pos2::new(c[0].x.min(c[2].x), center.y), Align2::LEFT_CENTER),
            2 => (Pos2::new(c[0].x.max(c[2].x), center.y), Align2::RIGHT_CENTER),
            _ => (center, Align2::CENTER_CENTER),
        };
        let px = (size * d.zoom * d.world.d.abs().max(0.01) as f32).clamp(2.0, 400.0);
        p.text(pos, align, text, FontId::proportional(px), color_of(d, "color"));
    }
}

/// `cc.Graphics` here draws a filled shape described by its properties (rect or circle).
struct GraphicsDrawer;
impl SceneDrawer for GraphicsDrawer {
    fn draw(&self, p: &Painter, d: &SceneDraw) {
        let shape = d.component.get("shape").and_then(Value::as_f64).unwrap_or(0.0) as i32;
        let fill = color_of(d, "fillColor");
        let line = d.component.get("lineWidth").and_then(Value::as_f64).unwrap_or(2.0) as f32 * d.zoom;
        let stroke = Stroke::new(line, color_of(d, "strokeColor"));
        let c = d.rect_corners((100.0, 100.0));
        if shape == 1 {
            let center = Pos2::new((c[0].x + c[2].x) / 2.0, (c[0].y + c[2].y) / 2.0);
            let r = (c[0].distance(c[1]).min(c[1].distance(c[2]))) / 2.0;
            p.circle(center, r, fill, stroke);
        } else {
            p.add(egui::Shape::convex_polygon(c.to_vec(), fill, stroke));
        }
    }
}

struct IconDrawer(&'static str);
impl SceneDrawer for IconDrawer {
    fn draw(&self, p: &Painter, d: &SceneDraw) {
        let at = (d.to_screen)(d.world.apply(Vec2::new(0.0, 0.0)));
        let col = if d.selected { Color32::from_rgb(255, 200, 80) } else { Color32::from_rgb(220, 220, 220) };
        p.circle_filled(at, 11.0, Color32::from_black_alpha(120));
        p.text(at, Align2::CENTER_CENTER, self.0, FontId::proportional(13.0), col);
    }
    fn editor_only(&self) -> bool {
        true
    }
}

struct ParticleDrawer;
impl SceneDrawer for ParticleDrawer {
    fn draw(&self, p: &Painter, d: &SceneDraw) {
        let at = (d.to_screen)(d.world.apply(Vec2::new(0.0, 0.0)));
        let col = color_of(d, "startColor");
        let n = d.component.get("totalParticles").and_then(Value::as_f64).unwrap_or(150.0).clamp(0.0, 400.0) as usize;
        let spread = d.component.get("posVar").and_then(Value::as_vec2).unwrap_or(Vec2::new(40.0, 40.0));
        // Deterministic scatter so the picture doesn't flicker.
        let mut seed = 0x9e3779b9u32 ^ d.node.id.0 as u32;
        let mut rnd = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed as f32 / u32::MAX as f32) * 2.0 - 1.0
        };
        for _ in 0..n / 3 {
            let o = egui::vec2(rnd() * spread.x as f32, rnd() * spread.y as f32) * d.zoom;
            p.circle_filled(at + o, 2.0, col.gamma_multiply(0.7));
        }
    }
}

/// Shows a Widget's alignment edges when its node is selected.
struct WidgetGizmo;
impl SceneDrawer for WidgetGizmo {
    fn draw(&self, p: &Painter, d: &SceneDraw) {
        let c = d.rect_corners((100.0, 100.0));
        let col = Color32::from_rgb(90, 200, 160);
        let flags = ["isAlignTop", "isAlignBottom", "isAlignLeft", "isAlignRight"];
        let edges = [(c[3], c[2]), (c[0], c[1]), (c[0], c[3]), (c[1], c[2])];
        for (f, (a, b)) in flags.iter().zip(edges) {
            if d.component.get(f).and_then(Value::as_bool).unwrap_or(false) {
                p.line_segment([a, b], Stroke::new(3.0, col));
            }
        }
    }
    fn only_when_selected(&self) -> bool {
        true
    }
}

// ---- Rust component inspectors ----------------------------------------------------------------

/// UITransform footer: a 3×3 grid of anchor presets.
struct AnchorPresets;
impl ComponentEditor for AnchorPresets {
    fn footer(&self, ui: &mut Ui, view: &mut ComponentView) {
        let cur = view.value("anchorPoint").and_then(|v| v.as_vec2()).unwrap_or(Vec2::new(0.5, 0.5));
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new("Anchor presets").small().weak());
            egui::Grid::new("anchor-grid").spacing([2.0, 2.0]).show(ui, |ui| {
                for y in [1.0, 0.5, 0.0] {
                    for x in [0.0, 0.5, 1.0] {
                        let on = (cur.x - x).abs() < 1e-6 && (cur.y - y).abs() < 1e-6;
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::click());
                        let col = if on { ui.visuals().selection.stroke.color } else if resp.hovered() { Color32::LIGHT_GRAY } else { Color32::GRAY };
                        let r = rect.shrink(3.0);
                        if on {
                            ui.painter().rect_filled(r, 1.0, col);
                        } else {
                            ui.painter().rect_stroke(r, 1.0, Stroke::new(1.0, col), egui::StrokeKind::Inside);
                        }
                        if resp.on_hover_text(format!("({x}, {y})")).clicked() {
                            view.set("anchorPoint", Value::Vec2(Vec2::new(x, y)));
                        }
                    }
                    ui.end_row();
                }
            });
        });
    }
}

/// Label header: a live preview of the text in its colour.
struct LabelPreview;
impl ComponentEditor for LabelPreview {
    fn header(&self, ui: &mut Ui, view: &mut ComponentView) {
        let text = view.value("string").and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default();
        let c = view.value("color").and_then(|v| v.as_color()).unwrap_or_default();
        let frame = egui::Frame::new().fill(Color32::from_gray(30)).inner_margin(6.0).corner_radius(3.0);
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(if text.is_empty() { "(empty)".into() } else { text }).size(16.0).color(Color32::from_rgb(c.r, c.g, c.b)));
        });
    }
}
