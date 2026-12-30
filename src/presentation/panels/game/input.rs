//! Capture belongs to the rendered image, never its letterbox or the whole window.
use egui::{Event, Key, PointerButton, Pos2, Rect, Ui};
use crate::application::{
    camera_input::{CameraEvent, CameraKey},
    EditorContext,
};

fn key_code(key: Key) -> Option<CameraKey> {
    Some(match key {
        Key::W => CameraKey::KeyW,
        Key::A => CameraKey::KeyA,
        Key::S => CameraKey::KeyS,
        Key::D => CameraKey::KeyD,
        Key::ArrowUp => CameraKey::ArrowUp,
        Key::ArrowDown => CameraKey::ArrowDown,
        Key::ArrowLeft => CameraKey::ArrowLeft,
        Key::ArrowRight => CameraKey::ArrowRight,
        Key::Space => CameraKey::Space,
        Key::Tab => CameraKey::Tab,
        Key::Enter => CameraKey::Enter,
        _ => return None,
    })
}

fn normalized(rect: Rect, point: Pos2) -> (u16, u16) {
    let axis = |v: f32| (v.clamp(0., 1.) * u16::MAX as f32).round() as u16;
    (axis((point.x - rect.min.x) / rect.width()), axis((point.y - rect.min.y) / rect.height()))
}

pub(super) fn capture(ui: &mut Ui, ctx: &mut EditorContext, focused: bool, target: Rect) {
    let (Some(frame), Some(input)) = (&ctx.camera_frame, &ctx.camera_input) else { return };
    if !target.is_positive() { return; }
    let response = ui.interact(target, egui::Id::unique(("camera-input", frame.session.get())),
        egui::Sense::click_and_drag());
    #[cfg(test)]
    ui.ctx().data_mut(|data| data.insert_temp(egui::Id::unique("camera-target"), target));
    let send = |event| input.submit(frame.session, event);
    let hit = response.hovered() || response.dragged();
    let captured = &mut ctx.camera_captured;
    if *captured && response.has_focus(){ui.ctx().memory_mut(|m|m.set_focus_lock_filter(response.id,egui::EventFilter{tab:true,horizontal_arrows:true,vertical_arrows:true,..Default::default()}));}
    ctx.camera_visible = true;
    let keyboard_busy = ui.ctx().egui_wants_keyboard_input() && !response.has_focus();
    ui.input(|state| {
        if !state.focused || !focused || keyboard_busy || state.key_pressed(Key::Escape) {
            if *captured { send(CameraEvent::Reset); }
            *captured = false;
            return;
        }
        for event in &state.events {
            match *event {
                Event::PointerButton { pos, button, pressed, .. } => {
                    let inside = hit && target.contains(pos);
                    if (pressed && !inside)||(!pressed && *captured && !target.contains(pos)) {
                        if *captured { send(CameraEvent::Reset); }
                        *captured = false;
                    } else if button == PointerButton::Primary && (inside || (!pressed && *captured)) {
                        if pressed { *captured = true; }
                        if *captured {
                            let (x, y) = normalized(target, pos);
                            send(CameraEvent::Button { x, y, down: pressed });
                        }
                    }
                }
                Event::PointerMoved(pos) if *captured && target.contains(pos) => {
                    let (x, y) = normalized(target, pos);
                    send(CameraEvent::Move { x, y });
                }
                Event::MouseWheel {delta,modifiers,..} if *captured&&!modifiers.command&&!modifiers.ctrl&&!modifiers.alt=>{
                    if let Some(pos)=state.pointer.hover_pos().filter(|p|target.contains(*p)){
                        let (x,y)=normalized(target,pos);let d=(-delta.y).round().clamp(-1200.,1200.) as i16;
                        if d!=0{send(CameraEvent::Wheel{x,y,delta:d});}
                    }
                }
                Event::Key { key, pressed, repeat: false, modifiers, .. } if *captured => {
                    if pressed && (modifiers.command || modifiers.ctrl || modifiers.alt) { continue; }
                    if let Some(code) = key_code(key) {
                        // egui delivers Tab with modifiers, not a separate Shift Key.
                        if code==CameraKey::Tab&&pressed&&modifiers.shift{send(CameraEvent::Key{code:CameraKey::ShiftLeft,down:true});}
                        send(CameraEvent::Key { code, down: pressed });
                        if code==CameraKey::Tab&&!pressed{send(CameraEvent::Key{code:CameraKey::ShiftLeft,down:false});}
                    }
                }
                Event::PointerGone if *captured => {
                    send(CameraEvent::Reset);
                    *captured = false;
                }
                _ => {}
            }
        }
    });
    if *captured {
        if !response.has_focus(){response.request_focus();}
        ui.painter().rect_stroke(target, 0., egui::Stroke::new(2., egui::Color32::from_rgb(71, 220, 174)),
            egui::StrokeKind::Inside);
    }else if response.has_focus(){response.surrender_focus();}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinates_are_relative_to_the_visible_image_and_clamp_drag_release() {
        let image = Rect::from_min_max(egui::pos2(80., 60.), egui::pos2(720., 420.));
        assert_eq!(normalized(image, image.center()), (32768, 32768));
        assert_eq!(normalized(image, egui::pos2(0., 600.)), (0, 65535));
        assert_eq!(normalized(image, image.min), (0, 0));
        assert_eq!(normalized(image, image.max), (65535, 65535));
        assert_eq!(key_code(Key::Space), Some(CameraKey::Space));
        assert_eq!(key_code(Key::Tab),Some(CameraKey::Tab));assert_eq!(key_code(Key::Enter),Some(CameraKey::Enter));
        assert_eq!(key_code(Key::Delete), None);
    }
}
