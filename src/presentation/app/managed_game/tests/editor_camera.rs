use super::*;

use crate::{
    application::{
        commands::{NodeField, SetNodeField},
        managed_game_lifecycle::CameraFrame,
    },
    domain::Vec3,
    infrastructure::{
        game_runtime_stage::{ManagedGameProfile, generic_camera_snapshot},
        scene_export::{export_scene, registry::ProjectRegistry},
    },
};
use sha2::{Digest, Sha256};

#[path = "material_stack_pixels.rs"]
mod material_stack_pixels;
#[path = "pilot_pixels.rs"]
mod pilot_pixels;
#[path = "mesh_layout_pixels.rs"]
mod mesh_layout_pixels;

const AURORA_ASSETS: [&str; 3] = ["aurora.mtl", "aurora.effect", "aurora.effect.meta"];
const PRISM_ASSETS: [&str; 6] = ["prism.mtl", "prism.effect", "prism.effect.meta", "prism.png",
    "chunks/prism.chunk", "chunks/flip.chunk"];

enum Shutdown { Stop, CloseWindow }

#[derive(Clone, Copy, PartialEq)]
enum Override { None, Solid, Ordered, Material, Prism, MaterialStack, RendererAsset }

#[test]
#[ignore = "requires Engine, Chromium and delegated Linux cgroup or Windows Job"]
fn actual_editor_camera_stop() {
    verify(Shutdown::Stop, ManagedGameProfile::SingleCamera, Override::None);
}

#[test]
#[ignore = "requires Engine, Chromium and delegated Linux cgroup or Windows Job"]
fn actual_editor_camera_window_close() {
    verify(Shutdown::CloseWindow, ManagedGameProfile::SingleCamera, Override::None);
}

#[test]
#[ignore = "requires Engine, Chromium and delegated Linux cgroup or Windows Job"]
fn actual_editor_camera_sprite() {
    verify(Shutdown::Stop, ManagedGameProfile::SingleSprite, Override::None);
}

#[test]
#[ignore = "requires Engine, Chromium and delegated Linux cgroup or Windows Job"]
fn actual_editor_camera_sprite_layers() {
    verify(Shutdown::Stop, ManagedGameProfile::SpriteStack, Override::None);
}

#[test]
#[ignore = "requires Engine, Chromium and delegated Linux cgroup or Windows Job"]
fn actual_editor_camera_render_objects() {
    verify(Shutdown::Stop, ManagedGameProfile::SpriteStack, Override::Solid);
}

#[test]
#[ignore = "requires Engine, Chromium and delegated Linux cgroup or Windows Job"]
fn actual_editor_camera_render_features() {
    verify(Shutdown::Stop, ManagedGameProfile::SpriteStack, Override::Ordered);
}

#[test]
#[ignore = "requires Engine, Chromium and delegated Linux cgroup or Windows Job"]
fn actual_editor_camera_material() {
    verify(Shutdown::Stop, ManagedGameProfile::SpriteStack, Override::Material);
}

#[test]
#[ignore = "requires Engine, Chromium and delegated Linux cgroup or Windows Job"]
fn actual_editor_camera_prism() {
    verify(Shutdown::Stop, ManagedGameProfile::SpriteStack, Override::Prism);
}

#[test]
#[ignore = "requires Engine, Chromium and delegated Linux cgroup or Windows Job"]
fn actual_editor_camera_material_stack() {
    verify(Shutdown::Stop, ManagedGameProfile::SpriteStack, Override::MaterialStack);
    verify(Shutdown::Stop, ManagedGameProfile::SpriteStack, Override::RendererAsset);
}

fn assert_signal(frame: &crate::application::managed_game_lifecycle::CameraFrame, profile: ManagedGameProfile, effect: Override) {
    if profile == ManagedGameProfile::SingleCamera { return; }
    // Locate both asymmetric halves, without reading a runtime position or assuming
    // a fixed viewport. The clear color and the Pilot contain neither reference color.
    let [width, height] = frame.size;
    if matches!(effect, Override::MaterialStack | Override::RendererAsset) {
        material_stack_pixels::verify_material_stack(width, &frame.rgba).unwrap();
        return;
    }
    let locate = |target: [u8; 3]| {
        let mut sum = (0usize, 0usize, 0usize);
        for (index, pixel) in frame.rgba.chunks_exact(4).enumerate() {
            if target.iter().zip(pixel).all(|(a, b)| a.abs_diff(*b) <= 5) {
                sum.0 += index % width;
                sum.1 += index / width;
                sum.2 += 1;
            }
        }
        assert!(sum.2 > 20, "Sprite reference color {target:?} missing, found {} pixels", sum.2);
        (sum.0 / sum.2, sum.1 / sum.2, sum.2)
    };
    let top = locate([220, 55, 235]);
    let bottom = locate([22, 245, 193]);
    if effect == Override::Prism {
        let yellow = locate([242, 231, 65]);
        let mint = locate([48, 235, 152]);
        assert!(top.0 < yellow.0 && bottom.0 < mint.0 && yellow.1 < mint.1);
        let area = yellow.2 + mint.2;
        assert!(area > 2 * top.2 && area < 4 * top.2);
        println!("Prism flipped detail left={top:?} yellow={yellow:?} mint={mint:?}");
        return;
    }
    if effect == Override::Material {
        let cyan = locate([45, 234, 255]);
        let pink = locate([255, 45, 234]);
        let blue = locate([36, 66, 149]);
        assert!(top.0 < cyan.0 && bottom.0 < pink.0 && cyan.0 < blue.0 && cyan.1 < pink.1);
        let area = cyan.2 + pink.2;
        assert!(area > 2 * top.2 && area < 4 * top.2, "Wrong Material coverage {area}");
        assert!(!frame.rgba.chunks_exact(4).any(|p| p[..3] == [255, 75, 158]));
        println!("Material pass 1 pixels left={top:?} cyan={cyan:?} pink={pink:?}");
        return;
    }
    if matches!(effect, Override::Solid | Override::Ordered) {
        // Signal is centered. Blue writes stencil on its right half only.
        // A missed alpha discard would color the entire half-quad.
        let overlay = if effect == Override::Ordered {
            assert!(!frame.rgba.chunks_exact(4).any(|p| p[..3] == [130, 255, 67]));
            locate([255, 90, 78])
        } else {
            locate([130, 255, 67])
        };
        let blue = locate([36, 66, 149]);
        let violet = locate([119, 72, 210]);
        assert!(top.1 < bottom.1 && violet.0 < top.0 && top.0 < overlay.0 && overlay.0 < blue.0);
        assert!(overlay.2 > 2 * top.2 && overlay.2 < 4 * top.2, "Unexpected mask area {overlay:?} vs {top:?}");
        assert!(!frame.rgba.chunks_exact(4).any(|p| p[..3] == [153, 70, 250]));
        println!("Render Objects pixels left={top:?} right={overlay:?} writer={blue:?}");
        return;
    }
    let right = locate([153, 70, 250]);
    assert!(top.1 < bottom.1 && top.0 < right.0 && bottom.1 < height);
    if profile == ManagedGameProfile::SpriteStack {
        let mint = locate([23, 197, 184]);
        let violet = locate([119, 72, 210]);
        let blue = locate([36, 66, 149]);
        // The blue panel wins the overlap even though Violet comes later
        // in the scene. Mint has the highest numeric order but is behind both.
        assert!(violet.0 < top.0 && top.0 < blue.0 && blue.2 > violet.2,
            "Wrong Sprite overlap: violet={violet:?} blue={blue:?}");
        assert!(mint.0 > violet.0 && mint.0 < blue.0);
        println!("Camera layer pixels mint={mint:?} violet={violet:?} blue={blue:?}");
    }
    println!("Camera Sprite pixels {top:?} {bottom:?} {right:?}, Director {}", frame.director_frame);
}

fn scene_digest(app: &EditorApp) -> String {
    let ids = app.ctx.assets.iter().filter(|a| a.asset_type == "texture").map(|a| a.uuid.clone()).collect();
    let lowered = crate::infrastructure::game_renderer_asset::lower(&app.ctx.scene, &app.project_root, &app.ctx.assets).unwrap();
    let scene = crate::infrastructure::game_render_objects::export(&lowered, app.ctx.scene_url.as_deref().unwrap(),
        &crate::infrastructure::game_sprite::registry(ids)).unwrap();
    assert!(scene.warnings.is_empty());
    format!("{:x}", Sha256::digest(serde_json::to_vec_pretty(&scene.table).unwrap()))
}

fn click_camera(gui: &egui::Context, app: &mut EditorApp, control: &str) {
    let mut frame = |events| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440., 900.))),
            focused: true, events, ..Default::default()
        };
        let mut output = gui.run_ui(input, |ui| { ui.horizontal(|ui| app.camera_control(ui)); });
        output.textures_delta.clear();
    };
    frame(vec![]);
    frame(vec![]);
    let pos = gui.data(|d| d.get_temp::<egui::Rect>(egui::Id::unique(control))).unwrap().center();
    frame(vec![egui::Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(vec![egui::Event::PointerButton { pos, button: egui::PointerButton::Primary,
            pressed, modifiers: Default::default() }]);
    }
}

#[test]
fn sample_camera_uses_supported_profile_and_rejects_an_extra_component() {
    let mut sample = generic_camera_snapshot();
    sample.scene = serde_json::from_str(include_str!(concat!(env!("CARGO_MANIFEST_DIR"),
        "/sample-project/assets/scenes/runtime-camera.scene"))).unwrap();
    let profile = ManagedGameProfile::SingleCamera;
    profile.validate_scene(&sample).unwrap();
    let export = export_scene(&sample.scene, "db://assets/scenes/runtime-camera.scene",
        &ProjectRegistry::default()).unwrap();
    assert!(export.warnings.is_empty());
    let id = sample.scene.nodes().find(|n| n.component("cc.Camera").is_some()).unwrap().id;
    let node = sample.scene.node_mut(id).unwrap();
    let mut extra = node.components[0].clone();
    extra.type_id = "game.Player".into();
    node.components.push(extra);
    assert!(profile.validate_scene(&sample).is_err());
}

#[test]
fn camera_button_refuses_screenshot_and_invalid_scene_without_starting_work() {
    let (_root, gui, mut app) = editor();
    click_camera(&gui, &mut app, "camera-play");
    assert!(!app.ctx.runtime_reserved());
    app.screenshot = None;
    app.ctx.scene = crate::domain::Scene::new("No Camera");
    click_camera(&gui, &mut app, "camera-play");
    assert!(app.ctx.console.entries().iter().any(|e| e.text.contains("exactly one camera")));
    assert!(app.game.session().is_none() && app.ctx.camera_frame.is_none());
    assert!(!app.ctx.playing && !app.ctx.build_busy());
}

fn pointer(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary,
        pressed, modifiers: Default::default() }
}

fn key(key: egui::Key, pressed: bool) -> egui::Event {
    egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() }
}

#[test]
fn game_input_is_opt_in_and_escape_returns_control_to_the_editor() {
    use crate::{
        application::{camera_input::{CameraInput, CameraEvent, CameraKey},
            managed_game_lifecycle::{CameraFrame, ManagedGameLifecycle}},
        extension::api::{Panel, PanelEnv},
        presentation::panels::game::GamePanel,
    };
    let (_root, gui, mut app) = editor();
    let session = ManagedGameLifecycle::default().begin().unwrap();
    let queue = CameraInput::new(session);
    app.ctx.camera_input = Some(queue.clone());
    app.ctx.game_phase = Some(GameRuntimePhase::Running);
    app.ctx.camera_frame = Some(std::sync::Arc::new(CameraFrame {
        session, director_frame: 1,scene_pose_revision:None, size: [2, 1], rgba: std::sync::Arc::new(vec![255; 8]), projection: None,
    }));
    let mut panel = GamePanel::default();
    let mut draw = |events| {
        let mut out = gui.run_ui(egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(500., 500.))),
            events, focused: true, ..Default::default()
        }, |ui| panel.ui(ui, &mut PanelEnv { ctx: &mut app.ctx, reg: &app.reg, focused: true }));
        out.textures_delta.clear();
        app.ctx.camera_captured
    };
    draw(vec![]);
    draw(vec![]);
    let image = gui.data(|d| d.get_temp::<egui::Rect>(egui::Id::unique("camera-target"))).unwrap();
    let bar = image.center_top() - egui::vec2(0., 15.);
    let center = image.center();
    draw(vec![egui::Event::PointerMoved(bar)]);
    assert!(!draw(vec![pointer(bar, true), key(egui::Key::W, true)]));
    draw(vec![pointer(bar, false), key(egui::Key::W, false)]);
    assert!(queue.take().is_empty());
    draw(vec![egui::Event::PointerMoved(center)]);
    assert!(draw(vec![pointer(center, true)]));
    assert!(draw(vec![key(egui::Key::W, true)]));
    assert!(!draw(vec![key(egui::Key::Escape, true)]));
    assert_eq!(queue.take(), [
        CameraEvent::Button { x: 32768, y: 32768, down: true },
        CameraEvent::Key { code: CameraKey::KeyW, down: true },
        CameraEvent::Reset,
    ]);
}

type Painted = (u64, u64, egui::TextureId, [usize; 2], bool);
type Pixels = std::sync::Arc<Vec<u8>>;

fn draw_live(gui: &egui::Context, app: &mut EditorApp, events: Vec<egui::Event>, focused: bool) -> bool {
    app.project_checked = Instant::now();
    app.engine_checked = Instant::now();
    let mut out = gui.run_ui(egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440., 900.))),
        events, focused, ..Default::default()
    }, |ui| app.draw(ui));
    let painted = gui.data(|data| data.get_temp::<Painted>(egui::Id::unique("camera-painted")));
    if let Some((_, number, handle, _, true)) = painted {
        if out.textures_delta.set.iter().any(|(id, _)| *id == handle) {
            let frame = app.ctx.camera_frame.as_ref().unwrap();
            assert_eq!(frame.director_frame, number);
            gui.data_mut(|data| data.insert_temp(egui::Id::unique("pilot-pixels"), frame.rgba.clone()));
        }
    }
    out.textures_delta.clear();
    app.ctx.camera_captured
}

// The authored scene is static during the input proof. Keep the already-painted
// Pilot-off pixels, not runtime coordinates, as the immutable background.
struct PilotBackground {
    size: [usize; 2],
    rgba: Pixels,
}

impl PilotBackground {
    fn ship_center(&self, frame: &CameraFrame) -> Option<(f32, f32)> {
        assert_eq!(frame.size, self.size, "Pilot frame dimensions changed");
        pilot_pixels::ship_center(self.size, &frame.rgba, &self.rgba)
    }
}

fn await_pixels(gui: &egui::Context, app: &mut EditorApp, background: &PilotBackground,
    start: Instant, action: &str,
    accepted: impl Fn(Option<(f32, f32)>) -> bool) {
    let mut last = 0;
    let mut measured = Vec::new();
    loop {
        draw_live(gui, app, vec![], true);
        let frame = app.ctx.camera_frame.as_ref().expect("Camera failed during pilot demo");
        if frame.director_frame > last {
            last = frame.director_frame;
            let center = background.ship_center(frame);
            if measured.len() == 8 { measured.remove(0); }
            measured.push((last, center));
            if accepted(center) {
                let uploaded = gui.data(|data| data.get_temp::<Pixels>(egui::Id::unique("pilot-pixels")));
                assert!(uploaded.is_some_and(|pixels| Pixels::ptr_eq(&pixels, &frame.rgba)),
                    "Pilot pixels did not reach the Game texture for {action}");
                println!("Camera pilot {action} to Game View {}ms, Director {last}, pixels {center:?}",
                    start.elapsed().as_millis());
                return;
            }
        }
        assert!(start.elapsed() < Duration::from_secs(10),
            "Missing pilot response for {action}; last Director frames and cockpit centers: {measured:?}");
        thread::sleep(Duration::from_millis(20));
    }
}

fn toggle_pilot(gui: &egui::Context, app: &mut EditorApp, background: &PilotBackground, enabled: bool) {
    let pos = gui.data(|d| d.get_temp::<egui::Rect>(egui::Id::unique("camera-pilot"))).unwrap().center();
    draw_live(gui, app, vec![egui::Event::PointerMoved(pos)], true);
    draw_live(gui, app, vec![pointer(pos, true)], true);
    let start = Instant::now();
    draw_live(gui, app, vec![pointer(pos, false)], true);
    assert_eq!(app.ctx.camera_pilot, enabled);
    await_pixels(gui, app, background, start, if enabled { "enable" } else { "disable" }, |center| {
        if enabled { center.is_some_and(|(x,y)| (x-0.5).abs() < 0.08 && (y-0.5).abs() < 0.1) }
        else { center.is_none() }
    });
}

fn exercise_live_input(gui: &egui::Context, app: &mut EditorApp) {
    assert!(!app.ctx.camera_pilot);
    let frame = app.ctx.camera_frame.as_ref().expect("Pilot-off Game View frame");
    let background = PilotBackground { size: frame.size, rgba: frame.rgba.clone() };
    toggle_pilot(gui, app, &background, true);
    toggle_pilot(gui, app, &background, false);
    toggle_pilot(gui, app, &background, true);
    let target = gui.data(|d| d.get_temp::<egui::Rect>(egui::Id::unique("camera-target"))).unwrap();
    let point = |x: f32| egui::pos2(target.left() + target.width() * x, target.center().y);
    draw_live(gui, app, vec![egui::Event::PointerMoved(point(0.25))], true);
    let start = Instant::now();
    assert!(draw_live(gui, app, vec![pointer(point(0.25), true)], true));
    await_pixels(gui, app, &background, start, "click", |p| p.is_some_and(|(x,_)| (x-0.25).abs() < 0.08));
    let start = Instant::now();
    draw_live(gui, app, vec![egui::Event::PointerMoved(point(0.75))], true);
    await_pixels(gui, app, &background, start, "drag", |p| p.is_some_and(|(x,_)| (x-0.75).abs() < 0.08));
    // Keep the button held and alternate targets. A stale image cannot pass the next sample.
    for x in [0.3, 0.7].into_iter().cycle().take(12) {
        let start = Instant::now();
        assert!(draw_live(gui, app, vec![egui::Event::PointerMoved(point(x))], true));
        await_pixels(gui, app, &background, start, "sweep", |p| p.is_some_and(|(actual,_)| (actual-x).abs() < 0.08));
    }
    let start = Instant::now();
    assert!(draw_live(gui, app, vec![key(egui::Key::Space, true)], true));
    draw_live(gui, app, vec![key(egui::Key::Space, false)], true);
    await_pixels(gui, app, &background, start, "Space", |p| p.is_some_and(|(x,_)| (x-0.5).abs() < 0.08));
    let start = Instant::now();
    assert!(draw_live(gui, app, vec![key(egui::Key::W, true)], true));
    await_pixels(gui, app, &background, start, "W", |p| p.is_some_and(|(_,y)| y < 0.45));
    // Neither a mouse release nor a key release is submitted. Only loss
    // of focus may cause Cocos to observe both before the Stop request.
    assert!(!draw_live(gui, app, vec![], false));
    let deadline = Instant::now() + Duration::from_secs(12);
    let mut last = app.ctx.camera_frame.as_ref().unwrap().director_frame;
    for _ in 0..4 {
        loop {
            assert!(Instant::now() < deadline, "Camera stalled after input");
            assert!(app.poll_managed_game(), "Game input failed: {:?}", app.game.last_terminal());
            let current = app.ctx.camera_frame.as_ref().unwrap().director_frame;
            if current > last { last = current; break; }
            thread::sleep(Duration::from_millis(20));
        }
    }
}

fn copy_camera_assets(root: &std::path::Path, files: impl IntoIterator<Item = &'static str>) {
    let samples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("sample-project/assets");
    for file in files {
        let dest = root.join("assets").join(file);
        fs::create_dir_all(dest.parent().unwrap()).unwrap();
        fs::copy(samples.join(file), dest).unwrap();
    }
}

fn verify(shutdown: Shutdown, profile: ManagedGameProfile, effect: Override) {
    let (root, gui, mut app) = editor();
    let mut authored = generic_camera_snapshot();
    let mut source_files = Vec::new();
    if profile != ManagedGameProfile::SingleCamera {
        fs::write(root.0.join("assets/signal.png"), include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),
            "/sample-project/assets/signal.png"))).unwrap();
        let (name, data) = if profile == ManagedGameProfile::SpriteStack {
            fs::write(root.0.join("assets/panel.png"), include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),
                "/sample-project/assets/panel.png"))).unwrap();
            if matches!(effect, Override::Prism | Override::MaterialStack | Override::RendererAsset) {
                copy_camera_assets(&root.0, PRISM_ASSETS);
            }
            if matches!(effect, Override::Material | Override::MaterialStack | Override::RendererAsset) {
                copy_camera_assets(&root.0, AURORA_ASSETS);
            }
            if effect == Override::RendererAsset {
                copy_camera_assets(&root.0, ["mixed-material.renderer"]);
                ("runtime-renderer-asset.scene", include_str!(concat!(env!("CARGO_MANIFEST_DIR"),
                    "/sample-project/assets/scenes/runtime-renderer-asset.scene")))
            } else if effect == Override::MaterialStack {
                ("runtime-material-stack.scene", include_str!(concat!(env!("CARGO_MANIFEST_DIR"),
                    "/sample-project/assets/scenes/runtime-material-stack.scene")))
            } else if effect == Override::Prism {
                ("runtime-prism.scene", include_str!(concat!(env!("CARGO_MANIFEST_DIR"),
                    "/sample-project/assets/scenes/runtime-prism.scene")))
            } else if effect == Override::Material {
                ("runtime-sprite-material.scene", include_str!(concat!(env!("CARGO_MANIFEST_DIR"),
                    "/sample-project/assets/scenes/runtime-sprite-material.scene")))
            } else if effect == Override::Ordered {
                ("runtime-render-features.scene", include_str!(concat!(env!("CARGO_MANIFEST_DIR"),
                    "/sample-project/assets/scenes/runtime-render-features.scene")))
            } else if effect == Override::Solid {
                ("runtime-render-objects.scene", include_str!(concat!(env!("CARGO_MANIFEST_DIR"),
                    "/sample-project/assets/scenes/runtime-render-objects.scene")))
            } else {
                ("runtime-sprite-layers.scene", include_str!(concat!(env!("CARGO_MANIFEST_DIR"),
                    "/sample-project/assets/scenes/runtime-sprite-layers.scene")))
            }
        } else {
            ("runtime-sprite.scene", include_str!(concat!(env!("CARGO_MANIFEST_DIR"),
                "/sample-project/assets/scenes/runtime-sprite.scene")))
        };
        if matches!(effect, Override::MaterialStack | Override::RendererAsset) {
            let assets = root.0.join("assets");
            fs::create_dir_all(assets.join("scenes")).unwrap();
            fs::write(assets.join("scenes").join(name), data).unwrap();
            source_files = AURORA_ASSETS.into_iter().chain(PRISM_ASSETS)
                .chain(["signal.png", "panel.png"])
                .map(|file| assets.join(file))
                .chain([assets.join("scenes").join(name)])
                .chain((effect == Override::RendererAsset).then(|| assets.join("mixed-material.renderer")))
                .map(|path| {
                    let bytes = fs::read(&path).unwrap();
                    (path, bytes)
                })
                .collect();
        }
        app.ctx.refresh_assets();
        authored.scene = serde_json::from_str(data).unwrap();
        authored.scene_url = Some(format!("db://assets/scenes/{name}"));
        profile.validate_scene(&authored).unwrap();
        assert!(ManagedGameProfile::SingleCamera.validate_scene(&authored).is_err());
    }
    app.screenshot = None;
    app.ctx.scene = authored.scene;
    app.ctx.scene_url = authored.scene_url;
    app.ctx.profile.project.design_width = authored.design.0;
    app.ctx.profile.project.design_height = authored.design.1;
    app.ctx.history.clear();
    app.ctx.selection.clear();
    let expected = scene_digest(&app);
    click_camera(&gui, &mut app, "camera-play");
    let id = app.game.session().expect("Play Camera V2 must reserve an actual session");
    assert_eq!(app.game.phase(), Some(GameRuntimePhase::Building));
    assert!(app.game.ready_artifact().is_none());

    let camera = app.ctx.scene.nodes().find(|n| n.component("cc.Camera").is_some()).unwrap().id;
    app.ctx.execute(Box::new(SetNodeField::new(camera, NodeField::Position(Vec3::new(17., 9., 115.)))));
    let edited = scene_digest(&app);
    assert_ne!(expected, edited);
    let history = app.ctx.history.labels();
    assert!(app.ctx.history.is_dirty());

    let deadline = Instant::now() + Duration::from_secs(390);
    while app.game.phase() != Some(GameRuntimePhase::Running) {
        assert!(Instant::now() < deadline, "EditorApp Camera readiness deadline");
        assert!(app.poll_managed_game(), "Game ended before Running: {:?}", app.game.last_terminal());
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(app.game.session(), Some(id));
    assert_eq!(app.game.ready_artifact().unwrap().scene_sha256(), expected);
    assert_blocked(&mut app);
    let frame = app.ctx.camera_frame.as_ref().expect("Ready Camera frame");
    assert_eq!(frame.session, id);
    let size = frame.size;
    assert_eq!(frame.rgba.len(), size[0] * size[1] * 4);
    let pixel = if effect != Override::None { 0 } else { ((size[1] / 2) * size[0] + size[0] / 2) * 4 };
    assert_signal(frame, profile, effect);
    let center = &frame.rgba[pixel..pixel+4];
    assert!(center[2] > center[1] && center[1] > center[0] && center[3] == 255,
        "Expected the authored blue Camera clear, got {center:?}");
    // Verify three different post-bootstrap renders use the same egui texture.
    let mut texture = None;
    let mut renders = Vec::new();
    let mut previous_pixels: Option<Pixels> = None;
    let mut reused = 0;
    let paint_deadline = Instant::now() + Duration::from_secs(16);
    while renders.len() < 3 {
        assert!(Instant::now() < paint_deadline, "Live Camera frames stalled: {renders:?}");
        app.project_checked = Instant::now();
        app.engine_checked = Instant::now();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440., 900.))),
            ..Default::default()
        };
        let mut out = gui.run_ui(input, |ui| app.draw(ui));
        let painted = gui.data(|d| d.get_temp::<Painted>(egui::Id::unique("camera-painted")));
        if let Some((session, number, handle, dimensions, visible)) = painted {
            assert_eq!((session, dimensions, visible), (id.get(), size, true));
            assert_eq!(*texture.get_or_insert(handle), handle);
            if number > renders.last().copied().unwrap_or(0) {
                let live = app.ctx.camera_frame.as_ref().expect("Live Camera texture");
                assert_eq!(number, live.director_frame);
                assert_eq!(live.session, id);
                assert!(live.rgba[pixel+2] > live.rgba[pixel+1] && live.rgba[pixel+1] > live.rgba[pixel]);
                assert_signal(live, profile, effect);
                let same = previous_pixels.as_ref().is_some_and(|old| Pixels::ptr_eq(old, &live.rgba));
                let uploaded = out.textures_delta.set.iter().any(|(key, _)| *key == handle);
                assert_eq!(uploaded, !same);
                if same { reused += 1; }
                previous_pixels = Some(live.rgba.clone());
                renders.push(number);
            }
        }
        out.textures_delta.clear();
        thread::sleep(Duration::from_millis(25));
    }
    assert!(reused > 0, "Static Camera did not reuse its pixels");
    println!("Camera V2 Game View painted {}x{} for session {}, Director frames {renders:?}",
        size[0], size[1], id.get());

    exercise_live_input(&gui, &mut app);
    let deadline = Instant::now() + Duration::from_secs(20);
    match shutdown {
        Shutdown::Stop => {
            click_camera(&gui, &mut app, "camera-stop");
            assert_eq!(app.game.phase(), Some(GameRuntimePhase::Stopping));
            assert!(app.ctx.camera_frame.is_none());
            assert!(app.ctx.runtime_reserved() && app.game.ready_artifact().is_none());
            while app.poll_managed_game() {
                assert!(Instant::now() < deadline, "EditorApp Stop deadline");
                thread::sleep(Duration::from_millis(20));
            }
            assert_eq!(app.check_runtime_admission(), Ok(()));
        }
        Shutdown::CloseWindow => {
            app.ctx.post("preview", serde_json::json!({"target":"editor"}));
            assert_eq!(close_frame(&gui, &mut app, true), (true, false));
            assert!(app.game.ready_artifact().is_none() && app.ctx.camera_frame.is_none());
            while !close_frame(&gui, &mut app, false).1 {
                assert!(Instant::now() < deadline, "EditorApp close deadline");
                thread::sleep(Duration::from_millis(20));
            }
            assert!(std::iter::from_fn(|| app.ctx.next_message()).any(|m| m.name == "preview"));
            assert_eq!(app.check_runtime_admission(), Err(PreviewStartError::Closing));
        }
    }
    assert_eq!(app.game.last_terminal(), Some((id,
        GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))));
    assert!(app.game.session().is_none() && app.game.quarantine().is_none());
    assert!(!app.ctx.runtime_reserved() && !app.ctx.playing);
    assert!(app.ctx.camera_input.is_none() && !app.ctx.camera_captured && !app.ctx.camera_pilot);
    println!("Camera V2 Cocos input confirmed mouse and W press with focus-loss releases");
    for (path, before) in source_files {
        assert_eq!(fs::read(&path).unwrap(), before, "Play/Stop changed {path:?}");
    }
    assert_eq!(scene_digest(&app), edited);
    assert_eq!(app.ctx.history.labels(), history);
    assert!(app.ctx.history.is_dirty());
}

/// Native Play/Stop qualification on hosts that satisfy the production
/// containment contract. The detached stage test is deliberately separate.
#[test]
#[ignore = "requires Engine, Chromium and delegated Linux cgroup or Windows Job"]
fn actual_editor_camera_saved_layout() {
    verify_saved_layout(SavedLayoutEdit::Imported);
}

#[test]
#[ignore = "requires Engine, Chromium and delegated Linux cgroup or Windows Job"]
fn actual_editor_camera_native_selection_layout() {
    verify_saved_layout(SavedLayoutEdit::AlignY);
}

#[test]
#[ignore = "requires Engine, Chromium and delegated Linux cgroup or Windows Job"]
fn actual_editor_camera_native_pivot_gap() {
    verify_saved_layout(SavedLayoutEdit::GapY);
}

#[test]
#[ignore = "requires Engine, Chromium and delegated Linux cgroup or Windows Job"]
fn actual_editor_camera_native_mesh_bounds() {
    verify_saved_layout(SavedLayoutEdit::BoundsY);
}

#[test]
#[ignore = "requires Engine, Chromium and delegated Linux cgroup or Windows Job"]
fn actual_editor_camera_native_mesh_edge_gap() {
    verify_saved_layout(SavedLayoutEdit::EdgeGapX);
}

#[test]
#[ignore = "requires Engine, Chromium and delegated Linux cgroup or Windows Job"]
fn actual_editor_camera_native_mesh_distribute_edges() {
    verify_saved_layout(SavedLayoutEdit::DistributeEdgesX);
}

#[test]
#[ignore = "requires Engine, Chromium and delegated Linux cgroup or Windows Job"]
fn actual_editor_camera_native_mesh_group_center() {
    verify_saved_layout(SavedLayoutEdit::GroupCenterY);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SavedLayoutEdit { Imported, AlignY, GapY, BoundsY, EdgeGapX, DistributeEdgesX, GroupCenterY }

// The original two visible silhouettes have aggregate Y bounds [-8, 6.32].
// Target midpoint +1 => translate both by +1.84 (not align pivots).
const GROUP_CENTER_DELTA: f64 = 1. - (-8. + (2. + 6. * 0.72 + 8.) * 0.5);

fn verify_saved_layout(edit: SavedLayoutEdit) {
    use crate::infrastructure::layout_save_fixture::{LayoutSaveFixture, SCENE_URL};
    use crate::application::{Selection, layout_import::{SelectionLayoutAnchor, SelectionLayoutOperation, SelectionLayoutPlan}};
    let center_y = match edit { SavedLayoutEdit::Imported | SavedLayoutEdit::EdgeGapX | SavedLayoutEdit::DistributeEdgesX => -2., SavedLayoutEdit::AlignY => 2., SavedLayoutEdit::GapY => 0.5, SavedLayoutEdit::BoundsY => 2. - 6. * 0.72 + 6., SavedLayoutEdit::GroupCenterY => -2.+GROUP_CENTER_DELTA };
    let left_x = if edit==SavedLayoutEdit::EdgeGapX {
        1.5 - f64::from(3.6_f32) - 1.5 - f64::from(3.6_f32)*0.72
    } else { -9.25 };
    use crate::domain::NodeId;
    let fixture = LayoutSaveFixture::new();
    let open = |gui: &egui::Context| {
        let mut app = EditorApp::new(gui, Some(fixture.root().join("unused.png")), None, None,
            LaunchOptions { project: Some(fixture.root().to_owned()), initial_scene: Some(SCENE_URL.into()), ..Default::default() });
        LayoutSaveFixture::viewport(&mut app.ctx);
        app
    };
    let first_gui = egui::Context::default();
    let mut first = open(&first_gui);
    let (mut expected, mut saved) = fixture.apply_and_save(&mut first.ctx);
    if edit != SavedLayoutEdit::Imported {
        if edit==SavedLayoutEdit::DistributeEdgesX {
            // Bring the third owner back into the fixture camera using a
            // real authored command; retain the original asymmetric center.
            let right=Vec3::new(9.25,0.,0.);
            first.ctx.execute(Box::new(SetNodeField::new(NodeId(8),NodeField::Position(right))));
            expected.node_mut(NodeId(8)).unwrap().position=right;
            // Unequal outer widths: pivot spacing would put Center at zero
            // and cannot pass the two edge-gap assertions.
            let scale=Vec3::new(1.,0.72,0.72);
            first.ctx.execute(Box::new(SetNodeField::new(NodeId(8),NodeField::Scale(scale))));
            expected.node_mut(NodeId(8)).unwrap().scale=scale;
            first.ctx.save_scene();
            saved=fixture.bytes();
            first.ctx.selection.set(Selection::Nodes(vec![NodeId(8),NodeId(4),NodeId(6)]));
        } else {
            first.ctx.selection.set(Selection::Nodes(vec![NodeId(4), NodeId(6)]));
        }
        let op = match edit {
            SavedLayoutEdit::AlignY => SelectionLayoutOperation::AlignY,
            SavedLayoutEdit::GapY => SelectionLayoutOperation::GapY {gap:1.5,anchor:SelectionLayoutAnchor::End},
            SavedLayoutEdit::BoundsY => SelectionLayoutOperation::BoundsY {anchor:SelectionLayoutAnchor::Start},
            SavedLayoutEdit::EdgeGapX => SelectionLayoutOperation::EdgeGapX {gap:1.5,anchor:SelectionLayoutAnchor::End},
            SavedLayoutEdit::DistributeEdgesX => SelectionLayoutOperation::DistributeEdgesX,
            SavedLayoutEdit::GroupCenterY => SelectionLayoutOperation::GroupCenterY {target:1.},
            SavedLayoutEdit::Imported => unreachable!(),
        };
        let plan = SelectionLayoutPlan::prepare(&first.ctx, op).unwrap();
        let change_count=if edit==SavedLayoutEdit::GroupCenterY {2} else {1};
        assert_eq!(plan.changes().len(), change_count);
        assert_eq!(first.ctx.scene, expected);
        assert_eq!(fixture.bytes(), saved);
        assert_eq!(plan.apply(&mut first.ctx).unwrap(), change_count);
        assert_eq!(fixture.bytes(), saved, "Selection Apply is not Save Scene");
        if edit==SavedLayoutEdit::EdgeGapX {
            let actual=first.ctx.scene.node(NodeId(4)).unwrap().position.x;
            assert!((actual-left_x).abs()<1e-9);
            expected.node_mut(NodeId(4)).unwrap().position.x=actual;
        } else if edit==SavedLayoutEdit::DistributeEdgesX {
            let actual=first.ctx.scene.node(NodeId(6)).unwrap().position.x;
            assert!((actual+f64::from(3.6_f32)*(1.-0.72)*0.5).abs()<1e-9);
            expected.node_mut(NodeId(6)).unwrap().position.x=actual;
        } else if edit==SavedLayoutEdit::GroupCenterY {
            let left_y=first.ctx.scene.node(NodeId(4)).unwrap().position.y;
            let actual_center_y=first.ctx.scene.node(NodeId(6)).unwrap().position.y;
            assert!((left_y-(2.+GROUP_CENTER_DELTA)).abs()<1e-9);
            assert!((actual_center_y-center_y).abs()<1e-9);
            expected.node_mut(NodeId(4)).unwrap().position.y=left_y;
            expected.node_mut(NodeId(6)).unwrap().position.y=actual_center_y;
            // The entire translation is one history step and not a save.
            first.ctx.undo();
            assert_eq!(first.ctx.scene,serde_json::from_slice::<crate::domain::Scene>(&saved).unwrap());
            assert_eq!(fixture.bytes(),saved);
            first.ctx.redo();
        } else {
            expected.node_mut(NodeId(6)).unwrap().position.y = center_y;
        }
        assert_eq!(first.ctx.scene, expected);
        first.ctx.save_scene();
        assert!(!first.ctx.history.is_dirty());
        saved = fixture.bytes();
        assert_eq!(serde_json::from_slice::<crate::domain::Scene>(&saved).unwrap(), expected);
    }
    drop(first);
    // A new app, repository and graph (not the live scene after Apply).
    let gui = egui::Context::default();
    let mut app = open(&gui);
    let assert_reopened = |ctx: &crate::application::EditorContext| {
        if edit != SavedLayoutEdit::Imported {
            assert_eq!(ctx.scene_url.as_deref(), Some(SCENE_URL));
            assert_eq!(ctx.scene, expected);
            assert!(ctx.history.is_empty() && !ctx.history.is_dirty());
            assert!(ctx.selection.nodes().is_empty());
        } else {
            fixture.assert_reopened(ctx, &expected);
        }
    };
    assert_reopened(&app.ctx);
    if edit==SavedLayoutEdit::Imported{
        // Editor-only authoring controls must not suppress the actual
        // authored geometry in the built Game View. Existing exact palette
        // assertions below require both hidden/locked owners to render.
        assert!(app.ctx.set_editor_node_hidden(NodeId(4),true));
        assert!(app.ctx.set_editor_node_locked(NodeId(6),true));
        app.ctx.selection.select_node(NodeId(8));
        assert!(app.ctx.isolate_editor_selection());
        app.ctx.selection.clear();
        assert!(!app.ctx.editor_node_visible(NodeId(4)));
        assert!(!app.ctx.editor_node_visible(NodeId(6)));
        assert!(app.ctx.editor_node_locked(NodeId(6)));
        assert_eq!(app.ctx.capture_build_snapshot().scene,expected);
        assert_eq!(fixture.bytes(),saved);
        println!("GD3a editor-only hide/lock/isolate active before actual Camera Play");
    }
    app.screenshot = None;
    click_camera(&gui, &mut app, "camera-play");
    let id = app.game.session().expect("Play Camera V2 must reserve a real session");
    assert_eq!(app.game.phase(), Some(GameRuntimePhase::Building));
    let deadline = Instant::now() + Duration::from_secs(390);
    while app.game.phase() != Some(GameRuntimePhase::Running) {
        assert!(Instant::now() < deadline, "saved layout Camera readiness deadline");
        assert!(app.poll_managed_game(), "Camera ended before Running: {:?}", app.game.last_terminal());
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(app.game.session(), Some(id));
    assert!(app.game.ready_artifact().is_some());

    fn verify(frame: &CameraFrame, left_x: f64, center_y: f64, edit: SavedLayoutEdit) {
        let [width, height] = frame.size;
        assert_eq!(frame.rgba.len(), width * height * 4);
        let near = |p: &[u8], rgb: [u8; 3]| rgb.iter().zip(p).all(|(a,b)| a.abs_diff(*b) <= 5);
        let distribute=edit==SavedLayoutEdit::DistributeEdgesX;
        let center_x=if distribute {-f64::from(3.6_f32)*(1.-0.72)*0.5} else {1.5};
        let value=frame.projection.as_ref().expect("Missing measured fixture Camera projection");
        let projection=mesh_layout_pixels::Projection::parse(value,frame.size).unwrap();
        println!("Camera projection frame {}: {}",frame.director_frame,value);
        let project=|x,y|projection.project(x,y);
        let locate = |rgb, x: f64, y: f64, start:usize, end:usize| {
            let (mut sum_x, mut sum_y, mut count) = (0, 0, 0);
            for (i, p) in frame.rgba.chunks_exact(4).enumerate() {
                if i%width>=start && i%width<end && near(p, rgb) { sum_x += i % width; sum_y += i / width; count += 1; }
            }
            assert!(count > 40);
            let center = (sum_x as f64 / count as f64+0.5, sum_y as f64 / count as f64+0.5);
            let expected=project(x,y);
            assert!((center.0 - expected.0).abs() < height as f64 * 0.08);
            assert!((center.1 - expected.1).abs() < height as f64 * 0.08);
            center
        };
        let left_y=if edit==SavedLayoutEdit::GroupCenterY {2.+GROUP_CENTER_DELTA} else {2.};
        let left = locate([54, 113, 182], left_x, left_y,0,if distribute {width/2} else {width});
        let center = locate([54, 226, 182], center_x, center_y,0,width);
        assert!(left.0 < center.0);
        let expected_delta = project(center_x,center_y).1-project(left_x,left_y).1;
        assert!((center.1 - left.1 - expected_delta).abs() < height as f64 * 0.02,
            "Rendered pivot spacing Y must match the saved authored gap");
        if edit==SavedLayoutEdit::BoundsY {
            let b=mesh_layout_pixels::crystal_bounds(frame.size,&frame.rgba,&[(true,0,width),(false,0,width)]).unwrap();
            let y=project(left_x,2.-6.*0.72).1;
            let (a,c)=(b[0].max_y+1,b[1].max_y+1);
            println!("Bounds Y palette bottom {a} / {c}, projected {y:.2}");
            assert!(a.abs_diff(c)<=3 && (a as f64-y).abs()<=3. && (c as f64-y).abs()<=3.,"Aligned mesh min Y edges differ");
        }
        if edit==SavedLayoutEdit::EdgeGapX {
            let edges=mesh_layout_pixels::crystal_bounds(frame.size,&frame.rgba,&[(true,0,width),(false,0,width)]).unwrap();
            let (a,b)=(edges[0].max_x,edges[1].min_x);
            let expected_a=project(left_x+f64::from(3.6_f32)*0.72,2.).0;
            let expected_b=project(1.5-f64::from(3.6_f32),center_y).0;
            println!("Edge Gap frame {:?}: pixel boundaries {}..{b}, projected {expected_a:.2}..{expected_b:.2}",frame.size,a+1);
            assert!(((a+1) as f64-expected_a).abs()<=3. && (b as f64-expected_b).abs()<=3.,"Rendered mesh edge position mismatch");
            assert!(mesh_layout_pixels::verify_gap(a,b,expected_b-expected_a,3.),"Rendered mesh edge gap differs: {a}..{b}");
        }
        if edit==SavedLayoutEdit::GroupCenterY {
            let b=mesh_layout_pixels::crystal_bounds(frame.size,&frame.rgba,&[(true,0,width),(false,0,width)]).unwrap();
            // Absolute projected extrema as well as common translation:
            // reject moving only one mesh, aligning pivots, or centering the mean.
            let expected=[(left_y-6.*0.72,left_y+6.*0.72),(center_y-6.,center_y+6.)];
            for (bounds,&(min,max)) in b.iter().zip(&expected) {
                assert!((bounds.min_y as f64-project(0.,max).1).abs()<=3.
                    && ((bounds.max_y+1) as f64-project(0.,min).1).abs()<=3.,
                    "Unexpected group center silhouette {bounds:?}");
            }
            let top=b.iter().map(|v|v.min_y).min().unwrap();
            let bottom=b.iter().map(|v|v.max_y+1).max().unwrap();
            let center=(top as f64+bottom as f64)*0.5;
            println!("Group Center Y palette top {top}, bottom {bottom}, midpoint {center:.2}, projected {:.2}",project(0.,1.).1);
            assert!((center-project(0.,1.).1).abs()<=3.,"Rendered union midpoint differs");
        }
        if distribute {
            let right=locate([54,113,182],9.25,0.,width/2,width);
            assert!(center.0<right.0);
            let edges=mesh_layout_pixels::crystal_bounds(frame.size,&frame.rgba,&[(true,0,width/2),(false,0,width),(true,width/2,width)]).unwrap();
            let half=f64::from(3.6_f32);
            let expected=[(-9.25-half*0.72,-9.25+half*0.72),(center_x-half,center_x+half),(9.25-half,9.25+half)];
            for (b,&(x,y)) in edges.iter().zip(&expected) {
                assert!((b.min_x as f64-project(x,0.).0).abs()<=3. && ((b.max_x+1) as f64-project(y,0.).0).abs()<=3.,"Unexpected distribution silhouette {b:?}");
            }
            let gap=project(expected[1].0,0.).0-project(expected[0].1,0.).0;
            println!("Distribute Edges X frame {:?}: edges {edges:?}, expected gap {gap:.2}px",frame.size);
            assert!(mesh_layout_pixels::verify_gap(edges[0].max_x,edges[1].min_x,gap,3.));
            assert!(mesh_layout_pixels::verify_gap(edges[1].max_x,edges[2].min_x,gap,3.));
        } else {
            assert!(!frame.rgba.chunks_exact(4).enumerate().any(|(i,p)| i % width >= width.div_ceil(2) && near(p, [54,113,182])));
            let x = project(7.,0.).0 as usize;
            assert!(x < width);
            let y=project(7.,0.).1 as usize;
            assert!(y<height);
            let i = (y * width + x) * 4;
            assert!(near(&frame.rgba[i..i+4], [14,26,46]));
        }
    }
    // Retain just the fixture's first three decoded frames and matching
    // metrics; a pixel assertion must not prevent normal explicit Stop.
    let label=match edit {SavedLayoutEdit::Imported=>"imported",SavedLayoutEdit::AlignY=>"align-y",SavedLayoutEdit::GapY=>"gap-y",
        SavedLayoutEdit::BoundsY=>"bounds-y",SavedLayoutEdit::EdgeGapX=>"edge-gap-x",SavedLayoutEdit::DistributeEdgesX=>"distribute-edges-x",SavedLayoutEdit::GroupCenterY=>"group-center-y"};
    let mut pixel_failures=Vec::new();
    let mut observe=|frame:&CameraFrame| {
        if let Some(root)=std::env::var_os("COCOS_LAYOUT_EVIDENCE_DIR") {
            let root=std::path::PathBuf::from(root);
            assert!(root.is_absolute());
            std::fs::create_dir_all(&root).unwrap();
            let base=root.join(format!("{label}-{}",frame.director_frame));
            image::save_buffer(base.with_extension("png"),&frame.rgba,frame.size[0] as u32,frame.size[1] as u32,image::ColorType::Rgba8).unwrap();
            std::fs::write(base.with_extension("json"),serde_json::to_vec_pretty(&frame.projection).unwrap()).unwrap();
        }
        if std::panic::catch_unwind(std::panic::AssertUnwindSafe(||verify(frame,left_x,center_y,edit))).is_err() {
            pixel_failures.push(frame.director_frame);
        }
    };
    observe(app.ctx.camera_frame.as_ref().expect("ready frame"));
    let mut last = 0;
    let mut count = 0;
    let paint_deadline = Instant::now() + Duration::from_secs(16);
    while count < 2 {
        assert!(Instant::now() < paint_deadline, "saved layout Game View frames stalled");
        app.project_checked = Instant::now();
        app.engine_checked = Instant::now();
        let mut out = gui.run_ui(egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440., 900.))),
            ..Default::default()
        }, |ui| app.draw(ui));
        if let Some((session, number, _, size, visible)) = gui.data(|d| d.get_temp::<Painted>(egui::Id::unique("camera-painted"))) {
            assert_eq!(session, id.get());
            assert!(visible);
            if number > last {
                let frame = app.ctx.camera_frame.as_ref().unwrap();
                assert_eq!((frame.director_frame, frame.size), (number, size));
                observe(frame);
                last = number; count += 1;
            }
        }
        out.textures_delta.clear();
        thread::sleep(Duration::from_millis(25));
    }
    // The test host runs --editor-input-ci, which requires actual Cocos
    // mouse/W press and focus-loss releases before it can acknowledge Stop.
    // Use the same established Game View input exercise as the other gates.
    exercise_live_input(&gui, &mut app);
    click_camera(&gui, &mut app, "camera-stop");
    assert_eq!(app.game.phase(), Some(GameRuntimePhase::Stopping));
    assert!(app.ctx.camera_frame.is_none());
    let stop_deadline = Instant::now() + Duration::from_secs(20);
    while app.poll_managed_game() {
        assert!(Instant::now() < stop_deadline);
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(app.game.last_terminal(), Some((id, GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))));
    assert_eq!(app.check_runtime_admission(), Ok(()));
    assert!(app.game.quarantine().is_none());
    assert_reopened(&app.ctx);
    fixture.assert_unchanged(&saved);
    println!("Explicit input/blur and Stop/Join passed independently of pixel observations");
    assert!(pixel_failures.is_empty(),"Pixel verification failed on Director packets {pixel_failures:?}; explicit Stop/Join passed");
    if edit==SavedLayoutEdit::Imported {
        assert!(app.ctx.editor_node_hidden(NodeId(4))&&app.ctx.editor_node_locked(NodeId(6))&&app.ctx.editor_isolated());
        println!("GD3a actual Game View renders editor-hidden, locked and isolated-out authored meshes; Stop preserved editor flags");
    }
    if edit == SavedLayoutEdit::AlignY { println!("Native selection Align Y saved/reopened, equal rendered pivots and clean Stop verified"); }
    if edit == SavedLayoutEdit::GapY { println!("Native selection Gap Y 1.5 End saved/reopened, rendered spacing and clean Stop verified"); }
    if edit == SavedLayoutEdit::BoundsY { println!("Native mesh Bounds Y Start saved/reopened, equal silhouette edges and clean Stop verified"); }
    if edit == SavedLayoutEdit::EdgeGapX { println!("Native mesh Edge Gap X 1.5 End saved/reopened, actual silhouette gap and clean Stop verified"); }
    if edit == SavedLayoutEdit::DistributeEdgesX { println!("Native mesh Distribute Edges X saved/reopened, equal silhouette gaps and clean Stop verified"); }
    if edit == SavedLayoutEdit::GroupCenterY { println!("Native mesh Group Center Y saved/reopened, translated silhouette bounds and clean Stop verified"); }
    println!("Cold reopened layout painted twice, input/blur release verified, and stopped cleanly");
}

#[test]
#[ignore = "requires Engine, Chromium and Windows Job"]
fn actual_scene3d_separate_camera_both_projections(){
    use crate::application::scene3d::Projection;
    qualify_scene3d(&[(Projection::Perspective,false,false),(Projection::Orthographic,false,false)]);
}
#[test]
#[ignore = "requires Engine, Chromium and Windows Job"]
fn actual_scene3d_live_root_transform(){
    qualify_scene3d(&[(crate::application::scene3d::Projection::Orthographic,false,true)]);
}
#[test]
#[ignore = "requires Engine, Chromium and Windows Job"]
fn actual_scene3d_nested_parent_live_transform(){
    qualify_scene3d(&[(crate::application::scene3d::Projection::Orthographic,true,true)]);
}
fn qualify_scene3d(cases:&[(crate::application::scene3d::Projection,bool,bool)]){
    use crate::application::scene3d::{Projection,Stamp};
    use crate::infrastructure::layout_save_fixture::{LayoutSaveFixture,SCENE_URL};
    let fixture=LayoutSaveFixture::new();let gui=egui::Context::default();
    let mut app=EditorApp::new(&gui,Some(fixture.root().join("unused.png")),None,None,
        LaunchOptions{project:Some(fixture.root().to_owned()),initial_scene:Some(SCENE_URL.into()),..Default::default()});
    app.screenshot=None;let saved=fixture.bytes();
    let observe=|frame:&CameraFrame|{
        let [w,h]=frame.size;if frame.rgba.len()!=w*h*4{return false}
        let mut blue=[0usize;2];let mut green=0usize;let mut bg=0usize;
        for (i,p) in frame.rgba.chunks_exact(4).enumerate(){
            let near=|rgb:[u8;3]|rgb.iter().zip(p).all(|(a,b)|a.abs_diff(*b)<=5);
            if near([54,113,182]){blue[usize::from(i%w>=w/2)]+=1;}
            if near([54,226,182]){green+=1;}
            if near([14,26,46]){bg+=1;}
        }
        println!("Scene 3D Engine pixels blue L/R {blue:?} green {green} background {bg}");
        blue[0]>20&&blue[1]>20&&green>20&&bg>w*h/5
    };
    for &(projection,nested,live) in cases{
        if nested{
            let parent=app.ctx.scene.create_node(app.ctx.scene.root,"Parent",None).unwrap();
            app.ctx.scene.reparent(crate::domain::NodeId(6),parent,0).unwrap();
            let p=app.ctx.scene.node_mut(parent).unwrap();
            p.position=Vec3::new(0.5,0.,0.);p.rotation=Vec3::new(0.,0.,90.);p.scale=Vec3::new(2.,1.,1.);
            app.ctx.scene.node_mut(crate::domain::NodeId(6)).unwrap().position=Vec3::new(0.4,0.2,0.);
        }
        let original=app.ctx.scene.clone();
        let stamp=Stamp::capture(&app.ctx);let id=app.play_scene3d(gui.clone(),projection,stamp).unwrap();
        let deadline=Instant::now()+Duration::from_secs(390);
        while app.game.phase()!=Some(GameRuntimePhase::Running){
            assert!(Instant::now()<deadline,"Scene 3D readiness deadline");
            assert!(app.poll_managed_game(),"Scene 3D ended: {:?}",app.game.last_terminal());
            thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(app.game.session(),Some(id));assert!(app.game.ready_artifact().is_some());
        assert!(app.ctx.camera_frame.is_none()&&app.ctx.camera_input.is_none()&&app.ctx.game_phase.is_none());
        let ready=app.ctx.scene3d.as_ref().unwrap().accepted_frame(&app.ctx).unwrap();
        let valid_initial=observe(ready);
        // Compare actual jade-colored mesh pixels against CPU triangle selection
        // using the same full native frame and acknowledged projection.
        let check_pick=|s:&crate::application::scene3d::ViewSession,f:&CameraFrame|{
            use crate::application::scene3d_edit::{Viewport,pick};
            let v=Viewport::new(s.navigation,f.size).unwrap();
            let [w,h]=f.size;let mut count=0usize;let mut correct=0usize;
            for (i,p) in f.rgba.chunks_exact(4).enumerate().step_by(7){
                if [54u8,226,182].iter().zip(p).all(|(a,b)|a.abs_diff(*b)<=5){
                    count+=1;
                    let uv=[(i%w)as f64/w as f64+0.5/w as f64,(i/w)as f64/h as f64+0.5/h as f64];
                    if pick(&s.capture.geometry,v,uv)==Some(crate::domain::NodeId(6)){correct+=1;}
                }
            }
            println!("GD7c.1 native jade selection pixels {correct}/{count}");
            assert!(count>20&&correct*100>=count*85,"CPU picking disagrees with actual native jade mesh");
        };
        check_pick(app.ctx.scene3d.as_ref().unwrap(),ready);
        let mut valid_painted=false;let mut last=0;
        let deadline=Instant::now()+Duration::from_secs(20);
        while Instant::now()<deadline{
            app.project_checked=Instant::now();app.engine_checked=Instant::now();
            let mut out=gui.run_ui(egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1440.,900.))),..Default::default()},|ui|app.draw(ui));
            if let Some((session,number,_,size,visible))=gui.data(|d|d.get_temp::<Painted>(egui::Id::unique("scene3d-painted"))){
                if session==id.get()&&number>last&&visible{
                    let f=app.ctx.scene3d.as_ref().unwrap().accepted_frame(&app.ctx).unwrap();last=number;
                    assert_eq!(f.size,size);valid_painted=observe(f);if valid_painted{out.textures_delta.clear();break}
                }
            }
            out.textures_delta.clear();thread::sleep(Duration::from_millis(25));
        }
        assert_eq!(app.ctx.scene,original);fixture.assert_unchanged(&saved);
        // GD7b: submit two absolute poses to the same contained session. The
        // latest revision can coalesce but must be acknowledged by a real new
        // Engine frame, not by a rebuilt scene or fabricated preview.
        let before=app.ctx.scene3d.as_ref().unwrap().frame.as_ref().unwrap().rgba.clone();
        let director=app.ctx.scene3d.as_ref().unwrap().frame.as_ref().unwrap().director_frame;
        {
            let s=app.ctx.scene3d.as_mut().unwrap();
            let nav=s.navigation.orbit(75.,25.).unwrap();assert!(s.set_navigation(nav));
            let projection=if projection==Projection::Perspective{Projection::Orthographic}else{Projection::Perspective};
            let next=nav.pan(40.,-10.,720.).unwrap().switch(projection).unwrap();
            assert!(s.set_navigation(next));
        }
        let nav_deadline=Instant::now()+Duration::from_secs(20);let mut moved=false;
        while Instant::now()<nav_deadline{
            if !app.poll_managed_game(){break}
            if let Some(s)=&app.ctx.scene3d{
                if let Some(f)=s.accepted_frame(&app.ctx){
                    if f.scene_pose_revision==Some(2)&&f.director_frame>director{
                        moved=f.rgba.as_slice()!=before.as_slice();check_pick(s,f);break;
                    }
                }
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(app.ctx.camera_frame.is_none()&&app.ctx.camera_input.is_none());assert_eq!(app.game.session(),Some(id));
        // Paint the acknowledged pose through the actual separate panel.
        if moved{
            app.project_checked=Instant::now();app.engine_checked=Instant::now();
            let mut out=gui.run_ui(egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1440.,900.))),..Default::default()},|ui|app.draw(ui));
            let painted=gui.data(|d|d.get_temp::<Painted>(egui::Id::unique("scene3d-painted")));
            moved=painted.is_some_and(|(session,number,_,_,visible)|session==id.get()&&number>director&&visible);
            out.textures_delta.clear();
        }
        assert_eq!(app.ctx.scene,original);fixture.assert_unchanged(&saved);
        if live{
            // Native preview applies only to the contained scene. ACK must
            // arrive from actual rendering before the authored transaction.
            use crate::application::scene3d_edit::{self as edit,Tool,Space,Transform};
            let node=crate::domain::NodeId(6);app.ctx.selection.select_node(node);
            let wait_ack=|app:&mut EditorApp|{
                let deadline=Instant::now()+Duration::from_secs(20);
                loop{
                    assert!(app.poll_managed_game(),"live transform session ended: {:?}",app.game.last_terminal());
                    let s=app.ctx.scene3d.as_ref().unwrap();assert_eq!(s.session,id);
                    if s.acknowledged(&app.ctx){return s.frame.as_ref().unwrap().rgba.clone()}
                    assert!(Instant::now()<deadline,"native mesh ACK deadline");thread::sleep(Duration::from_millis(20));
                }
            };
            let start=Transform::from_node(app.ctx.scene.node(node).unwrap());
            let before=app.ctx.scene3d.as_ref().unwrap().frame.as_ref().unwrap().rgba.clone();
            let parent=app.ctx.scene3d.as_ref().unwrap().capture.geometry.iter().find(|o|o.id==node).unwrap().parent;
            let next=edit::owner_draft(parent,start,Tool::Move,Space::World,0,5.,true).unwrap();
            if nested{assert!((next.position.y-(start.position.y-5.)).abs()<1e-7&&(next.position.x-start.position.x).abs()<1e-7);}
            assert!(edit::preview(&mut app.ctx,node,id.get(),start,next,None));assert!(!app.ctx.scene3d.as_ref().unwrap().pick_ready(&app.ctx));
            let preview=wait_ack(&mut app);assert_ne!(preview.as_slice(),before.as_slice(),"native preview pixels did not move");
            assert!(app.ctx.history.is_empty());assert_eq!(app.ctx.scene,original);
            edit::cancel(&mut app.ctx);let restored=wait_ack(&mut app);
            assert_eq!(restored.as_slice(),before.as_slice(),"native cancel did not restore pixels");
            assert!(app.ctx.history.is_empty()&&app.ctx.scene3d.as_ref().unwrap().preview.is_none());
            for (tool,amount) in [(Tool::Move,5.),(Tool::Rotate,45.),(Tool::Scale,0.5)]{
                let start=Transform::from_node(app.ctx.scene.node(node).unwrap());
                let space=if tool==Tool::Move{Space::World}else{Space::Local};
                let next=edit::owner_draft(parent,start,tool,space,0,amount,true).unwrap();
                let before=app.ctx.scene3d.as_ref().unwrap().frame.as_ref().unwrap().rgba.clone();let history=app.ctx.history.len();
                assert!(edit::preview(&mut app.ctx,node,id.get(),start,next,Some(tool)));
                assert_eq!(app.ctx.history.len(),history);
                let after=wait_ack(&mut app);assert_ne!(after.as_slice(),before.as_slice(),"native {tool:?} pixels unchanged");
                assert_eq!(app.ctx.history.len(),history+1);assert_eq!(Transform::from_node(app.ctx.scene.node(node).unwrap()),next);
                let s=app.ctx.scene3d.as_ref().unwrap();assert!(s.pick_ready(&app.ctx)&&s.capture.current(&app.ctx));assert_eq!(s.session,id);
                if nested && tool==Tool::Move{check_pick(s,s.frame.as_ref().unwrap());}
                fixture.assert_unchanged(&saved);
            }
            println!("GD7c.2 same-session native Move Rotate Scale, cancel and ACK-guarded history passed (nested={nested})");
            app.ctx.undo();app.ctx.undo();app.ctx.undo();
            assert_eq!(app.ctx.scene,original);
            assert!(app.ctx.scene3d.as_ref().unwrap().accepted_frame(&app.ctx).is_none());
            app.poll_managed_game();
            if let Some(s)=&app.ctx.scene3d{assert!(s.stale&&s.frame.is_none());}
        }else{assert!(app.stop_managed_game(id).unwrap());}
        let stop=Instant::now()+Duration::from_secs(25);
        while app.poll_managed_game(){assert!(Instant::now()<stop,"Scene 3D ownership stop deadline");thread::sleep(Duration::from_millis(20));}
        assert_eq!(app.game.last_terminal(),Some((id,GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))));
        assert!(app.ctx.scene3d.is_none()&&app.ctx.camera_frame.is_none()&&app.ctx.camera_input.is_none());assert!(app.game.quarantine().is_none());
        assert_eq!(app.ctx.scene,original);fixture.assert_unchanged(&saved);
        assert!(valid_initial&&valid_painted,"Scene 3D {projection:?} did not render all visible static mesh colors including game-camera-culled right owner");
        assert!(moved,"Scene 3D {projection:?} latest pose revision did not produce changed Engine pixels");
    }
}

#[test]
fn gd7a_pending_scene3d_open_does_not_trigger_early_stop(){
    use crate::application::scene3d::{self,Projection,ViewSession};
    use crate::infrastructure::layout_save_fixture::{LayoutSaveFixture,SCENE_URL};
    let fixture=LayoutSaveFixture::new();let gui=egui::Context::default();
    let mut app=EditorApp::new(&gui,Some(fixture.root().join("unused.png")),None,None,
        LaunchOptions{project:Some(fixture.root().to_owned()),initial_scene:Some(SCENE_URL.into()),..Default::default()});
    app.screenshot=None;
    let (snapshot,capture)=scene3d::prepare(&app.ctx,Projection::Perspective).unwrap();
    let id=app.start_with_snapshot(snapshot,|_,worker|{
        let deadline=Instant::now()+Duration::from_secs(8);
        while !worker.cancelled(){assert!(Instant::now()<deadline);thread::sleep(Duration::from_millis(5));}
        Ok(GameShutdownOutcome::CancelledBeforeLaunch)
    }).unwrap();
    let navigation=capture.initial;
    app.ctx.scene3d=Some(ViewSession{session:id,capture,phase:GameRuntimePhase::Building,frame:None,stale:false,navigation,revision:0,input:None,preview:None,restart:None});
    app.ctx.ui_requests.push(crate::application::UiRequest::OpenPanel("scene-3d".into()));
    assert!(!app.workbench.is_open("scene-3d"));
    app.project_checked=Instant::now();app.engine_checked=Instant::now();
    let mut out=gui.run_ui(egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1440.,900.))),..Default::default()},|ui|app.draw(ui));out.textures_delta.clear();
    assert!(app.workbench.is_open("scene-3d"));assert_eq!(app.game.phase(),Some(GameRuntimePhase::Building));
    app.ctx.ui_requests.push(crate::application::UiRequest::ClosePanel("scene-3d".into()));
    let mut out=gui.run_ui(egui::RawInput{screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(1440.,900.))),..Default::default()},|ui|app.draw(ui));out.textures_delta.clear();
    assert!(!app.workbench.is_open("scene-3d"));
    assert_eq!(app.game.phase(),Some(GameRuntimePhase::Stopping));
    let deadline=Instant::now()+Duration::from_secs(8);
    while app.poll_managed_game(){assert!(Instant::now()<deadline);thread::sleep(Duration::from_millis(5));}
    assert_eq!(app.game.last_terminal(),Some((id,GameTerminal::Stopped(GameShutdownOutcome::CancelledBeforeLaunch))));
}

#[test]
#[ignore = "requires Engine, Chromium and Windows Job"]
fn actual_scene3d_empty_place_mesh_restarts_owned_snapshot(){
    use crate::application::{scene3d::{Projection,Stamp},scene3d_edit::{Viewport,pick}};
    use crate::infrastructure::layout_save_fixture::{LayoutSaveFixture,SCENE_URL};
    use crate::presentation::panels::scene3d_placement as place;
    let fixture=LayoutSaveFixture::new();let saved=fixture.bytes();let gui=egui::Context::default();
    let mut app=EditorApp::new(&gui,Some(fixture.root().join("unused.png")),None,None,
        LaunchOptions{project:Some(fixture.root().to_owned()),initial_scene:Some(SCENE_URL.into()),..Default::default()});
    app.screenshot=None;
    for id in [4,6,8]{app.ctx.scene.remove_subtree(crate::domain::NodeId(id)).unwrap();}
    let stamp=Stamp::capture(&app.ctx);
    let first=app.play_scene3d(gui.clone(),Projection::Perspective,stamp).unwrap();
    app.workbench.handle_requests(&mut app.ctx,&app.reg);
    let ready=|app:&mut EditorApp|{
        let deadline=Instant::now()+Duration::from_secs(390);
        while app.game.phase()!=Some(GameRuntimePhase::Running){assert!(Instant::now()<deadline);assert!(app.poll_managed_game(),"Scene placement session ended: {:?}",app.game.last_terminal());thread::sleep(Duration::from_millis(20));}
    };
    ready(&mut app);
    let s=app.ctx.scene3d.as_ref().unwrap();assert_eq!(s.capture.owners,0);
    let frame=s.accepted_frame(&app.ctx).unwrap();assert!(frame.rgba.chunks_exact(4).filter(|p|[14u8,26,46].iter().zip(*p).all(|(a,b)|a.abs_diff(*b)<=5)).count()>frame.size[0]*frame.size[1]/2);
    let view=Viewport::new(s.navigation,frame.size).unwrap();
    let mesh=app.ctx.assets.iter().find(|a|a.url.ends_with("crystal.mesh")).unwrap().uuid.clone();
    let material=app.ctx.assets.iter().find(|a|a.url.ends_with("jade.mtl")).unwrap().uuid.clone();
    let source=place::Source::read(&app.ctx,&mesh,&material).unwrap();
    let draft=place::draft(&app.ctx,&source,view,[0.5,0.5],true,true).unwrap();
    let id=place::place(&mut app.ctx,draft).unwrap();assert_eq!(app.ctx.history.len(),1);fixture.assert_unchanged(&saved);
    let stop=Instant::now()+Duration::from_secs(25);
    while app.poll_managed_game(){assert!(Instant::now()<stop);thread::sleep(Duration::from_millis(20));}
    assert_eq!(app.game.last_terminal(),Some((first,GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))));
    app.process_scene3d_requests(&gui);
    let second=app.game.session().expect("placement restart credit");assert_ne!(first,second);
    ready(&mut app);
    let s=app.ctx.scene3d.as_ref().unwrap();assert_eq!(s.capture.owners,1);assert_eq!(s.capture.geometry[0].id,id);
    let frame=s.accepted_frame(&app.ctx).unwrap();let view=Viewport::new(s.navigation,frame.size).unwrap();
    let mut seen=0;let mut picked=0;let [w,h]=frame.size;
    for (i,p) in frame.rgba.chunks_exact(4).enumerate().step_by(7){
        if [54u8,226,182].iter().zip(p).all(|(a,b)|a.abs_diff(*b)<=5){
            seen+=1;let uv=[(i%w)as f64/w as f64+0.5/w as f64,(i/w)as f64/h as f64+0.5/h as f64];
            if pick(&s.capture.geometry,view,uv)==Some(id){picked+=1;}
        }
    }
    println!("GD7d placed mesh native picks {picked}/{seen} across owned scene restart");
    assert!(seen>20&&picked*100>=seen*85);
    app.ctx.undo();assert!(!app.ctx.scene.contains(id));
    let stop=Instant::now()+Duration::from_secs(25);while app.poll_managed_game(){assert!(Instant::now()<stop);thread::sleep(Duration::from_millis(20));}
    assert_eq!(app.game.last_terminal(),Some((second,GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))));
    fixture.assert_unchanged(&saved);
}

#[test]
#[ignore = "requires Engine, Chromium and Windows Job"]
fn actual_game_debug_full_pause_step_remote_apply_profiler(){
    use crate::application::game_debug::{Operation,Field,RemoteValue,DebugSource,Report};
    use crate::infrastructure::layout_save_fixture::{LayoutSaveFixture,SCENE_URL};
    let fixture=LayoutSaveFixture::new();let saved=fixture.bytes();let gui=egui::Context::default();
    let mut app=EditorApp::new(&gui,Some(fixture.root().join("unused.png")),None,None,
        LaunchOptions{project:Some(fixture.root().to_owned()),initial_scene:Some(SCENE_URL.into()),..Default::default()});
    app.screenshot=None;let original=app.ctx.scene.clone();
    app.play_managed_debug(gui.clone(),false).unwrap();let session=app.game.session().unwrap();
    let wait=|app:&mut EditorApp,condition:&dyn Fn(&Report)->bool|->std::sync::Arc<Report>{
        let deadline=Instant::now()+Duration::from_secs(390);
        loop{
            assert!(app.poll_managed_game(),"Debug session ended: {:?}",app.game.last_terminal());
            if let Some(port)=&app.ctx.game_debug&&let Some(r)=port.report()&&condition(&r){return r}
            assert!(Instant::now()<deadline,"Native debug acknowledgement deadline");thread::sleep(Duration::from_millis(20));
        }
    };
    let first=wait(&mut app,&|r|r.metrics.sample_frame>0&&!r.metrics.trace.is_empty());
    assert!(!first.paused);assert!(first.metrics.draws.is_some_and(|d|d>0));assert!(first.metrics.cpu_ms.is_some());
    assert!(first.metrics.trace.iter().any(|s|s=="draw"));
    let port=app.ctx.game_debug.as_ref().unwrap().clone();
    let node=crate::domain::NodeId(6);let uuid=crate::domain::asset::runtime_scene_node_uuid(SCENE_URL,node);
    assert!(first.nodes.iter().any(|n|n.id==uuid&&n.authored&&n.editable&&n.components.iter().any(|c|c.contains("MeshRenderer"))));
    assert!(port.submit(Operation::Pause));
    let frozen=wait(&mut app,&|r|r.paused&&r.ack==1);
    let deadline=Instant::now()+Duration::from_millis(500);while Instant::now()<deadline{assert!(app.poll_managed_game());thread::sleep(Duration::from_millis(20));}
    assert_eq!(port.report().unwrap().frame,frozen.frame);
    assert!(port.submit(Operation::Step));let stepped=wait(&mut app,&|r|r.ack==2);
    assert!(stepped.paused&&stepped.frame==frozen.frame+1);
    let deadline=Instant::now()+Duration::from_secs(10);while app.ctx.camera_frame.as_ref().is_none_or(|f|f.director_frame<stepped.frame){assert!(Instant::now()<deadline);assert!(app.poll_managed_game());thread::sleep(Duration::from_millis(20));}
    let pixels=app.ctx.camera_frame.as_ref().unwrap().rgba.clone();
    let old=stepped.nodes.iter().find(|n|n.id==uuid).unwrap().value(Field::Position);
    let RemoteValue::Vec(old_xyz)=old else{panic!("position type")};let target=[old_xyz[0]+3.,old_xyz[1],old_xyz[2]];
    assert!(port.submit(Operation::Set{node:uuid.clone(),field:Field::Position,expected:old,value:RemoteValue::Vec(target)}));
    let edited=wait(&mut app,&|r|r.ack==3);assert!(edited.ok&&edited.paused&&edited.frame==stepped.frame);
    assert_eq!(edited.nodes.iter().find(|n|n.id==uuid).unwrap().position,target);assert_eq!(app.ctx.scene,original);
    assert!(port.submit(Operation::Step));let redrawn=wait(&mut app,&|r|r.ack==4);assert_eq!(redrawn.frame,stepped.frame+1);
    let deadline=Instant::now()+Duration::from_secs(10);while app.ctx.camera_frame.as_ref().is_none_or(|f|f.director_frame<redrawn.frame){assert!(Instant::now()<deadline);assert!(app.poll_managed_game());thread::sleep(Duration::from_millis(20));}
    assert_ne!(app.ctx.camera_frame.as_ref().unwrap().rgba.as_slice(),pixels.as_slice());
    let changes=port.edits();assert_eq!(changes.len(),1);assert_eq!(DebugSource::apply(&mut app.ctx,&changes).unwrap(),1);
    assert_eq!(app.ctx.history.len(),1);fixture.assert_unchanged(&saved);app.ctx.undo();assert_eq!(app.ctx.scene,original);
    assert!(port.submit(Operation::BreakFrame{frame:Some(redrawn.frame+6)}));wait(&mut app,&|r|r.ack==5);
    assert!(port.submit(Operation::Resume));let hit=wait(&mut app,&|r|r.ack==6&&r.paused&&r.break_hit==Some(redrawn.frame+6));
    assert_eq!(hit.frame,redrawn.frame+6);
    println!("GD8 native debug: paused #{}, exact step #{}, remote edit/Apply/Undo, breakpoint #{}, draws {:?}, GPU {:?}",frozen.frame,stepped.frame,hit.frame,hit.metrics.draws,hit.metrics.gpu_ms);
    assert!(app.stop_managed_game(session).unwrap());let deadline=Instant::now()+Duration::from_secs(25);
    while app.poll_managed_game(){assert!(Instant::now()<deadline);thread::sleep(Duration::from_millis(20));}
    assert_eq!(app.game.last_terminal(),Some((session,GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))));
    assert!(app.ctx.game_debug.is_none()&&app.ctx.debug_source.is_none());fixture.assert_unchanged(&saved);
}

#[test]
#[ignore="requires paired Engine, Chromium and Windows Job"]
fn actual_gd10_animation_saved_clip_and_exact_step(){
    use crate::application::game_debug::{Operation,Report};
    use crate::domain::{animation::Animation,NodeId};
    use crate::infrastructure::layout_save_fixture::{LayoutSaveFixture,SCENE_URL};
    let fixture=LayoutSaveFixture::new();let gui=egui::Context::default();
    let mut app=EditorApp::new(&gui,Some(fixture.root().join("unused.png")),None,None,
        LaunchOptions{project:Some(fixture.root().to_owned()),initial_scene:Some(SCENE_URL.into()),..Default::default()});
    app.screenshot=None;let id=NodeId(6);let initial=app.ctx.scene.node(id).unwrap().position;
    let mut source:serde_json::Value=serde_json::from_str(include_str!("../../../../../sample-project/assets/Animation/NativeMove.anim")).unwrap();
    source["_duration"]=serde_json::json!(600.);source["wrapMode"]=serde_json::json!(1);
    for (axis,(from,to)) in [(initial.x,initial.x+600.),(initial.y,initial.y),(initial.z,initial.z)].into_iter().enumerate(){
        let curve=&mut source["_tracks"][0]["_channels"][axis]["_curve"];
        curve["_times"]=serde_json::json!([0.,600.]);
        curve["_values"]=serde_json::json!([{"__type__":"cc.RealKeyframeValue","value":from},{"__type__":"cc.RealKeyframeValue","value":to}]);
    }
    let source_text=serde_json::to_string(&source).unwrap();
    let url=app.ctx.assets_repo().create_file("db://assets","NativeMove.anim",source_text.as_bytes()).unwrap();app.ctx.refresh_assets();
    let uuid=app.ctx.assets_repo().identity_for_url(&url).unwrap();
    let review=crate::application::animation::load_clip(&app.ctx,&url,&uuid).unwrap();
    let a=crate::application::animation::bind_clip(&app.ctx,&review,&std::collections::BTreeMap::from([(NodeId(1),id)]),"Move",&Animation::default()).unwrap();
    let epoch=app.ctx.scene_document_epoch();let before=app.ctx.scene.animation.clone();
    crate::application::animation::apply(&mut app.ctx,epoch,&before,a).unwrap();app.ctx.save_scene();
    assert_eq!(std::fs::read_to_string(fixture.root().join("assets/NativeMove.anim")).unwrap(),source_text);
    let authored=app.ctx.scene.clone();let saved=fixture.bytes();
    let reopened=EditorApp::new(&gui,Some(fixture.root().join("unused.png")),None,None,LaunchOptions{project:Some(fixture.root().to_owned()),initial_scene:Some(SCENE_URL.into()),..Default::default()});
    assert_eq!(reopened.ctx.scene.animation,authored.animation);drop(reopened);
    app.play_managed_debug(gui.clone(),false).unwrap();let session=app.game.session().unwrap();
    let wait=|app:&mut EditorApp,condition:&dyn Fn(&Report)->bool|->std::sync::Arc<Report>{
        let deadline=Instant::now()+Duration::from_secs(390);
        loop{assert!(app.poll_managed_game(),"Animation game ended: {:?}",app.game.last_terminal());if let Some(port)=&app.ctx.game_debug&&let Some(r)=port.report()&&condition(&r){return r;}assert!(Instant::now()<deadline);thread::sleep(Duration::from_millis(20));}
    };
    let uuid=crate::domain::asset::runtime_scene_node_uuid(SCENE_URL,id);
    let first=wait(&mut app,&|r|r.nodes.iter().any(|n|n.id==uuid&&n.position[0]>initial.x+0.01));
    assert!(first.nodes.iter().any(|n|n.id==uuid&&!n.editable));let port=app.ctx.game_debug.as_ref().unwrap().clone();
    assert!(port.submit(Operation::Pause));let frozen=wait(&mut app,&|r|r.paused&&r.ack==1);let x=frozen.nodes.iter().find(|n|n.id==uuid).unwrap().position[0];
    assert!(port.submit(Operation::Step));let stepped=wait(&mut app,&|r|r.ack==2);let next=stepped.nodes.iter().find(|n|n.id==uuid).unwrap().position[0];
    assert_eq!(stepped.frame,frozen.frame+1);assert!((next-x-1./60.).abs()<0.003,"native animation dt {}",next-x);
    assert_eq!(app.ctx.scene,authored);fixture.assert_unchanged(&saved);
    println!("GD10 saved animation: native x {x} -> {next} on exact Director tick; authored graph unchanged");
    assert!(app.stop_managed_game(session).unwrap());let deadline=Instant::now()+Duration::from_secs(25);while app.poll_managed_game(){assert!(Instant::now()<deadline);thread::sleep(Duration::from_millis(20));}
    assert_eq!(app.game.last_terminal(),Some((session,GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))));
}

#[test]
#[ignore="requires paired Engine, Chromium and Windows Job"]
fn actual_gd11_baked_ui_crop_game_view(){
    use crate::{application::ui_authoring as ui,domain::{NodeId,Vec2,ui_authoring::{Region,Layout,Theme}}};
    let (root,gui,mut app)=editor();app.screenshot=None;
    let src=image::RgbaImage::from_fn(16,8,|x,_|if x<8{image::Rgba([235,57,160,255])}else{image::Rgba([18,230,105,255])});
    let source=root.0.join("assets/source.png");src.save(&source).unwrap();let original_source=fs::read(&source).unwrap();
    fs::create_dir_all(root.0.join("assets/scenes")).unwrap();let scene_path=root.0.join("assets/scenes/ui.scene");
    fs::write(&scene_path,include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),"/sample-project/assets/scenes/runtime-sprite.scene"))).unwrap();
    app.ctx.refresh_assets();assert!(app.ctx.open_scene_document("db://assets/scenes/ui.scene"));app.ctx.profile.project.design_width=640.;app.ctx.profile.project.design_height=480.;
    app.ctx.selection.select_node(NodeId(4));
    let uuid=app.ctx.assets_repo().identity_for_url("db://assets/source.png").unwrap();let image=ui::load_image(&app.ctx,&uuid,"db://assets/source.png").unwrap();
    let crop=ui::export_crop(&mut app.ctx,&image,Region{x:8,y:0,w:8,h:8},Vec2::new(0.5,0.5),"Cropped").unwrap();
    ui::assign_crop(&mut app.ctx,&crop,Some(Vec2::new(80.,60.))).unwrap();
    ui::apply_theme(&mut app.ctx,&Theme::default(),None).unwrap();
    let d=Layout{size:Vec2::new(360.,240.),anchor:Vec2::new(0.,1.),margin:Vec2::new(20.,20.),..Default::default()};
    let review=ui::preview(&app.ctx,&d).unwrap();ui::apply(&mut app.ctx,&review,&d).unwrap();app.ctx.save_scene();let saved=fs::read(&scene_path).unwrap();
    let pose=app.ctx.scene.node(NodeId(4)).unwrap().position;assert!(pose.x<0.&&pose.y>0.);let authored=app.ctx.scene.clone();
    click_camera(&gui,&mut app,"camera-play");let session=app.game.session().expect("Game View session");
    let deadline=Instant::now()+Duration::from_secs(390);
    while app.game.phase()!=Some(GameRuntimePhase::Running)||app.ctx.camera_frame.is_none(){assert!(Instant::now()<deadline,"UI crop game deadline");assert!(app.poll_managed_game(),"Game ended: {:?}",app.game.last_terminal());thread::sleep(Duration::from_millis(20));}
    let f=app.ctx.camera_frame.as_ref().unwrap();let [width,height]=f.size;let(mut count,mut sx,mut sy,mut wrong)=(0usize,0usize,0usize,0usize);
    for (i,p) in f.rgba.chunks_exact(4).enumerate(){
        if [18u8,230,105].iter().zip(p).all(|(a,b)|a.abs_diff(*b)<=5){count+=1;sx+=i%width;sy+=i/width;}
        if [235u8,57,160].iter().zip(p).all(|(a,b)|a.abs_diff(*b)<=5){wrong+=1;}
    }
    assert!(count>100&&wrong==0,"cropped green pixel evidence {count}, rejected magenta {wrong}");
    assert!(sx/count<width/2&&sy/count<height/2,"baked anchor must move Sprite to upper left");
    assert_eq!(app.ctx.scene,authored);assert_eq!(fs::read(&scene_path).unwrap(),saved);assert_eq!(fs::read(&source).unwrap(),original_source);
    println!("GD11 actual crop pixels {count} centroid {},{}",sx/count,sy/count);
    // Paint the actual Game panel first: the toolbar hit targets are emitted
    // by draw(), not by polling the host. Keep the full existing input proof.
    let paint=Instant::now()+Duration::from_secs(5);
    loop{
        draw_live(&gui,&mut app,vec![],true);
        if gui.data(|d|d.get_temp::<egui::Rect>(egui::Id::unique("camera-pilot"))).is_some(){break}
        assert!(Instant::now()<paint,"Game View pilot toolbar missing");
    }
    exercise_live_input(&gui,&mut app);
    assert!(app.stop_managed_game(session).unwrap());let stop=Instant::now()+Duration::from_secs(25);
    while app.poll_managed_game(){assert!(Instant::now()<stop);thread::sleep(Duration::from_millis(20));}
    assert_eq!(app.game.last_terminal(),Some((session,GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))));
}

#[test]
#[ignore="requires paired Engine, Chromium and Windows Job"]
fn actual_gd11b_responsive_nine_slice_two_aspects(){
    use crate::{application::{ui_authoring as ui,game_debug::{Operation,Report}},domain::{NodeId,Vec2,runtime_ui::Insets,ui_authoring::{Layout,Region}}};
    let (root,gui,mut app)=editor();app.screenshot=None;
    let src=image::RgbaImage::from_fn(48,48,|x,y|if x<12&&y<12{image::Rgba([235,57,160,255])}else if x>=36&&y<12{image::Rgba([250,208,20,255])}else if x<12&&y>=36{image::Rgba([45,211,240,255])}else if x>=36&&y>=36{image::Rgba([228,100,20,255])}else{image::Rgba([18,230,105,255])});
    src.save(root.0.join("assets/source.png")).unwrap();
    fs::create_dir_all(root.0.join("assets/scenes")).unwrap();let path=root.0.join("assets/scenes/responsive.scene");
    fs::write(&path,include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),"/sample-project/assets/scenes/runtime-sprite.scene"))).unwrap();
    app.ctx.refresh_assets();assert!(app.ctx.open_scene_document("db://assets/scenes/responsive.scene"));
    let id=NodeId(4);app.ctx.selection.select_node(id);let uuid=app.ctx.assets_repo().identity_for_url("db://assets/source.png").unwrap();
    let source=ui::load_image(&app.ctx,&uuid,"db://assets/source.png").unwrap();let crop=ui::export_crop(&mut app.ctx,&source,Region{x:0,y:0,w:48,h:48},Vec2::new(0.5,0.5),"Sliced").unwrap();
    ui::assign_crop(&mut app.ctx,&crop,Some(Vec2::new(120.,90.))).unwrap();
    ui::set_slice(&mut app.ctx,Some(Insets{left:12,right:12,bottom:12,top:12})).unwrap();
    let d=Layout{size:Vec2::new(480.,360.),anchor:Vec2::new(1.,1.),margin:Vec2::new(15.,15.),..Default::default()};let review=ui::preview(&app.ctx,&d).unwrap();ui::save_responsive(&mut app.ctx,&review,&d).unwrap();app.ctx.save_scene();
    let authored=app.ctx.scene.clone();let saved=fs::read(&path).unwrap();let runtime_uuid=crate::domain::asset::runtime_scene_node_uuid("db://assets/scenes/responsive.scene",id);
    let wait=|app:&mut EditorApp,condition:&dyn Fn(&Report)->bool|->std::sync::Arc<Report>{
        let deadline=Instant::now()+Duration::from_secs(390);loop{assert!(app.poll_managed_game(),"Game ended {:?}",app.game.last_terminal());if let Some(port)=&app.ctx.game_debug&&let Some(r)=port.report()&&condition(&r){return r;}assert!(Instant::now()<deadline);thread::sleep(Duration::from_millis(20));}
    };
    let mut xs=vec![];
    for (width,height) in [(640.,480.),(480.,640.)]{
        app.ctx.profile.project.design_width=width;app.ctx.profile.project.design_height=height;
        app.play_managed_debug(gui.clone(),false).unwrap();let session=app.game.session().unwrap();
        let report=wait(&mut app,&|r|r.nodes.iter().any(|n|n.id==runtime_uuid&&!n.editable&&n.position[0]>10.));
        xs.push(report.nodes.iter().find(|n|n.id==runtime_uuid).unwrap().position[0]);
        let f=app.ctx.camera_frame.as_ref().unwrap();
        let ratio=f.size[0] as f64/f.size[1] as f64;assert!((ratio-width as f64/height as f64).abs()<0.03,"actual responsive viewport {:?} vs {width}x{height}",f.size);
        for color in [[235u8,57,160],[250,208,20],[45,211,240],[228,100,20],[18,230,105]]{
            let count=f.rgba.chunks_exact(4).filter(|p|color.iter().zip(*p).all(|(a,b)|a.abs_diff(*b)<=5)).count();assert!(count>5,"Missing sliced palette {color:?}: {count}");
        }
        let port=app.ctx.game_debug.as_ref().unwrap().clone();assert!(port.submit(Operation::Pause));wait(&mut app,&|r|r.paused&&r.ack==1);
        assert_eq!(app.ctx.scene,authored);assert_eq!(fs::read(&path).unwrap(),saved);
        assert!(app.stop_managed_game(session).unwrap());let deadline=Instant::now()+Duration::from_secs(25);while app.poll_managed_game(){assert!(Instant::now()<deadline);thread::sleep(Duration::from_millis(20));}
        assert_eq!(app.game.last_terminal(),Some((session,GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))));
    }
    assert!(xs[0]-xs[1]>30.,"Responsive native positions {xs:?}");println!("GD11B native nine slice two aspect positions {xs:?}");
}

#[test]
#[ignore="requires paired Engine, Chromium and Windows Job"]
fn actual_gd11c_atlas_clip_exact_steps(){
    use crate::{application::{ui_authoring as ui,game_debug::{Operation,Report}},domain::{NodeId,Vec2,runtime_ui::{Atlas,ClipRect},ui_authoring::Region}};
    let (root,gui,mut app)=editor();app.screenshot=None;
    let src=image::RgbaImage::from_fn(32,16,|x,_|if x<16{image::Rgba([235,57,160,255])}else{image::Rgba([18,230,105,255])});
    src.save(root.0.join("assets/atlas.png")).unwrap();let original=fs::read(root.0.join("assets/atlas.png")).unwrap();
    let path=root.0.join("assets/scenes/atlas.scene");fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path,include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),"/sample-project/assets/scenes/runtime-sprite.scene"))).unwrap();
    app.ctx.refresh_assets();assert!(app.ctx.open_scene_document("db://assets/scenes/atlas.scene"));app.ctx.selection.select_node(NodeId(4));
    let uuid=app.ctx.assets_repo().identity_for_url("db://assets/atlas.png").unwrap();let source=ui::load_image(&app.ctx,&uuid,"db://assets/atlas.png").unwrap();
    let crop=ui::export_crop(&mut app.ctx,&source,Region{x:0,y:0,w:32,h:16},Vec2::new(0.5,0.5),"AtlasGrid").unwrap();
    ui::assign_crop(&mut app.ctx,&crop,Some(Vec2::new(120.,90.))).unwrap();
    let atlas=Atlas{columns:2,rows:1,first:0,count:2,fps:60,looped:true};let clip=ClipRect{x:0.,y:0.,w:0.5,h:1.};
    ui::set_atlas(&mut app.ctx,Some(atlas)).unwrap();ui::set_clip(&mut app.ctx,Some(clip)).unwrap();
    app.ctx.undo();assert!(app.ctx.scene.runtime_ui.clips.is_empty());app.ctx.redo();assert_eq!(app.ctx.scene.runtime_ui.clips.get(&NodeId(4)),Some(&clip));
    app.ctx.save_scene();let saved=fs::read(&path).unwrap();let authored=app.ctx.scene.clone();
    app.play_managed_debug(gui.clone(),false).unwrap();let session=app.game.session().unwrap();
    let wait=|app:&mut EditorApp,condition:&dyn Fn(&Report)->bool|->std::sync::Arc<Report>{
        let deadline=Instant::now()+Duration::from_secs(390);loop{assert!(app.poll_managed_game(),"Game ended {:?}",app.game.last_terminal());if let Some(port)=&app.ctx.game_debug&&let Some(r)=port.report()&&condition(&r){return r;}assert!(Instant::now()<deadline);thread::sleep(Duration::from_millis(20));}
    };
    wait(&mut app,&|r|r.frame>0);let port=app.ctx.game_debug.as_ref().unwrap().clone();assert!(port.submit(Operation::Pause));let frozen=wait(&mut app,&|r|r.paused&&r.ack==1);
    let mut colors=Vec::new();
    for ack in 2..=3 {
        assert!(port.submit(Operation::Step));let r=wait(&mut app,&|r|r.paused&&r.ack==ack);assert_eq!(r.frame,frozen.frame+ack-1);
        let deadline=Instant::now()+Duration::from_secs(10);
        while app.ctx.camera_frame.as_ref().is_none_or(|f|f.director_frame<r.frame){assert!(Instant::now()<deadline);assert!(app.poll_managed_game());thread::sleep(Duration::from_millis(20));}
        let f=app.ctx.camera_frame.as_ref().unwrap();assert_eq!(f.director_frame,r.frame);let mut counts=[0usize;2];
        let [w,h]=f.size;let mut right=0usize;
        for (i,p) in f.rgba.chunks_exact(4).enumerate(){
            for (j,c) in [[235u8,57,160],[18,230,105]].iter().enumerate(){if c.iter().zip(p).all(|(a,b)|a.abs_diff(*b)<=5){counts[j]+=1;if i%w>w/2+3{right+=1;}}}
        }
        assert!(counts[0].max(counts[1])>100&&counts[0].min(counts[1])==0&&right==0,"clipped atlas palette {counts:?}, right {right}, frame {w}x{h}");
        colors.push(counts[0]>counts[1]);
    }
    assert_ne!(colors[0],colors[1],"consecutive Director steps must advance atlas frame");
    assert_eq!(app.ctx.scene,authored);assert_eq!(fs::read(&path).unwrap(),saved);assert_eq!(fs::read(root.0.join("assets/atlas.png")).unwrap(),original);
    println!("GD11C flattened atlas clip palette toggled on exact native frames");
    assert!(app.stop_managed_game(session).unwrap());let deadline=Instant::now()+Duration::from_secs(25);while app.poll_managed_game(){assert!(Instant::now()<deadline);thread::sleep(Duration::from_millis(20));}
    assert_eq!(app.game.last_terminal(),Some((session,GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))));
}

#[test]
#[ignore="requires paired Engine, Chromium and Windows Job"]
fn actual_gd11d_control_focus_native_input(){
    use crate::{application::{ui_authoring as ui,game_debug::Report,camera_input::{CameraEvent,CameraKey}},domain::{NodeId,ComponentId,Vec2,Vec3,runtime_ui::{Control,ControlKind},ui_authoring::Region}};
    let (root,gui,mut app)=editor();app.screenshot=None;
    image::RgbaImage::from_pixel(8,8,image::Rgba([255,255,255,255])).save(root.0.join("assets/control.png")).unwrap();
    let path=root.0.join("assets/scenes/controls.scene");fs::create_dir_all(path.parent().unwrap()).unwrap();fs::write(&path,include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),"/sample-project/assets/scenes/runtime-sprite.scene"))).unwrap();
    app.ctx.refresh_assets();assert!(app.ctx.open_scene_document("db://assets/scenes/controls.scene"));
    app.ctx.profile.project.design_width=640.;app.ctx.profile.project.design_height=480.;
    let button=NodeId(4);let base=app.ctx.scene.node(button).unwrap().components.clone();let scene_root=app.ctx.scene.root;
    let mut make=|name:&str,pos:Vec3|{
        let id=app.ctx.scene.create_node(scene_root,name,None).unwrap();let mut components=base.clone();
        for c in &mut components{c.id=ComponentId(app.ctx.scene.alloc_id());}
        let n=app.ctx.scene.node_mut(id).unwrap();n.position=pos;n.components=components;n.layer=33554432;id
    };
    let disabled=make("Disabled",Vec3::new(0.,65.,0.));let toggle=make("Toggle",Vec3::new(90.,65.,0.));let slider=make("Slider",Vec3::new(0.,-80.,0.));
    app.ctx.scene.node_mut(button).unwrap().position=Vec3::new(-90.,65.,0.);
    let uuid=app.ctx.assets_repo().identity_for_url("db://assets/control.png").unwrap();let src=ui::load_image(&app.ctx,&uuid,"db://assets/control.png").unwrap();
    let crop=ui::export_crop(&mut app.ctx,&src,Region{x:0,y:0,w:8,h:8},Vec2::new(0.5,0.5),"ControlWhite").unwrap();
    for (id,c) in [(button,Control::default()),(disabled,Control{tab_order:1,enabled:false,..Default::default()}),(toggle,Control{tab_order:2,kind:ControlKind::Toggle,..Default::default()}),(slider,Control{tab_order:3,kind:ControlKind::Slider,..Default::default()})]{
        app.ctx.selection.select_node(id);ui::assign_crop(&mut app.ctx,&crop,Some(Vec2::new(80.,48.))).unwrap();ui::set_control(&mut app.ctx,Some(c)).unwrap();
    }
    app.ctx.save_scene();let authored=app.ctx.scene.clone();let saved=fs::read(&path).unwrap();
    let ids=[button,disabled,toggle,slider].map(|id|crate::domain::asset::runtime_scene_node_uuid("db://assets/scenes/controls.scene",id));
    app.play_managed_debug(gui.clone(),false).unwrap();let session=app.game.session().unwrap();
    let wait=|app:&mut EditorApp,condition:&dyn Fn(&Report)->bool|->std::sync::Arc<Report>{
        let deadline=Instant::now()+Duration::from_secs(390);loop{assert!(app.poll_managed_game(),"Game ended {:?}",app.game.last_terminal());if let Some(port)=&app.ctx.game_debug&&let Some(r)=port.report()&&condition(&r){return r;}assert!(Instant::now()<deadline,"control acknowledgement deadline");thread::sleep(Duration::from_millis(20));}
    };
    let first=wait(&mut app,&|r|r.controls.len()==4);assert!(!first.controls[1].enabled);assert!(first.controls.iter().all(|r|!r.focused&&r.activations==0));
    let input=app.ctx.camera_input.as_ref().unwrap().clone();
    let key=|code|{input.submit(session,CameraEvent::Key{code,down:true});input.submit(session,CameraEvent::Key{code,down:false});};
    let pointer=|x:u16,y:u16,down|input.submit(session,CameraEvent::Button{x,y,down});
    // A real native click on blank canvas focuses it, then keyboard navigation.
    pointer(32768,5000,true);pointer(32768,5000,false);key(CameraKey::Tab);
    wait(&mut app,&|r|r.controls.iter().any(|c|c.target==ids[0]&&c.focused));
    let visible_deadline=Instant::now()+Duration::from_secs(10);
    loop{
        let visible=app.ctx.camera_frame.as_ref().is_some_and(|f|f.rgba.chunks_exact(4).filter(|p|[255u8,219,112].iter().zip(*p).all(|(a,b)|a.abs_diff(*b)<=7)).count()>100);
        if visible{break}
        assert!(Instant::now()<visible_deadline,"native focused tint not visible");assert!(app.poll_managed_game());thread::sleep(Duration::from_millis(20));
    }
    key(CameraKey::Enter);wait(&mut app,&|r|r.controls[0].activations==1);
    key(CameraKey::Tab);wait(&mut app,&|r|r.controls[2].focused);
    key(CameraKey::Space);wait(&mut app,&|r|r.controls[2].checked&&r.controls[2].activations==1);
    input.submit(session,CameraEvent::Key{code:CameraKey::ShiftLeft,down:true});key(CameraKey::Tab);input.submit(session,CameraEvent::Key{code:CameraKey::ShiftLeft,down:false});
    wait(&mut app,&|r|r.controls[0].focused);
    key(CameraKey::ArrowRight);wait(&mut app,&|r|r.controls[2].focused);key(CameraKey::Tab);wait(&mut app,&|r|r.controls[3].focused);
    key(CameraKey::ArrowRight);wait(&mut app,&|r|r.controls[3].value==60);
    // Actual orthographic camera: design 640x480, height 360 world units,
    // slider at (0,-80), width 80; select near right end in the game canvas.
    pointer(37137,47331,true);pointer(37137,47331,false);
    let moved=wait(&mut app,&|r|r.controls[3].value>=80&&r.controls[3].focused);
    assert!(moved.controls.iter().filter(|c|c.focused).count()==1);
    // Arm a button via native mouse, then reset (focus loss) before release:
    // it must never emit a second activation.
    pointer(20480,20935,true);wait(&mut app,&|r|r.controls[0].pressed);
    input.submit(session,CameraEvent::Reset);let canceled=wait(&mut app,&|r|!r.controls[0].pressed);
    assert_eq!(canceled.controls[0].activations,1);
    assert_eq!(app.ctx.scene,authored);assert_eq!(fs::read(&path).unwrap(),saved);
    println!("GD11D actual native focus and input; slider {}%, no reset activation",moved.controls[3].value);
    assert!(app.stop_managed_game(session).unwrap());let deadline=Instant::now()+Duration::from_secs(25);
    while app.poll_managed_game(){assert!(Instant::now()<deadline);thread::sleep(Duration::from_millis(20));}
    assert_eq!(app.game.last_terminal(),Some((session,GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))));
}

#[test]
#[ignore="requires paired Engine, Chromium and Windows Job"]
fn actual_gd11e_nested_panel_scroll_native(){
    use crate::{application::{ui_authoring as ui,game_debug::Report,camera_input::CameraEvent},domain::{NodeId,ComponentId,Vec2,Vec3,runtime_ui::{Panel,Control},ui_authoring::Region}};
    let (root,gui,mut app)=editor();app.screenshot=None;
    let path=root.0.join("assets/scenes/panels.scene");fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path,include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),"/sample-project/assets/scenes/runtime-sprite.scene"))).unwrap();
    for (name,color) in [("green",[18,230,105,255]),("red",[235,57,160,255])]{image::RgbaImage::from_pixel(8,8,image::Rgba(color)).save(root.0.join(format!("assets/{name}.png"))).unwrap();}
    app.ctx.refresh_assets();assert!(app.ctx.open_scene_document("db://assets/scenes/panels.scene"));
    app.ctx.profile.project.design_width=640.;app.ctx.profile.project.design_height=480.;
    let scene_root=app.ctx.scene.root;let outer=app.ctx.scene.create_node(scene_root,"Scroll Panel",None).unwrap();
    app.ctx.selection.select_node(outer);ui::set_panel(&mut app.ctx,Some(Panel{width:160.,height:120.,content_height:240.,offset:0.,step:120.})).unwrap();
    let inner=app.ctx.scene.create_node(outer,"Nested Clip Panel",None).unwrap();app.ctx.scene.node_mut(inner).unwrap().position.y=-100.;
    app.ctx.selection.select_node(inner);ui::set_panel(&mut app.ctx,Some(Panel{width:100.,height:100.,content_height:100.,offset:0.,step:40.})).unwrap();
    let green=NodeId(4);let base=app.ctx.scene.node(green).unwrap().components.clone();app.ctx.scene.reparent(green,outer,0).unwrap();app.ctx.scene.node_mut(green).unwrap().position=Vec3::new(0.,30.,0.);
    let red=app.ctx.scene.create_node(inner,"Nested Button",None).unwrap();let mut components=base;
    for c in &mut components{c.id=ComponentId(app.ctx.scene.alloc_id());}let n=app.ctx.scene.node_mut(red).unwrap();n.components=components;n.layer=33554432;
    for (id,name,size) in [(green,"green",Vec2::new(80.,40.)),(red,"red",Vec2::new(160.,60.))]{
        let url=format!("db://assets/{name}.png");let uuid=app.ctx.assets_repo().identity_for_url(&url).unwrap();let source=ui::load_image(&app.ctx,&uuid,&url).unwrap();
        let crop=ui::export_crop(&mut app.ctx,&source,Region{x:0,y:0,w:8,h:8},Vec2::new(0.5,0.5),&format!("Crop_{name}")).unwrap();
        app.ctx.selection.select_node(id);ui::assign_crop(&mut app.ctx,&crop,Some(size)).unwrap();
    }
    app.ctx.selection.select_node(red);ui::set_control(&mut app.ctx,Some(Control::default())).unwrap();
    app.ctx.save_scene();let authored=app.ctx.scene.clone();let saved=fs::read(&path).unwrap();
    let outer_uuid=crate::domain::asset::runtime_scene_node_uuid("db://assets/scenes/panels.scene",outer);
    app.play_managed_debug(gui.clone(),false).unwrap();let session=app.game.session().unwrap();
    let wait=|app:&mut EditorApp,condition:&dyn Fn(&Report)->bool|->std::sync::Arc<Report>{
        let deadline=Instant::now()+Duration::from_secs(390);loop{assert!(app.poll_managed_game(),"Game ended {:?}",app.game.last_terminal());if let Some(port)=&app.ctx.game_debug&&let Some(r)=port.report()&&condition(&r){return r;}assert!(Instant::now()<deadline,"Panel report timeout");thread::sleep(Duration::from_millis(20));}
    };
    let pixels=|app:&mut EditorApp,red_visible:bool|{
        let deadline=Instant::now()+Duration::from_secs(15);loop{
            if let Some(f)=&app.ctx.camera_frame{
                let [w,h]=f.size;let(mut g,mut r,mut min,mut max)=(0,0,w,0);
                for (i,p) in f.rgba.chunks_exact(4).enumerate(){
                    if [18u8,230,105].iter().zip(p).all(|(a,b)|a.abs_diff(*b)<=6){g+=1;}
                    if [235u8,57,160].iter().zip(p).all(|(a,b)|a.abs_diff(*b)<=6){r+=1;min=min.min(i%w);max=max.max(i%w);}
                }
                if !red_visible&&g>100&&r==0{return;}
                if red_visible&&r>100&&g==0{let expected=100.*h as f64/360.;assert!(((max-min+1) as f64-expected).abs()<8.,"Nested clipped width {}, expected {expected}",max-min+1);return;}
            }
            assert!(Instant::now()<deadline,"scroll palette not visible");assert!(app.poll_managed_game());thread::sleep(Duration::from_millis(20));
        }
    };
    let first=wait(&mut app,&|r|r.panels.len()==2&&r.controls.len()==1);assert!(!first.controls[0].enabled);pixels(&mut app,false);
    let input=app.ctx.camera_input.as_ref().unwrap().clone();
    input.submit(session,CameraEvent::Wheel{x:32768,y:32768,delta:120});
    let r=wait(&mut app,&|r|r.panels.iter().any(|p|p.target==outer_uuid&&p.offset==120.)&&r.controls[0].enabled);
    assert_eq!(r.controls[0].activations,0);pixels(&mut app,true);
    // Outside inner clip but inside raw 160-wide Sprite; must not activate.
    for down in [true,false]{input.submit(session,CameraEvent::Button{x:41642,y:29127,down});}
    let serial=r.serial;let outside=wait(&mut app,&|r|r.serial>=serial+2);assert_eq!(outside.controls[0].activations,0);
    for down in [true,false]{input.submit(session,CameraEvent::Button{x:32768,y:29127,down});}
    wait(&mut app,&|r|r.controls[0].activations==1);
    input.submit(session,CameraEvent::Wheel{x:32768,y:32768,delta:-120});
    wait(&mut app,&|r|r.panels.iter().any(|p|p.target==outer_uuid&&p.offset==0.)&&!r.controls[0].enabled);
    pixels(&mut app,false);assert_eq!(app.ctx.scene,authored);assert_eq!(fs::read(&path).unwrap(),saved);
    println!("GD11E nested Panel scroll offsets 0 → 120 → 0, actual clipped pixels and control hit");
    assert!(app.stop_managed_game(session).unwrap());let deadline=Instant::now()+Duration::from_secs(25);while app.poll_managed_game(){assert!(Instant::now()<deadline);thread::sleep(Duration::from_millis(20));}
    assert_eq!(app.game.last_terminal(),Some((session,GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))));
}

#[test]
#[ignore="requires paired Engine, Chromium and Windows Job"]
fn actual_gd11f_text_ime_locale_native(){
    use crate::{application::{ui_authoring as ui,game_debug::Report,camera_input::{CameraEvent,CameraKey}},domain::{NodeId,ComponentId,Vec2,Vec3,runtime_ui::{TextSpec,TextKind,Control,ControlKind},ui_authoring::Region}};
    let (root,gui,mut app)=editor();app.screenshot=None;
    let path=root.0.join("assets/scenes/text.scene");fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path,include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),"/sample-project/assets/scenes/runtime-sprite.scene"))).unwrap();
    image::RgbaImage::from_pixel(8,8,image::Rgba([255,255,255,255])).save(root.0.join("assets/text-carrier.png")).unwrap();
    app.ctx.refresh_assets();assert!(app.ctx.open_scene_document("db://assets/scenes/text.scene"));app.ctx.profile.project.design_width=640.;app.ctx.profile.project.design_height=480.;
    let label=NodeId(4);let base=app.ctx.scene.node(label).unwrap().components.clone();let scene_root=app.ctx.scene.root;
    let mut make=|name:&str,pos:Vec3|{
        let id=app.ctx.scene.create_node(scene_root,name,None).unwrap();let mut components=base.clone();
        for c in &mut components{c.id=ComponentId(app.ctx.scene.alloc_id());}
        let n=app.ctx.scene.node_mut(id).unwrap();n.position=pos;n.components=components;n.layer=33554432;id
    };
    let button=make("Vietnamese",Vec3::new(-100.,0.,0.));let field=make("Input",Vec3::new(80.,-80.,0.));app.ctx.scene.node_mut(label).unwrap().position=Vec3::new(0.,100.,0.);
    let uuid=app.ctx.assets_repo().identity_for_url("db://assets/text-carrier.png").unwrap();let src=ui::load_image(&app.ctx,&uuid,"db://assets/text-carrier.png").unwrap();
    let crop=ui::export_crop(&mut app.ctx,&src,Region{x:0,y:0,w:8,h:8},Vec2::new(0.5,0.5),"TextCarrier").unwrap();
    for (id,size) in [(label,Vec2::new(200.,60.)),(button,Vec2::new(80.,48.)),(field,Vec2::new(200.,50.))]{app.ctx.selection.select_node(id);ui::assign_crop(&mut app.ctx,&crop,Some(size)).unwrap();}
    app.ctx.selection.select_node(label);
    let t=TextSpec{value:"HELLO".into(),align:1,font_size:32,translations:std::collections::BTreeMap::from([("en".into(),"HELLO".into()),("vi".into(),"Xin chào".into())]),..Default::default()};
    ui::set_text(&mut app.ctx,Some(t)).unwrap();ui::set_language(&mut app.ctx,"en").unwrap();
    app.ctx.selection.select_node(button);ui::set_control(&mut app.ctx,Some(Control::default())).unwrap();ui::set_locale_switch(&mut app.ctx,Some("vi")).unwrap();
    app.ctx.selection.select_node(field);ui::set_text(&mut app.ctx,Some(TextSpec{kind:TextKind::Input,value:String::new(),placeholder:"Type here".into(),..Default::default()})).unwrap();
    ui::set_control(&mut app.ctx,Some(Control{kind:ControlKind::TextInput,tab_order:1,..Default::default()})).unwrap();
    app.ctx.save_scene();let authored=app.ctx.scene.clone();let saved=fs::read(&path).unwrap();
    let label_uuid=crate::domain::asset::runtime_scene_node_uuid("db://assets/scenes/text.scene",label);let field_uuid=crate::domain::asset::runtime_scene_node_uuid("db://assets/scenes/text.scene",field);
    app.play_managed_debug(gui.clone(),false).unwrap();let session=app.game.session().unwrap();
    let wait=|app:&mut EditorApp,condition:&dyn Fn(&Report)->bool|->std::sync::Arc<Report>{
        let deadline=Instant::now()+Duration::from_secs(120);loop{assert!(app.poll_managed_game(),"Game ended {:?}",app.game.last_terminal());if let Some(port)=&app.ctx.game_debug&&let Some(r)=port.report()&&condition(&r){return r;}assert!(Instant::now()<deadline,"Text report timeout");thread::sleep(Duration::from_millis(20));}
    };
    let first=wait(&mut app,&|r|r.texts.len()==2&&r.language.as_deref()==Some("en"));assert!(first.texts.iter().any(|t|t.target==label_uuid&&t.value=="HELLO"));
    let patch=|app:&EditorApp|->Vec<u8>{let f=app.ctx.camera_frame.as_ref().unwrap();let [w,h]=f.size;let mut pix=vec![];for y in h/8..h*3/8{let a=(y*w+w/4)*4;let b=(y*w+w*3/4)*4;pix.extend_from_slice(&f.rgba[a..b]);}pix};
    let initial=patch(&app);let white=|p:&[u8]|p.chunks_exact(4).filter(|v|v[0]>220&&v[1]>220&&v[2]>220).count();assert!(white(&initial)>20&&white(&initial)<initial.len()/8,"Text raster not visible or whole carrier rendered");
    let input=app.ctx.camera_input.as_ref().unwrap().clone();
    let key=|code|{input.submit(session,CameraEvent::Key{code,down:true});input.submit(session,CameraEvent::Key{code,down:false});};
    let text=|s:&str,composing:bool|{let end=if composing{s.encode_utf16().count() as u16}else{0};input.submit(session,CameraEvent::Text{text:s.to_owned(),composing,selection_start:end,selection_end:end});};
    for down in [true,false]{input.submit(session,CameraEvent::Button{x:32768,y:5000,down});}
    key(CameraKey::Tab);wait(&mut app,&|r|r.controls.iter().any(|c|c.kind==ControlKind::Button&&c.focused));key(CameraKey::Enter);
    wait(&mut app,&|r|r.language.as_deref()==Some("vi")&&r.texts.iter().any(|t|t.target==label_uuid&&t.value=="Xin chào"));
    let deadline=Instant::now()+Duration::from_secs(10);loop{let p=patch(&app);if p!=initial&&white(&p)>20{break;}assert!(Instant::now()<deadline,"locale glyph raster unchanged");assert!(app.poll_managed_game());thread::sleep(Duration::from_millis(20));}
    key(CameraKey::Tab);wait(&mut app,&|r|r.texts.iter().any(|t|t.target==field_uuid&&t.focused));
    text("Vi",true);wait(&mut app,&|r|r.texts.iter().any(|t|t.target==field_uuid&&t.composing&&t.value.is_empty()));
    text("Việt",false);wait(&mut app,&|r|r.texts.iter().any(|t|t.target==field_uuid&&!t.composing&&t.value=="Việt"));
    text(" Nam",false);wait(&mut app,&|r|r.texts.iter().any(|t|t.target==field_uuid&&t.value=="Việt Nam"));
    key(CameraKey::Backspace);wait(&mut app,&|r|r.texts.iter().any(|t|t.target==field_uuid&&t.value=="Việt Na"));
    key(CameraKey::Enter);wait(&mut app,&|r|r.texts.iter().any(|t|t.target==field_uuid&&t.submits==1));
    text("draft",true);wait(&mut app,&|r|r.texts.iter().any(|t|t.target==field_uuid&&t.composing));
    input.submit(session,CameraEvent::Reset);let reset=wait(&mut app,&|r|r.texts.iter().any(|t|t.target==field_uuid&&!t.composing&&!t.focused&&t.value=="Việt Na"));
    text("blocked",false);let after=wait(&mut app,&|r|r.serial>=reset.serial+2);assert!(after.texts.iter().any(|t|t.target==field_uuid&&t.value=="Việt Na"));
    assert_eq!(app.ctx.scene,authored);assert_eq!(fs::read(&path).unwrap(),saved);
    println!("GD11F localized glyph raster, native text/IME commit, edit, submit and reset verified");
    assert!(app.stop_managed_game(session).unwrap());let deadline=Instant::now()+Duration::from_secs(25);while app.poll_managed_game(){assert!(Instant::now()<deadline);thread::sleep(Duration::from_millis(20));}
    assert_eq!(app.game.last_terminal(),Some((session,GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))));
}

fn gd12a_fixture(app:&mut EditorApp,root:&Root)->crate::application::material_preview::Request{
    use crate::{application::{material_preview::Request,scene3d::Stamp},domain::Color};
    copy_camera_assets(&root.0,AURORA_ASSETS);
    image::RgbaImage::from_pixel(8,8,image::Rgba([255,255,255,255])).save(root.0.join("assets/preview-white.png")).unwrap();
    app.ctx.refresh_assets();
    let url="db://assets/aurora.mtl";
    Request{url:url.into(),material:app.ctx.assets_repo().identity_for_url(url).unwrap(),
        source:app.ctx.assets_repo().read_text(url).unwrap(),pass:0,
        texture:app.ctx.assets_repo().identity_for_url("db://assets/preview-white.png").unwrap(),
        background:Color::rgba(36,42,51,255),stamp:Stamp::capture(&app.ctx)}
}

#[test]
fn gd12a_material_preview_and_assign_preserve_scene_and_undo(){
    use crate::{application::{material_preview as m,scene3d::Stamp},domain::{NodeId,ComponentId,Value}};
    let (root,_,mut app)=editor();
    app.ctx.scene=serde_json::from_str(include_str!(concat!(env!("CARGO_MANIFEST_DIR"),"/sample-project/assets/scenes/runtime-sprite-material.scene"))).unwrap();
    let mut req=gd12a_fixture(&mut app,&root);
    let original=app.ctx.scene.clone();
    let s=m::prepare(&app.ctx,&req).unwrap();
    assert_eq!(s.scene.len(),4);assert!(s.scene_url.is_none()&&s.interfaces.is_empty()&&s.implementations.is_empty());
    assert_eq!(s.design,(640.,360.));ManagedGameProfile::SpriteStack.validate_scene(&s).unwrap();
    assert_eq!(app.ctx.scene,original);assert!(app.ctx.history.is_empty());
    let mut invalid=req.clone();invalid.pass=16;assert!(m::prepare(&app.ctx,&invalid).is_err());
    invalid=req.clone();invalid.source.push(' ');assert!(m::prepare(&app.ctx,&invalid).is_err());
    invalid=req.clone();invalid.texture=req.material.clone();assert!(m::prepare(&app.ctx,&invalid).is_err());
    let target=(NodeId(2),ComponentId(20));
    assert!(m::targets(&app.ctx).iter().any(|(n,c,_)|(*n,*c)==target));
    m::assign(&mut app.ctx,&req.url,&req.material,&req.source,0,target).unwrap();
    let f=app.ctx.scene.node(target.0).unwrap().component_by_id(target.1).unwrap();
    assert_eq!(f.get("passIndex"),Some(&Value::Int(0)));
    assert_eq!(f.get("materialAsset"),Some(&Value::Asset(Some(req.material.clone()))));
    let was=original.node(target.0).unwrap().component_by_id(target.1).unwrap();
    for k in ["filterLayers","stencilLayers","stencil","featureName","injectionPoint"]{assert_eq!(f.get(k),was.get(k));}
    assert_eq!(f.enabled,was.enabled);assert!(m::prepare(&app.ctx,&req).is_err());
    app.ctx.undo();assert_eq!(app.ctx.scene,original);app.ctx.redo();
    assert_eq!(app.ctx.scene.node(target.0).unwrap().component_by_id(target.1).unwrap().get("passIndex"),Some(&Value::Int(0)));
    app.ctx.undo();
    assert!(app.ctx.set_editor_node_locked(target.0,true));
    assert!(m::assign(&mut app.ctx,&req.url,&req.material,&req.source,1,target).is_err());
    assert!(app.ctx.set_editor_node_locked(target.0,false));
    req.stamp=Stamp::capture(&app.ctx);
    fs::remove_file(root.0.join("assets/aurora.effect.meta")).unwrap();
    assert!(m::prepare(&app.ctx,&req).is_err());
    assert_eq!(app.ctx.scene,original);
}

#[test]
#[ignore = "requires Engine, Chromium and Windows Job"]
fn actual_gd12a_material_pass_preview(){
    use crate::application::{UiRequest,scene3d::Stamp};
    let (root,gui,mut app)=editor();app.screenshot=None;
    let mut req=gd12a_fixture(&mut app,&root);
    let before=app.ctx.scene.clone();
    let source=fs::read(root.0.join("assets/aurora.mtl")).unwrap();
    for pass in [0,1]{
        req.pass=pass;req.stamp=Stamp::capture(&app.ctx);
        app.ctx.ui_requests.push(UiRequest::PreviewMaterial(req.clone()));app.process_scene3d_requests(&gui);
        let session=app.game.session().expect("Material preview reserves native host");
        let deadline=Instant::now()+Duration::from_secs(390);
        loop{
            assert!(app.poll_managed_game(),"Material preview ended {:?}",app.game.last_terminal());
            if app.ctx.camera_frame.as_ref().is_some_and(|f|f.director_frame>0){break;}
            assert!(Instant::now()<deadline,"Material preview frame deadline");thread::sleep(Duration::from_millis(20));
        }
        let f=app.ctx.camera_frame.as_ref().unwrap();assert_eq!(f.session,session);
        let [w,h]=f.size;
        let count=|right:bool,color:[u8;3]|f.rgba.chunks_exact(4).enumerate().filter(|(i,p)|((*i%w>=w/2)==right)&&p[..3].iter().zip(color).all(|(a,b)|a.abs_diff(b)<=5)).count();
        let left=count(false,[255,255,255]);let rose=count(true,[255,75,158]);let cyan=count(true,[45,234,255]);let pink=count(true,[255,45,234]);
        assert!(left>w*h/30,"original white carrier missing {left}");
        if pass==0{assert!(rose>w*h/30&&cyan<20&&pink<20,"wrong pass 0: {rose} {cyan} {pink}");}
        else{assert!(cyan>w*h/60&&pink>w*h/60&&rose<20,"wrong pass 1: {rose} {cyan} {pink}");}
        assert!(app.ctx.camera_input.is_none()&&app.ctx.debug_source.is_none());
        assert_eq!(app.ctx.scene,before);assert_eq!(fs::read(root.0.join("assets/aurora.mtl")).unwrap(),source);
        println!("GD12a selected pass {pass}: original={left} rose={rose} cyan={cyan} pink={pink} ({w}x{h})");
        assert!(app.stop_managed_game(session).unwrap());let deadline=Instant::now()+Duration::from_secs(25);
        while app.poll_managed_game(){assert!(Instant::now()<deadline);thread::sleep(Duration::from_millis(20));}
        assert_eq!(app.game.last_terminal(),Some((session,GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))));
        assert!(app.ctx.material_preview.is_none()&&!app.ctx.runtime_reserved());
    }
}

#[test]
fn gd12_graph_compile_and_particle_metadata_roundtrip(){
    use crate::{application::{rendering_authoring as r,ui_authoring as ui},domain::{NodeId,shader_graph::Graph,particles::Emitter,Value}};
    let (root,_,mut app)=editor();
    app.ctx.scene=serde_json::from_str(include_str!(concat!(env!("CARGO_MANIFEST_DIR"),"/sample-project/assets/scenes/runtime-sprite.scene"))).unwrap();
    let g=Graph::default();
    let url=r::export(&mut app.ctx,"TestGraph",&g).unwrap();
    let bytes=app.ctx.assets_repo().read_text(&url).unwrap();
    assert!(r::export(&mut app.ctx,"TestGraph",&g).is_err());
    assert_eq!(app.ctx.assets_repo().read_text(&url).unwrap(),bytes);
    assert!(app.ctx.inspect_material(&bytes).is_ok());
    let source=fs::read(root.0.join("assets/TestGraph_Generated/graph.effect")).unwrap();
    let mut invalid=g.clone();invalid.body.output=99;assert!(r::export(&mut app.ctx,"Bad",&invalid).is_err());
    assert_eq!(fs::read(root.0.join("assets/TestGraph_Generated/graph.effect")).unwrap(),source);
    app.ctx.selection.select_node(NodeId(4));let before=app.ctx.scene.clone();
    assert_eq!(app.ctx.scene.node(NodeId(4)).unwrap().component("cc.Sprite").unwrap().get("type"),Some(&Value::Enum(0)));
    ui::set_particles(&mut app.ctx,Some(Emitter::default())).unwrap();
    let after=app.ctx.scene.clone();assert!(after.runtime_ui.particles.contains_key(&NodeId(4)));
    let encoded=serde_json::to_string(&after).unwrap();assert_eq!(serde_json::from_str::<crate::domain::Scene>(&encoded).unwrap(),after);
    app.ctx.undo();assert_eq!(app.ctx.scene,before);app.ctx.redo();assert_eq!(app.ctx.scene,after);
    let mut invalid=Emitter::default();invalid.capacity=65;assert!(ui::set_particles(&mut app.ctx,Some(invalid)).is_err());
    assert_eq!(app.ctx.scene,after);
}

#[test]
#[ignore = "requires Engine, Chromium and Windows Job"]
fn actual_gd12_full_shader_particles_frame_debugger(){
    use crate::{application::{rendering_authoring as r,ui_authoring as ui,material_preview as mp,scene3d::Stamp,game_debug::{Operation,Report}},domain::{NodeId,Color,Vec3,shader_graph::{Graph,Kind,Node},particles::Emitter}};
    let (root,gui,mut app)=editor();app.screenshot=None;
    let req=gd12a_fixture(&mut app,&root);
    let mut g=Graph::default();let mut color=Node::new(4,Kind::Color);color.color=Color::rgba(30,230,100,255);g.body.nodes.push(color);g.body.output=4;
    let url=r::export(&mut app.ctx,"NativeGraph",&g).unwrap();
    let mut req=mp::Request{url:url.clone(),material:app.ctx.assets_repo().identity_for_url(&url).unwrap(),source:app.ctx.assets_repo().read_text(&url).unwrap(),pass:0,stamp:Stamp::capture(&app.ctx),..req};
    req.background=Color::rgba(36,42,51,255);
    let snapshot=mp::prepare(&app.ctx,&req).unwrap();let mut scene=snapshot.scene;
    let owner:NodeId=scene.nodes().find(|n|n.name=="Material").unwrap().id;
    scene.node_mut(owner).unwrap().position=Vec3::new(30.,0.,0.);
    let path=root.0.join("assets/particles.scene");fs::write(&path,serde_json::to_vec_pretty(&scene).unwrap()).unwrap();
    app.ctx.refresh_assets();assert!(app.ctx.open_scene_document("db://assets/particles.scene"));
    app.ctx.profile.project.design_width=640.;app.ctx.profile.project.design_height=360.;
    app.ctx.selection.select_node(owner);
    let emitter=Emitter{seed:42,capacity:8,rate:0.,burst:1,lifetime:10.,looped:false,radius:0.,direction:0.,spread:0.,speed_min:30.,speed_max:30.,gravity:0.,size_start:40.,size_end:40.,color_start:Color::WHITE,color_end:Color::WHITE};
    ui::set_particles(&mut app.ctx,Some(emitter)).unwrap();app.ctx.save_scene();let saved=fs::read(&path).unwrap();let authored=app.ctx.scene.clone();
    app.play_managed_debug(gui.clone(),false).unwrap();let id=app.game.session().unwrap();
    let wait=|app:&mut EditorApp,p:&dyn Fn(&Report)->bool|->std::sync::Arc<Report>{
        let deadline=Instant::now()+Duration::from_secs(390);loop{assert!(app.poll_managed_game(),"GD12 native ended {:?}",app.game.last_terminal());if let Some(port)=&app.ctx.game_debug&&let Some(report)=port.report()&&p(&report){return report;}assert!(Instant::now()<deadline,"GD12 report timeout");thread::sleep(Duration::from_millis(20));}
    };
    let first=wait(&mut app,&|r|r.rendering.as_ref().is_some_and(|d|d.passes.iter().any(|p|p.override_mode==3&&p.instances==1))&&r.particles.iter().any(|p|p.alive==1));
    assert!(first.rendering.as_ref().unwrap().cache_misses>0);
    let port=app.ctx.game_debug.as_ref().unwrap().clone();assert!(port.submit(Operation::Pause));
    let paused=wait(&mut app,&|r|r.paused&&r.ack>first.ack);
    let frame_wait=|app:&mut EditorApp,frame:u64|{
        let deadline=Instant::now()+Duration::from_secs(30);loop{if app.ctx.camera_frame.as_ref().is_some_and(|f|f.director_frame>=frame){break;}assert!(app.poll_managed_game()&&Instant::now()<deadline);thread::sleep(Duration::from_millis(20));}
    };
    frame_wait(&mut app,paused.frame);
    let centroid=|app:&EditorApp|{let f=app.ctx.camera_frame.as_ref().unwrap();let mut n=0;let mut x=0;for (i,p) in f.rgba.chunks_exact(4).enumerate(){if p[0].abs_diff(30)<6&&p[1].abs_diff(230)<6&&p[2].abs_diff(100)<6{n+=1;x+=i%f.size[0];}}assert!(n>30,"Generated graph green particle absent");x as f64/n as f64};
    let x=centroid(&app);let mut report=paused;
    for _ in 0..12{let old=report.frame;let ack=report.ack;assert!(port.submit(Operation::Step));report=wait(&mut app,&|r|r.frame==old+1&&r.ack>ack&&r.paused);}
    frame_wait(&mut app,report.frame);let x2=centroid(&app);
    assert!(x2>x+3.,"Native particle did not move {x} to {x2}");
    assert_eq!(app.ctx.scene,authored);assert_eq!(fs::read(&path).unwrap(),saved);
    let d=report.rendering.as_ref().unwrap();assert!(d.passes.iter().any(|p|p.override_mode==3&&p.draws==1&&p.instances==1&&p.depth=="none"&&p.material_uuid.as_deref()==Some(req.material.as_str())));
    println!("GD12 generated graph actual green pixel centroid {x:.1} -> {x2:.1}; pass report {d:?}");
    assert!(app.stop_managed_game(id).unwrap());let deadline=Instant::now()+Duration::from_secs(25);while app.poll_managed_game(){assert!(Instant::now()<deadline);thread::sleep(Duration::from_millis(20));}
    assert_eq!(app.game.last_terminal(),Some((id,GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))));
}

#[test]
#[ignore="requires paired Engine, Chromium and Windows Job"]
fn actual_gd13_runtime_systems(){
    use crate::{application::{ui_authoring as ui,game_debug::{Operation,Report},camera_input::{CameraEvent,CameraKey}},domain::{NodeId,Vec2,Vec3,runtime_ui::{TextSpec,TextKind,Control,ControlKind},ui_authoring::Region,runtime_systems::{Config,Action,Grid,Service,Overrides}}};
    let (root,gui,mut app)=editor();app.screenshot=None;
    let url="db://assets/scenes/systems.scene";let path=root.0.join("assets/scenes/systems.scene");fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path,include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"),"/sample-project/assets/scenes/runtime-sprite.scene"))).unwrap();
    image::RgbaImage::from_pixel(8,8,image::Rgba([255,255,255,255])).save(root.0.join("assets/systems-carrier.png")).unwrap();
    app.ctx.refresh_assets();assert!(app.ctx.open_scene_document(url));
    app.ctx.profile.project.design_width=640.;app.ctx.profile.project.design_height=480.;
    app.ctx.profile.project.game_start_scene=Some(app.ctx.assets_repo().identity_for_url(url).unwrap());
    let field=NodeId(4);app.ctx.scene.node_mut(field).unwrap().position=Vec3::new(0.,0.,0.);
    let uuid=app.ctx.assets_repo().identity_for_url("db://assets/systems-carrier.png").unwrap();
    let src=ui::load_image(&app.ctx,&uuid,"db://assets/systems-carrier.png").unwrap();
    let crop=ui::export_crop(&mut app.ctx,&src,Region{x:0,y:0,w:8,h:8},Vec2::new(0.5,0.5),"SystemsCarrier").unwrap();
    app.ctx.selection.select_node(field);ui::assign_crop(&mut app.ctx,&crop,Some(Vec2::new(200.,50.))).unwrap();
    ui::set_text(&mut app.ctx,Some(TextSpec{kind:TextKind::Input,value:String::new(),placeholder:"Type".into(),..Default::default()})).unwrap();
    ui::set_control(&mut app.ctx,Some(Control{kind:ControlKind::TextInput,..Default::default()})).unwrap();
    app.ctx.save_scene();let saved=fs::read(&path).unwrap();let authored=app.ctx.scene.clone();
    let config=Config{version:1,actions:vec![Action{name:"Jump".into(),dead_zone:0.2,bindings:vec!["Space".into()]}],
        services:vec![Service{name:"Score".into(),initial:7},Service{name:"Clock".into(),initial:3}],
        navigation:Some(Grid{width:6,height:5,cell_size:32,blocked:vec![2,4,8,11,14,20],start:[0,1],goal:[4,1]})};
    let base=app.ctx.profile.project.runtime_systems.clone();app.ctx.save_runtime_systems(&base,config.clone()).unwrap();
    let prefs=app.ctx.action_overrides.clone();let local=Overrides::from([("Jump".into(),vec!["KeyJ".into()])]);
    let project_path=root.0.join("settings/project.json");let defaults=fs::read(&project_path).unwrap();
    app.ctx.save_action_overrides(&prefs,local.clone()).unwrap();
    assert_eq!(fs::read(&project_path).unwrap(),defaults);
    app.ctx.load_settings();assert_eq!(app.ctx.profile.project.runtime_systems,config);assert_eq!(app.ctx.action_overrides,local);
    assert_eq!(app.ctx.game_snapshot(true).unwrap().0.runtime_systems.actions[0].bindings,vec!["KeyJ"]);
    assert_eq!(app.ctx.game_snapshot(false).unwrap().0.runtime_systems.actions[0].bindings,vec!["KeyJ"]);
    let wait=|app:&mut EditorApp,label:&str,condition:&dyn Fn(&Report)->bool|->std::sync::Arc<Report>{
        let deadline=Instant::now()+Duration::from_secs(180);
        loop{assert!(app.poll_managed_game(),"GD13 ended: {:?}",app.game.last_terminal());
            if let Some(port)=&app.ctx.game_debug&&let Some(r)=port.report()&&condition(&r){return r}
            assert!(Instant::now()<deadline,"GD13 {label} timeout: {:?}",app.ctx.game_debug.as_ref().and_then(|p|p.report()).map(|r|(r.serial,r.ack,r.frame,r.systems.clone(),r.texts.iter().map(|t|(t.focused,t.composing,t.value.clone())).collect::<Vec<_>>())));thread::sleep(Duration::from_millis(20));}
    };
    let check=|r:&Report|{let s=r.systems.as_ref().unwrap();assert_eq!(s.services.iter().map(|v|v.name.as_str()).collect::<Vec<_>>(),vec!["Score","Clock"]);
        assert!(s.services.iter().all(|v|v.persistent&&v.in_scene));assert_eq!(s.services[0].value,7);assert_eq!(s.services[1].value,3);
        assert_eq!(s.navigation.as_ref().unwrap().path,config.navigation.as_ref().unwrap().path([0,1],[4,1]));assert_eq!(s.actions[0].presses,0);};
    for project in [true,false]{
        app.play_managed_debug(gui.clone(),project).unwrap();let session=app.game.session().unwrap();
        let first=wait(&mut app,"initial startup",&|r|r.systems.as_ref().is_some_and(|s|s.services.len()==2));check(&first);
        let state=first.systems.as_ref().unwrap();let ids=state.services.iter().map(|s|s.id.clone()).collect::<Vec<_>>();
        if project{
            let input=app.ctx.camera_input.as_ref().unwrap().clone();
            let key=|code,down|input.submit(session,CameraEvent::Key{code,down});
            let click=||{for down in [true,false]{input.submit(session,CameraEvent::Button{x:32768,y:5000,down});}};
            click();
            let blank=wait(&mut app,"blank canvas captured",&|r|r.serial>first.serial&&r.systems.as_ref().is_some_and(|s|s.captured&&!s.text_focused)&&r.controls.iter().all(|c|!c.focused));
            key(CameraKey::Space,true);key(CameraKey::Space,false);
            let isolated=wait(&mut app,"old Space ignored",&|r|r.serial>=blank.serial+2&&r.systems.as_ref().is_some_and(|s|s.captured&&!s.text_focused)&&r.controls.iter().all(|c|!c.focused));assert_eq!(isolated.systems.as_ref().unwrap().actions[0].presses,0);
            key(CameraKey::KeyJ,true);
            let down=wait(&mut app,"J pressed",&|r|r.systems.as_ref().is_some_and(|s|s.actions[0].strength==1.&&s.actions[0].presses==1));
            input.submit(session,CameraEvent::Reset);
            let released=wait(&mut app,"J released on reset",&|r|r.serial>down.serial&&r.systems.as_ref().is_some_and(|s|s.actions[0].strength==0.&&s.actions[0].releases==1));
            key(CameraKey::KeyJ,true);key(CameraKey::KeyJ,false);
            let blurred=wait(&mut app,"blurred key ignored",&|r|r.serial>=released.serial+2);assert_eq!(blurred.systems.as_ref().unwrap().actions[0].presses,1);
            click();key(CameraKey::Tab,true);key(CameraKey::Tab,false);
            let focused=wait(&mut app,"text focus",&|r|r.texts.iter().any(|t|t.focused&&t.kind==TextKind::Input));
            key(CameraKey::KeyJ,true);key(CameraKey::KeyJ,false);
            let mut focused_key=wait(&mut app,"text key isolated",&|r|r.serial>=focused.serial+2);
            assert_eq!(focused_key.systems.as_ref().unwrap().actions[0].presses,1);
            if focused_key.texts.iter().any(|t|t.focused&&!t.value.is_empty()){
                key(CameraKey::Backspace,true);key(CameraKey::Backspace,false);
                focused_key=wait(&mut app,"clear focused native key",&|r|r.texts.iter().any(|t|t.focused&&t.value.is_empty()));
            }
            input.submit(session,CameraEvent::Text{text:"Vi".into(),composing:true,selection_start:2,selection_end:2});
            wait(&mut app,"IME preedit",&|r|r.serial>focused_key.serial&&r.texts.iter().any(|t|t.composing));
            input.submit(session,CameraEvent::Text{text:"Việt".into(),composing:false,selection_start:0,selection_end:0});
            let ime=wait(&mut app,"IME commit",&|r|r.texts.iter().any(|t|!t.composing&&t.value=="Việt"));assert_eq!(ime.systems.as_ref().unwrap().actions[0].presses,1);
            let port=app.ctx.game_debug.as_ref().unwrap().clone();assert!(port.submit(Operation::Pause));
            wait(&mut app,"pause",&|r|r.paused&&r.ack==1);
            assert!(port.submit(Operation::ServiceSet{name:"Score".into(),expected:7,value:19}));
            let changed=wait(&mut app,"service set",&|r|r.ack==2);assert!(changed.ok);assert_eq!(changed.systems.as_ref().unwrap().services[0].value,19);
            assert_eq!(changed.systems.as_ref().unwrap().services.iter().map(|s|s.id.clone()).collect::<Vec<_>>(),ids);
            assert!(port.submit(Operation::NavigationQuery{start:[0,1],goal:[5,0]}));
            let blocked=wait(&mut app,"no path",&|r|r.ack==3);assert!(blocked.ok);assert!(blocked.systems.as_ref().unwrap().navigation.as_ref().unwrap().path.is_none());
            println!("GD13 verified Space→J, native press/release, focus reset/IME isolation, ordered roots and live blocked route");
        }
        assert!(app.stop_managed_game(session).unwrap());let deadline=Instant::now()+Duration::from_secs(25);
        while app.poll_managed_game(){assert!(Instant::now()<deadline);thread::sleep(Duration::from_millis(20));}
        assert_eq!(app.game.last_terminal(),Some((session,GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))));
        assert_eq!(app.ctx.scene,authored);assert_eq!(fs::read(&path).unwrap(),saved);assert_eq!(fs::read(&project_path).unwrap(),defaults);
    }
    assert_eq!(app.ctx.profile.project.runtime_systems,config);
    assert_eq!(app.ctx.action_overrides,local);
    println!("GD13 native startup state fresh after verified Stop/Play Current; authored settings and scene unchanged");
}

#[test]
#[ignore="requires paired Engine, Chromium and Windows Job"]
fn actual_gd14_audio_mixer_pcm_native_meters(){
    use crate::{application::{game_debug::{Operation,Report},camera_input::CameraEvent},domain::{Component,ComponentId,Value,audio_mixer::{Bus,Effect,Mixer,Send}}};
    let (root,gui,mut app)=editor();app.screenshot=None;
    // A single nonmusical 4 kHz signal, not a soundtrack or recording.
    let rate=48000u32;
    let pcm=(0..rate*2).map(|i|((f64::from(i)*4000.*std::f64::consts::TAU/f64::from(rate)).sin()*16000.) as i16).flat_map(i16::to_le_bytes).collect::<Vec<_>>();
    let wav=crate::domain::audio_mixer::Wav{channels:1,rate,frames:(rate*2) as usize,pcm:&pcm}.trimmed(0.,2.).unwrap();
    for name in ["dry.wav","filtered.wav","comp.wav","high.wav","delay.wav"]{fs::write(root.0.join("assets").join(name),&wav).unwrap();}
    let quiet_pcm=(0..rate*2).map(|i|((f64::from(i)*4000.*std::f64::consts::TAU/f64::from(rate)).sin()*32.) as i16).flat_map(i16::to_le_bytes).collect::<Vec<_>>();
    let quiet_wav=crate::domain::audio_mixer::Wav{channels:1,rate,frames:(rate*2) as usize,pcm:&quiet_pcm}.trimmed(0.,2.).unwrap();
    fs::write(root.0.join("assets/comp-quiet.wav"),&quiet_wav).unwrap();
    app.ctx.refresh_assets();
    let dry=app.ctx.assets_repo().identity_for_url("db://assets/dry.wav").unwrap();
    let filtered=app.ctx.assets_repo().identity_for_url("db://assets/filtered.wav").unwrap();
    let comp=app.ctx.assets_repo().identity_for_url("db://assets/comp.wav").unwrap();
    let quiet=app.ctx.assets_repo().identity_for_url("db://assets/comp-quiet.wav").unwrap();
    let high=app.ctx.assets_repo().identity_for_url("db://assets/high.wav").unwrap();
    let delayed=app.ctx.assets_repo().identity_for_url("db://assets/delay.wav").unwrap();
    let snapshot=generic_camera_snapshot();app.ctx.scene=snapshot.scene;app.ctx.scene_url=None;
    app.ctx.profile.project.design_width=640.;app.ctx.profile.project.design_height=480.;
    for (name,clip,auto,looping) in [("Dry",&dry,true,true),("Filtered",&filtered,false,true),("Comp",&comp,false,true),("Quiet",&quiet,false,true),("High",&high,false,true),("Delay",&delayed,false,false)]{
        let n=app.ctx.scene.create_node(app.ctx.scene.root,name,None).unwrap();let id=ComponentId(app.ctx.scene.alloc_id());
        app.ctx.scene.node_mut(n).unwrap().components.push(Component{id,type_id:"cc.AudioSource".into(),enabled:true,props:[
            ("clip".into(),Value::Asset(Some(clip.clone()))),("volume".into(),Value::Float(1.)),
            ("loop".into(),Value::Bool(looping)),("playOnAwake".into(),Value::Bool(auto))
        ].into_iter().collect()});
    }
    let mut mixer=Mixer::default();let mut a=Bus::new("Dry");a.sends.push(Send{target:"SendBus".into(),gain_db:-6.});
    let mut b=Bus::new("Filtered");b.effects.push(Effect::LowPass{frequency:300.,q:0.707});
    let mut c=Bus::new("Comp");c.effects.push(Effect::Compressor{threshold:-48.,ratio:20.,attack:0.003,release:0.05});
    let mut h=Bus::new("High");h.effects.push(Effect::HighPass{frequency:12000.,q:0.707});
    let mut d=Bus::new("Delay");d.effects.push(Effect::Delay{seconds:1.4,wet:1.});
    mixer.buses.extend([a,b,Bus::new("SendBus"),c,h,d]);
    for (clip,id) in [(&dry,"Dry"),(&filtered,"Filtered"),(&comp,"Comp"),(&quiet,"Comp"),(&high,"High"),(&delayed,"Delay")]{mixer.routes.insert(clip.clone(),id.into());}
    let before=app.ctx.profile.project.audio_mixer.clone();app.ctx.save_audio_mixer(&before,mixer.clone()).unwrap();let project=fs::read(root.0.join("settings/project.json")).unwrap();let authored=app.ctx.scene.clone();
    app.ctx.load_settings();assert_eq!(app.ctx.profile.project.audio_mixer,mixer);
    app.play_managed_debug(gui.clone(),false).unwrap();let session=app.game.session().unwrap();
    let wait=|app:&mut EditorApp,label:&str,condition:&dyn Fn(&Report)->bool|->std::sync::Arc<Report>{
        let deadline=Instant::now()+Duration::from_secs(180);loop{
            assert!(app.poll_managed_game(),"GD14 game ended {:?}",app.game.last_terminal());
            if let Some(port)=&app.ctx.game_debug&&let Some(r)=port.report()&&condition(&r){return r}
            assert!(Instant::now()<deadline,"GD14 {label} report deadline: {:?}",app.ctx.game_debug.as_ref().and_then(|p|p.report()).map(|r|(r.serial,r.ack,r.paused,r.audio.clone())));thread::sleep(Duration::from_millis(20));}
    };
    let first=wait(&mut app,"locked startup",&|r|r.audio.is_some());let audio=first.audio.as_ref().unwrap();
    assert_eq!(audio.state,"locked");assert!(audio.sources.iter().all(|s|!s.playing));assert!(audio.buses.iter().all(|b|b.peak.is_none()));
    let dry_source=audio.sources.iter().find(|s|s.owner.is_some()&&s.clip==dry).unwrap().id.clone();
    let wet_source=audio.sources.iter().find(|s|s.owner.is_some()&&s.clip==filtered).unwrap().id.clone();
    let source_for=|clip:&str|audio.sources.iter().find(|s|s.owner.is_some()&&s.clip==clip).unwrap().id.clone();
    let comp_source=source_for(&comp);let quiet_source=source_for(&quiet);let high_source=source_for(&high);let delay_source=source_for(&delayed);
    let input=app.ctx.camera_input.as_ref().unwrap().clone();for down in [true,false]{input.submit(session,CameraEvent::Button{x:32768,y:32768,down});}
    let rms=|r:&Report,id:&str|r.audio.as_ref().and_then(|a|a.buses.iter().find(|b|b.id==id)).and_then(|b|b.rms).unwrap_or(-1.);
    let playing=wait(&mut app,"native click and autoplay",&|r|r.audio.as_ref().is_some_and(|a|a.state=="running"&&a.sources.iter().any(|s|s.id==dry_source&&s.playing))&&rms(r,"Dry")>0.15&&rms(r,"SendBus")>0.07);
    let original=rms(&playing,"Dry");let send=rms(&playing,"SendBus");assert!((send/original-10f64.powf(-6./20.)).abs()<0.11,"Actual send attenuation {original} {send}");
    let port=app.ctx.game_debug.as_ref().unwrap().clone();
    let bus=|id:&str,db:f64,mute:bool,solo:bool|Operation::AudioBus{bus:id.into(),gain_db:db,mute,solo};
    assert!(port.submit(bus("Dry",-12.,false,false)));
    let reduced=wait(&mut app,"-12dB",&|r|r.ack==1&&rms(r,"Dry")>0.03&&rms(r,"Dry")<original*0.4);assert!(reduced.ok);assert!((rms(&reduced,"Dry")/original-10f64.powf(-12./20.)).abs()<0.08);
    assert!(port.submit(bus("Dry",0.,true,false)));
    let muted=wait(&mut app,"mute and send",&|r|r.ack==2&&rms(r,"Dry")>=0.&&rms(r,"Dry")<0.005&&rms(r,"SendBus")>=0.&&rms(r,"SendBus")<0.005);assert!(muted.ok);
    assert!(port.submit(bus("Dry",0.,false,false)));wait(&mut app,"restore dry",&|r|r.ack==3&&rms(r,"Dry")>0.15);
    assert!(port.submit(Operation::AudioPlay{source:wet_source.clone(),offset:0.125}));
    let filtered_report=wait(&mut app,"lowpass",&|r|r.ack==4&&r.audio.as_ref().unwrap().sources.iter().any(|s|s.id==wet_source&&s.playing)&&rms(r,"Filtered")>0.00005&&rms(r,"Filtered")<0.035);
    assert!(filtered_report.ok);
    assert!(port.submit(bus("Filtered",0.,false,true)));
    let solo=wait(&mut app,"solo",&|r|r.ack==5&&rms(r,"Dry")>=0.&&rms(r,"Dry")<0.005&&rms(r,"SendBus")<0.005&&rms(r,"Filtered")>0.00005);assert!(solo.ok);
    println!("GD14 actual Web Audio analyser original RMS {original}, send {send}, -12dB {}, lowpass {}, mute/solo verified",rms(&reduced,"Dry"),rms(&solo,"Filtered"));
    assert!(port.submit(Operation::AudioStop{source:wet_source}));let stopped=wait(&mut app,"stop filtered",&|r|r.ack==6&&r.audio.as_ref().unwrap().sources.iter().filter(|s|s.playing).count()==1);assert!(stopped.ok);
    assert!(port.submit(bus("Filtered",0.,false,false)));wait(&mut app,"clear solo",&|r|r.ack==7&&rms(r,"Dry")>0.15);
    let reduction=|r:&Report|r.audio.as_ref().and_then(|a|a.buses.iter().find(|b|b.id=="Comp")).and_then(|b|b.compressor_reduction_db.first().copied());
    assert!(port.submit(Operation::AudioPlay{source:comp_source.clone(),offset:0.}));
    let compressed=wait(&mut app,"native compressor reduction",&|r|r.ack==8&&rms(r,"Comp")>0.001&&r.audio.as_ref().unwrap().sources.iter().any(|s|s.id==comp_source&&s.playing&&s.position>0.25)&&reduction(r).is_some_and(|db|db< -18.));assert!(compressed.ok);
    assert!(port.submit(Operation::AudioStop{source:comp_source}));
    wait(&mut app,"stop loud compressor",&|r|r.ack==9&&rms(r,"Comp")>=0.&&rms(r,"Comp")<0.005);
    assert!(port.submit(Operation::AudioPlay{source:quiet_source.clone(),offset:0.}));
    let quiet_report=wait(&mut app,"quiet compressor dynamics",&|r|r.ack==10&&rms(r,"Comp")>0.001&&r.audio.as_ref().unwrap().sources.iter().any(|s|s.id==quiet_source&&s.playing&&s.position>0.25)&&reduction(r).is_some_and(|db|db> -1.5));
    assert!(quiet_report.ok);
    // The -48 dB threshold and 32-count quiet PCM isolate the compressor
    // knee from the quiet fixture. The previous -36 dB case had actual
    // Chromium reduction ~-11.7 dB and a ~33:1 output ratio (125:1 input);
    // this fixture exercises a stronger real effect (~-23 dB, ~36:1 vs 500:1).
    // Native makeup gain is fixed for both signals: prove compression by
    // reduction AND measured loud/quiet dynamic range, not absolute RMS.
    let dynamic_ratio=rms(&compressed,"Comp")/rms(&quiet_report,"Comp");
    assert!(dynamic_ratio>1.&&dynamic_ratio<(16000./32.)/8.,"Native compressor did not reduce dynamic range {dynamic_ratio}");
    println!("GD14 native compressor reduction {:?}, quiet {:?}, actual dynamic ratio {dynamic_ratio}",reduction(&compressed),reduction(&quiet_report));
    assert!(port.submit(Operation::AudioStop{source:quiet_source}));wait(&mut app,"stop quiet compressor",&|r|r.ack==11&&rms(r,"Comp")>=0.&&rms(r,"Comp")<0.005);
    assert!(port.submit(Operation::AudioPlay{source:high_source,offset:0.}));
    let hp=wait(&mut app,"highpass",&|r|r.ack==12&&rms(r,"High")>0.001&&rms(r,"High")<0.13);assert!(hp.ok);
    assert!(port.submit(Operation::AudioPlay{source:delay_source.clone(),offset:0.}));
    let early=wait(&mut app,"delay early",&|r|r.ack==13);assert!(early.ok);let v=early.audio.as_ref().unwrap().sources.iter().find(|s|s.id==delay_source).unwrap();
    assert!(v.playing&&v.position<1.2&&rms(&early,"Delay")>=0.&&rms(&early,"Delay")<0.005,"Delay emitted before its native offset");
    let late=wait(&mut app,"delay late",&|r|r.ack==13&&rms(r,"Delay")>0.15);
    println!("GD14 actual compressor RMS {}, highpass {}, delay early {} late {}",rms(&compressed,"Comp"),rms(&hp,"High"),rms(&early,"Delay"),rms(&late,"Delay"));
    assert!(port.submit(Operation::Pause));let paused=wait(&mut app,"pause",&|r|r.ack==14&&r.paused&&r.audio.as_ref().unwrap().sources.iter().all(|s|!s.playing));assert!(paused.ok);
    assert!(port.submit(Operation::Step));let stepped=wait(&mut app,"step",&|r|r.ack==15&&r.paused);assert_eq!(stepped.frame,paused.frame+1);assert!(stepped.audio.as_ref().unwrap().sources.iter().all(|s|!s.playing));
    assert!(port.submit(Operation::Resume));let resumed=wait(&mut app,"resume",&|r|r.ack==16&&!r.paused);assert!(resumed.audio.as_ref().unwrap().sources.iter().all(|s|!s.playing));
    assert!(app.stop_managed_game(session).unwrap());let deadline=Instant::now()+Duration::from_secs(25);
    while app.poll_managed_game(){assert!(Instant::now()<deadline);thread::sleep(Duration::from_millis(20));}
    assert_eq!(app.game.last_terminal(),Some((session,GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))));
    assert_eq!(app.ctx.scene,authored);assert_eq!(fs::read(root.0.join("settings/project.json")).unwrap(),project);assert_eq!(app.ctx.profile.project.audio_mixer,mixer);
    assert_eq!(fs::read(root.0.join("assets/dry.wav")).unwrap(),wav);assert_eq!(fs::read(root.0.join("assets/comp-quiet.wav")).unwrap(),quiet_wav);
}

#[test]
#[ignore = "requires Engine, Chromium and Windows Job"]
fn actual_gd18_generated_terrain_native_scene3d(){
    use crate::{application::{advanced_tools as edit,scene3d::{Projection,Stamp},scene3d_edit::{Viewport,pick}},domain::{advanced_tools::Terrain,NodeId,Vec3},infrastructure::layout_save_fixture::{LayoutSaveFixture,SCENE_URL}};
    let f=LayoutSaveFixture::new();let saved=f.bytes();let gui=egui::Context::default();
    let mut app=EditorApp::new(&gui,Some(f.root().join("unused.png")),None,None,
        LaunchOptions{project:Some(f.root().to_owned()),initial_scene:Some(SCENE_URL.into()),..Default::default()});
    app.screenshot=None;
    for id in [4,6,8]{app.ctx.scene.remove_subtree(NodeId(id)).unwrap();}
    let mut t=Terrain::default();t.color=[125,210,53];t.sculpt(4,4,0.5,false).unwrap();
    let mesh=t.bake().unwrap();let url=edit::publish(&mut app.ctx,"gd18_native_terrain",&mesh,None).unwrap();
    let mat_url=app.ctx.assets_repo().create_file("db://assets","gd18_white.mtl",br#"{"tint":[255,255,255]}"#).unwrap();app.ctx.refresh_assets();
    let id=app.ctx.asset(&url).unwrap().uuid.clone();let material=app.ctx.asset(&mat_url).unwrap().uuid.clone();
    let source=edit::MeshSource::load(&app.ctx,&id).unwrap();assert_eq!(source.mesh,mesh);
    let node=edit::place(&mut app.ctx,&source,&material,Vec3::ZERO).unwrap();assert_eq!(app.ctx.history.len(),1);f.assert_unchanged(&saved);
    let stamp=Stamp::capture(&app.ctx);let session=app.play_scene3d(gui.clone(),Projection::Perspective,stamp).unwrap();app.workbench.handle_requests(&mut app.ctx,&app.reg);
    let deadline=Instant::now()+Duration::from_secs(390);
    while app.game.phase()!=Some(GameRuntimePhase::Running){assert!(Instant::now()<deadline);assert!(app.poll_managed_game(),"GD18 session ended: {:?}",app.game.last_terminal());thread::sleep(Duration::from_millis(20));}
    let s=app.ctx.scene3d.as_ref().unwrap();assert_eq!(s.capture.owners,1);assert_eq!(s.capture.geometry[0].id,node);
    let frame=s.accepted_frame(&app.ctx).unwrap();let view=Viewport::new(s.navigation,frame.size).unwrap();let [w,h]=frame.size;
    let mut seen=0;let mut picked=0;
    for (i,p) in frame.rgba.chunks_exact(4).enumerate().step_by(7){
        if [125u8,210,53].iter().zip(p).all(|(a,b)|a.abs_diff(*b)<=5){
            seen+=1;let uv=[((i%w) as f64+0.5)/w as f64,((i/w) as f64+0.5)/h as f64];if pick(&s.capture.geometry,view,uv)==Some(node){picked+=1;}
        }
    }
    println!("GD18 generated terrain native colors/picks {picked}/{seen}");
    // Stop even on pixel failure, so the actual owned cleanup is always checked.
    let enough=seen>20&&picked*100>=seen*85;
    app.ctx.undo();assert!(!app.ctx.scene.contains(node));let stop=Instant::now()+Duration::from_secs(25);
    while app.poll_managed_game(){assert!(Instant::now()<stop);thread::sleep(Duration::from_millis(20));}
    assert_eq!(app.game.last_terminal(),Some((session,GameTerminal::Stopped(GameShutdownOutcome::PauseAndCloseConfirmed))));
    f.assert_unchanged(&saved);assert!(enough,"GD18 real generated mesh pixel/pick oracle failed");
}
