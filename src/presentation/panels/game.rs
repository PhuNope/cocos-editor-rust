//! Game panel (like Unity's Game view): the scene as the player sees it — design resolution,
//! letterboxed in a chosen aspect, the camera's clear colour, no gizmos or editor icons.
//! While visual preview runs, draw a detached authored graph/layout and
//! simulate button highlighting only. Managed Camera uses a separate texture.

mod input;

use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, pos2, vec2};

use crate::application::managed_game_lifecycle::{GameRuntimePhase, GameSessionId};
use crate::domain::{NodeId, Value, Vec2};
use crate::extension::api::{Panel, PanelEnv, SceneDraw};
use crate::presentation::theme;

const ASPECTS: [(&str, Option<f32>); 7] = [
    ("Design resolution", None),
    ("Free Aspect", Some(0.0)),
    ("16:9 Landscape", Some(16.0 / 9.0)),
    ("4:3 Landscape", Some(4.0 / 3.0)),
    ("9:16 Portrait", Some(9.0 / 16.0)),
    ("19.5:9 Phone", Some(19.5 / 9.0)),
    ("1:1", Some(1.0)),
];

struct CameraTexture {
    session: GameSessionId,
    pixels: std::sync::Weak<Vec<u8>>,
    handle: egui::TextureHandle,
}

#[derive(Default)]
pub struct GamePanel {
    camera_texture: Option<CameraTexture>,
    aspect: usize,
    stats: bool,
    last_click: Option<(u64, String)>,
}

impl Panel for GamePanel {
    fn ui(&mut self, ui: &mut Ui, env: &mut PanelEnv) {
        if let Some(phase) = env.ctx.game_phase {
            self.draw_camera(ui, phase, env);
            return;
        }
        self.camera_texture = None;
        let pal = theme::palette(ui);
        ui.horizontal_wrapped(|ui|{
            let can_play=!env.ctx.runtime_reserved()&&!env.ctx.playing;
            if ui.add_enabled(can_play,egui::Button::new("▶ Play Project (F5)")).clicked(){env.ctx.ui_requests.push(crate::application::UiRequest::PlayGameDebug(true));ui.ctx().request_repaint();}
            if ui.add_enabled(can_play,egui::Button::new("▶ Play Current (F6)")).clicked(){env.ctx.ui_requests.push(crate::application::UiRequest::PlayGameDebug(false));ui.ctx().request_repaint();}
            let scenes=env.ctx.assets.iter().filter(|a|a.asset_type=="scene"&&!a.is_dir&&!a.editor_only).map(|a|(a.uuid.clone(),a.url.clone())).collect::<Vec<_>>();
            let mut chosen=env.ctx.profile.project.game_start_scene.clone();
            let label=scenes.iter().find(|(id,_)|Some(id)==chosen.as_ref()).map_or("Choose startup scene",|(_,url)|url.as_str());
            ui.add_enabled_ui(can_play,|ui|{egui::ComboBox::from_id_salt("game-start-scene").selected_text(label).show_ui(ui,|ui|{
                for (id,url) in scenes.iter().take(256){ui.selectable_value(&mut chosen,Some(id.clone()),url);}
            });});
            if chosen!=env.ctx.profile.project.game_start_scene{env.ctx.profile.project.game_start_scene=chosen;env.ctx.save_settings(crate::application::settings::SettingsScope::Project);}
        });
        let project = &env.ctx.profile.project;
        let preview = env.ctx.visual_preview();
        let (dw, dh) = preview.map(|p| p.design())
            .unwrap_or((project.design_width, project.design_height));
        let (dw, dh) = (dw as f32, dh as f32);
        let fit = preview.map(|p| p.fit()).unwrap_or((project.fit_width, project.fit_height));
        let generation = preview.map(|p| p.generation());
        if self.last_click.as_ref().is_some_and(|(id, _)| Some(*id) != generation) {
            self.last_click = None;
        }
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("game-aspect").selected_text(ASPECTS[self.aspect].0).show_ui(ui, |ui| {
                for (i, (name, _)) in ASPECTS.iter().enumerate() {
                    ui.selectable_value(&mut self.aspect, i, *name);
                }
            });
            ui.checkbox(&mut self.stats, "Stats");
            ui.separator();
            let label = if env.ctx.playing { "⏹ Stop" } else { "▶ Visual Preview" };
            if ui.add_enabled(!env.ctx.runtime_reserved(), egui::Button::new(label))
                .on_hover_text("Editor visual preview (Ctrl+P); no Engine scripts or physics").clicked() {
                env.ctx.post("preview", serde_json::json!({ "target": "editor" }));
            }
            if ui.add_enabled(!env.ctx.runtime_reserved(), egui::Button::new("🌐 Preview in Browser")).clicked() {
                env.ctx.post("preview", serde_json::json!({ "target": "browser" }));
            }
        });
        ui.weak("Editor-only visual preview; no game scripts or physics runtime.");
        let area = ui.available_rect_before_wrap();
        let (_, resp) = ui.allocate_exact_size(area.size(), Sense::click());
        let painter = ui.painter_at(area);
        painter.rect_filled(area, 0.0, Color32::from_rgb(17, 17, 17));

        // Viewport for the chosen aspect, then design space fitted the way the project says.
        let aspect = match ASPECTS[self.aspect].1 {
            None => dw / dh,
            Some(a) if a <= 0.0 => area.width() / area.height().max(1.0),
            Some(a) => a,
        };
        let mut vw = area.width() - 8.0;
        let mut vh = vw / aspect;
        if vh > area.height() - 8.0 {
            vh = area.height() - 8.0;
            vw = vh * aspect;
        }
        let vp = Rect::from_center_size(area.center(), vec2(vw.max(1.0), vh.max(1.0)));
        let scale = match fit {
            (true, false) => vw / dw,
            (false, true) => vh / dh,
            _ => (vw / dw).min(vh / dh),
        };
        let to_screen = |q: Vec2| -> Pos2 { pos2(vp.center().x + (q.x as f32 - dw / 2.0) * scale, vp.center().y - (q.y as f32 - dh / 2.0) * scale) };

        let ctx_ref = &*env.ctx;
        let scene = ctx_ref.visual_preview().map(|p| p.scene()).unwrap_or(&ctx_ref.scene);
        let clear = scene.nodes()
            .filter_map(|n| n.component("cc.Camera"))
            .filter_map(|c| c.get("clearColor").and_then(Value::as_color))
            .next()
            .map(|c| Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a))
            .unwrap_or(Color32::from_rgb(51, 51, 51));
        let vp_painter = painter.with_clip_rect(vp);
        vp_painter.rect_filled(vp, 0.0, clear);

        let order: Vec<NodeId> = scene.descendants(scene.root).into_iter().skip(1).collect();
        let asset_path = |uuid: &str| ctx_ref.asset(uuid).and_then(|a| ctx_ref.assets_repo().absolute_path(&a.url));
        let mut drawn = 0;
        let mut buttons: Vec<(NodeId, String, [Pos2; 4])> = Vec::new();
        for id in &order {
            if !scene.active_in_hierarchy(*id) {
                continue;
            }
            let Some(node) = scene.node(*id) else { continue };
            let world = scene.world_affine(*id);
            for comp in node.components.iter().filter(|c| c.enabled) {
                for (_, d) in env.reg.scene_drawers.get(&comp.type_id).map(Vec::as_slice).unwrap_or(&[]) {
                    if d.only_when_selected() || d.editor_only() {
                        continue;
                    }
                    let sd = SceneDraw {
                        node,
                        component: comp,
                        schema: ctx_ref.schemas.get(&comp.type_id),
                        world,
                        to_screen: &to_screen,
                        zoom: scale,
                        selected: false,
                        active: true,
                        asset_path: &asset_path,
                    };
                    d.draw(&vp_painter, &sd);
                    drawn += 1;
                }
            }
            if node.component("cc.Button").is_some() {
                let sd_corners = {
                    let ut = node.component("cc.UITransform");
                    let size = ut.and_then(|c| c.get("contentSize")).and_then(Value::as_vec2).unwrap_or(Vec2::new(100.0, 40.0));
                    let a = ut.and_then(|c| c.get("anchorPoint")).and_then(Value::as_vec2).unwrap_or(Vec2::new(0.5, 0.5));
                    let (x0, y0) = (-a.x * size.x, -a.y * size.y);
                    [Vec2::new(x0, y0), Vec2::new(x0 + size.x, y0), Vec2::new(x0 + size.x, y0 + size.y), Vec2::new(x0, y0 + size.y)].map(|q| to_screen(world.apply(q)))
                };
                buttons.push((*id, node.name.clone(), sd_corners));
            }
        }

        // Interaction while previewing: hover highlight and clicks on buttons.
        if let Some(generation) = generation {
            let hover = ui.ctx().pointer_hover_pos().filter(|p| vp.contains(*p));
            let hit = |p: Pos2| buttons.iter().rev().find(|(_, _, c)| Rect::from_points(c).contains(p));
            if let Some((_, _, c)) = hover.and_then(hit) {
                vp_painter.add(egui::Shape::convex_polygon(c.to_vec(), Color32::from_white_alpha(28), Stroke::NONE));
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
            if resp.clicked()
                && let Some(p) = resp.interact_pointer_pos()
                && let Some((_, name, _)) = hit(p)
            {
                self.last_click = Some((generation, name.clone()));
                env.ctx.console.log(format!("[preview] Button clicked: {name}"));
            }
            painter.rect_stroke(vp.expand(2.0), 0.0, Stroke::new(2.0, pal.focus), egui::StrokeKind::Outside);
            painter.text(vp.left_top() + vec2(6.0, 4.0), Align2::LEFT_TOP, "▶ Visual preview", FontId::proportional(12.0), pal.focus);
            ui.ctx().request_repaint();
        }

        if self.stats {
            let r = Rect::from_min_size(vp.left_top() + vec2(8.0, 22.0), vec2(190.0, 62.0));
            painter.rect_filled(r, 3.0, Color32::from_black_alpha(160));
            let dt = ui.input(|i| i.stable_dt).max(1e-4);
            let lines = [
                format!("FPS: {:.0}", 1.0 / dt),
                format!("Draws: {drawn}   Nodes: {}", order.len()),
                format!("View: {:.0}×{:.0} (scale {:.2})", vw, vh, scale),
            ];
            for (i, l) in lines.iter().enumerate() {
                painter.text(r.left_top() + vec2(8.0, 6.0 + i as f32 * 18.0), Align2::LEFT_TOP, l, FontId::monospace(11.0), Color32::from_rgb(150, 240, 150));
            }
        }
        if let Some((_, c)) = &self.last_click
            && generation.is_some()
        {
            painter.text(vp.right_bottom() - vec2(6.0, 4.0), Align2::RIGHT_BOTTOM, format!("clicked {c}"), FontId::proportional(11.0), pal.text_weak);
        }
    }
}

impl GamePanel {
    fn draw_camera(&mut self, ui: &mut Ui,
        phase: GameRuntimePhase,
        env: &mut PanelEnv,
    ) {
        use crate::application::game_debug::Operation;
        let debug=env.ctx.game_debug.clone();
        let report=debug.as_ref().and_then(|d|d.report());
        let debug_pending=debug.as_ref().is_some_and(|d|d.pending());
        let is_debug=env.ctx.debug_source.is_some();
        let material_preview=env.ctx.material_preview.is_some();
        let paused=report.as_ref().is_some_and(|r|r.paused);
        let mut op=None;
        ui.horizontal_wrapped(|ui|{
            if let Some(name)=&env.ctx.material_preview{
                ui.strong("Material Preview · Engine V2");
                ui.label(name);
                if ui.add_enabled(phase!=GameRuntimePhase::Stopping,egui::Button::new("■ Stop (F8)")).clicked(){env.ctx.ui_requests.push(crate::application::UiRequest::StopGameDebug);ui.ctx().request_repaint();}
                ui.weak("Left: original Sprite · Right: selected Material pass. Private snapshot, no input.");
            }
            if is_debug{
                ui.strong("Managed Game Debug");
                if ui.add_enabled(phase!=GameRuntimePhase::Stopping,egui::Button::new("■ Stop (F8)")).clicked(){env.ctx.ui_requests.push(crate::application::UiRequest::StopGameDebug);ui.ctx().request_repaint();}
                let ready=report.is_some()&&!debug_pending;
                if ui.add_enabled(ready,egui::Button::new(if paused{"▶ Resume"}else{"⏸ Pause"})).clicked(){op=Some(if paused{Operation::Resume}else{Operation::Pause});}
                let frame_ready=report.as_ref().is_some_and(|r|env.ctx.camera_frame.as_ref().is_some_and(|f|f.director_frame>=r.frame));
                if ui.add_enabled(ready&&paused&&frame_ready,egui::Button::new("Step +1")).clicked(){op=Some(Operation::Step);}
                if ui.button("Remote Inspector").clicked(){env.ctx.ui_requests.push(crate::application::UiRequest::OpenPanel("remote-inspector".into()));}
                if ui.button("Profiler / Frame Debugger").clicked(){env.ctx.ui_requests.push(crate::application::UiRequest::OpenPanel("game-profiler".into()));}
                if debug_pending{ui.spinner();}else if paused{ui.label("Paused · native frame");}
            }
        });
        if let (Some(d),Some(op))=(&debug,op){
            if d.submit(op){
                if let (Some(f),Some(input))=(&env.ctx.camera_frame,&env.ctx.camera_input){input.submit(f.session,crate::application::camera_input::CameraEvent::Reset);}
                env.ctx.camera_captured=false;
            }
        }
        let frame = env.ctx.camera_frame.as_deref();
        ui.horizontal_wrapped(|ui| {
            ui.strong("Camera V2");
            if !paused&&!debug_pending&&let (Some(frame), Some(input)) = (frame, &env.ctx.camera_input) {
                let toggle = ui.checkbox(&mut env.ctx.camera_pilot, "Pilot demo")
                    .on_hover_text("Temporary ship in this session only. Drag or use WASD / arrows. Space centers it.");
                #[cfg(test)]
                ui.ctx().data_mut(|data| data.insert_temp(egui::Id::unique("camera-pilot"), toggle.rect));
                if toggle.changed() {
                    input.submit(frame.session, crate::application::camera_input::CameraEvent::Pilot {
                        enabled: env.ctx.camera_pilot,
                    });
                }
            }
            ui.label(match phase {
                GameRuntimePhase::Building => "Compiling scene…",
                GameRuntimePhase::Starting => "Starting Chromium…",
                GameRuntimePhase::Running if paused => "Paused · Game input released",
                GameRuntimePhase::Running if env.ctx.camera_captured => "Live · Esc to release",
                GameRuntimePhase::Running if material_preview => "Live pass comparison · read-only",
                GameRuntimePhase::Running => "Live · click image for input",
                GameRuntimePhase::Stopping => "Stopping…",
            });
            if let Some(frame) = frame.filter(|f| f.director_frame > 0) {
                ui.monospace(format!("Director #{}", frame.director_frame));
            }
        });
        let Some(frame) = frame.filter(|_| phase == GameRuntimePhase::Running) else {
            self.camera_texture = None;
            ui.add(egui::Spinner::new());
            return;
        };
        if env.ctx.camera_pilot {
            ui.weak("Drag ship · WASD / arrows to fly · Space to center");
        }
        let image = || egui::ColorImage::from_rgba_unmultiplied(frame.size, frame.rgba.as_slice());
        let pixels = std::sync::Arc::downgrade(&frame.rgba);
        let options = egui::TextureOptions::LINEAR;
        let texture = match &mut self.camera_texture {
            Some(cache) if cache.session == frame.session => {
                if !cache.pixels.ptr_eq(&pixels) {
                    cache.handle.set(image(), options);
                    cache.pixels = pixels;
                }
                &cache.handle
            }
            slot => &slot.insert(CameraTexture {
                session: frame.session,
                pixels,
                handle: ui.ctx().load_texture("camera-v2", image(), options),
            }).handle,
        };
        let area = ui.available_rect_before_wrap();
        let pixels = texture.size_vec2();
        let scale = (area.width() / pixels.x).min(area.height() / pixels.y).max(0.);
        let target = Rect::from_center_size(area.center(), pixels * scale);
        ui.painter().rect_filled(area, 0., Color32::from_rgb(17, 17, 17));
        ui.painter().image(texture.id(), target,
            Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)), Color32::WHITE);
        #[cfg(test)]
        ui.ctx().data_mut(|data| data.insert_temp(egui::Id::unique("camera-painted"),
            (frame.session.get(), frame.director_frame, texture.id(), texture.size(), target.is_positive())));
        if !material_preview&&(!is_debug||report.is_some()&&!paused&&!debug_pending){input::capture(ui, env.ctx, env.focused, target);}
        else{env.ctx.camera_visible=true;env.ctx.camera_captured=false;}
    }
}
