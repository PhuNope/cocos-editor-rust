//! Capture belongs to the rendered image, never its letterbox or the whole window.
use egui::{Event, Key, PointerButton, Pos2, Rect, Ui};
use crate::application::{
    camera_input::{CameraEvent, CameraKey},
    EditorContext,
};

fn key_code(key: Key, text_focus:bool) -> Option<CameraKey> {
    Some(match key {
        Key::B => CameraKey::KeyB,
        Key::C => CameraKey::KeyC,
        Key::E => CameraKey::KeyE,
        Key::F => CameraKey::KeyF,
        Key::G => CameraKey::KeyG,
        Key::H => CameraKey::KeyH,
        Key::I => CameraKey::KeyI,
        Key::J => CameraKey::KeyJ,
        Key::K => CameraKey::KeyK,
        Key::L => CameraKey::KeyL,
        Key::M => CameraKey::KeyM,
        Key::N => CameraKey::KeyN,
        Key::O => CameraKey::KeyO,
        Key::P => CameraKey::KeyP,
        Key::Q => CameraKey::KeyQ,
        Key::R => CameraKey::KeyR,
        Key::T => CameraKey::KeyT,
        Key::U => CameraKey::KeyU,
        Key::V => CameraKey::KeyV,
        Key::X => CameraKey::KeyX,
        Key::Y => CameraKey::KeyY,
        Key::Z => CameraKey::KeyZ,
        Key::Num0 => CameraKey::Digit0,
        Key::Num1 => CameraKey::Digit1,
        Key::Num2 => CameraKey::Digit2,
        Key::Num3 => CameraKey::Digit3,
        Key::Num4 => CameraKey::Digit4,
        Key::Num5 => CameraKey::Digit5,
        Key::Num6 => CameraKey::Digit6,
        Key::Num7 => CameraKey::Digit7,
        Key::Num8 => CameraKey::Digit8,
        Key::Num9 => CameraKey::Digit9,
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
        Key::Backspace if text_focus=>CameraKey::Backspace,Key::Delete if text_focus=>CameraKey::Delete,Key::Home if text_focus=>CameraKey::Home,Key::End if text_focus=>CameraKey::End,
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
    let has_input=ctx.scene.runtime_ui.texts.values().any(|t|t.kind==crate::domain::runtime_ui::TextKind::Input);
    let text_focus=ctx.game_debug.as_ref().and_then(|p|p.report()).map_or(has_input,|r|r.texts.iter().any(|t|t.focused&&t.kind==crate::domain::runtime_ui::TextKind::Input));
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
            if text_focus&&*captured{
                let text_event=|value:&str,composing:bool,range:Option<(usize,usize)>|{
                    let text:String=value.chars().filter(|c|!c.is_control()).take(256).collect();
                    let utf16=|n:usize|text.chars().take(n).map(char::len_utf16).sum::<usize>().min(512) as u16;
                    let (start,end)=if composing{range.map_or_else(||{let n=utf16(256);(n,n)},|(a,b)|(utf16(a),utf16(b)))}else{(0,0)};
                    send(CameraEvent::Text{text,composing,selection_start:start.min(end),selection_end:end});
                };
                match event{
                    Event::Text(s)|Event::Paste(s)=>{
                        if !state.events.iter().any(|e|matches!(e,Event::Ime(egui::ImeEvent::Commit(t)) if t==s)){text_event(s,false,None);}continue;
                    },
                    Event::Ime(egui::ImeEvent::Preedit{text,active_range_chars})=>{text_event(text,true,active_range_chars.as_ref().map(|r|(r.start,r.end)));continue;},
                    Event::Ime(egui::ImeEvent::Commit(text))=>{text_event(text,false,None);continue;},
                    Event::Ime(egui::ImeEvent::Disabled)=>{text_event("",true,None);continue;},
                    _=>{}
                }
            }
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
                    if text_focus&&pressed&&matches!(key,Key::A|Key::B|Key::C|Key::D|Key::E|Key::F|Key::G|Key::H|Key::I|Key::J|Key::K|Key::L|Key::M|Key::N|Key::O|Key::P|Key::Q|Key::R|Key::S|Key::T|Key::U|Key::V|Key::W|Key::X|Key::Y|Key::Z|Key::Num0|Key::Num1|Key::Num2|Key::Num3|Key::Num4|Key::Num5|Key::Num6|Key::Num7|Key::Num8|Key::Num9|Key::Space){continue;}
                    if let Some(code) = key_code(key,text_focus) {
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
        if text_focus{ui.output_mut(|o|o.ime=Some(egui::output::IMEOutput{purpose:egui::IMEPurpose::Normal,rect:target,cursor_rect:Rect::from_min_size(target.center(),egui::vec2(1.,20.)),should_interrupt_composition:false}));}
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
        assert_eq!(key_code(Key::Space,false), Some(CameraKey::Space));
        assert_eq!(key_code(Key::J,false), Some(CameraKey::KeyJ));
        assert_eq!(key_code(Key::Num7,false), Some(CameraKey::Digit7));
        assert_eq!(key_code(Key::Tab,false),Some(CameraKey::Tab));assert_eq!(key_code(Key::Enter,false),Some(CameraKey::Enter));
        assert_eq!(key_code(Key::Delete,false), None);
        assert_eq!(key_code(Key::Delete,true), Some(CameraKey::Delete));
        assert_eq!(key_code(Key::Backspace,true), Some(CameraKey::Backspace));
        assert_eq!(key_code(Key::Home,true), Some(CameraKey::Home));
        assert_eq!(key_code(Key::End,true), Some(CameraKey::End));
        assert_eq!(key_code(Key::Backspace,false), None);
    }
}
