//! Keyboard shortcuts from data (`"win": "ctrl+shift+z"`), each posting a message.

use egui::{Key, Modifiers};

use crate::application::EditorContext;

#[derive(Clone, Debug, PartialEq)]
pub struct Chord {
    pub mods: Modifiers,
    pub key: Key,
}

pub fn parse(s: &str) -> Option<Chord> {
    let mut mods = Modifiers::NONE;
    let mut key = None;
    for part in s.split('+').map(|p| p.trim().to_lowercase()) {
        match part.as_str() {
            "ctrl" | "control" => mods.ctrl = true,
            "cmd" | "command" => mods.command = true,
            "shift" => mods.shift = true,
            "alt" | "option" => mods.alt = true,
            "" => key = Some(Key::Plus),
            k => key = parse_key(k),
        }
    }
    key.map(|key| Chord { mods, key })
}

fn parse_key(k: &str) -> Option<Key> {
    Some(match k {
        "delete" | "del" => Key::Delete,
        "backspace" => Key::Backspace,
        "enter" | "return" => Key::Enter,
        "esc" | "escape" => Key::Escape,
        "space" => Key::Space,
        "tab" => Key::Tab,
        "up" => Key::ArrowUp,
        "down" => Key::ArrowDown,
        "left" => Key::ArrowLeft,
        "right" => Key::ArrowRight,
        "=" => Key::Equals,
        "-" => Key::Minus,
        "," => Key::Comma,
        "." => Key::Period,
        "[" => Key::OpenBracket,
        "]" => Key::CloseBracket,
        other => Key::from_name(&other.to_uppercase()).or_else(|| Key::from_name(other))?,
    })
}

/// Check all shortcuts against this frame's key presses. `focused_panel` scopes `when`.
pub fn process(ctx_ui: &egui::Context, focused_panel: Option<&str>, ctx: &mut EditorContext) {
    // Also off while the Shortcuts window is recording a new key.
    if ctx_ui.egui_wants_keyboard_input() || ctx.store_get("__recording_shortcut").as_bool() == Some(true) {
        return;
    }
    let mut fired = Vec::new();
    let bindings = ctx.keymap.bindings();
    ctx_ui.input(|i| {
        for (_, s) in &bindings {
            if let Some(w) = &s.when
                && !w.split('|').any(|p| Some(p.trim()) == focused_panel)
            {
                continue;
            }
            let Some(ch) = parse(&s.key) else { continue };
            let pressed = i.events.iter().any(|e| matches!(e, egui::Event::Key { key, pressed: true, modifiers, repeat, .. } if *key == ch.key && mods_match(*modifiers, ch.mods) && (!*repeat || !matches!(s.message.as_str(), "toggle-scene-focus" | "next-dock-tab" | "previous-dock-tab" | "load-empty-scene" | "save-all-scenes" | "close-active-scene" | "reopen-closed-scene"))));
            if pressed {
                fired.push((s.message.clone(), s.args.clone()));
            }
        }
    });
    // One key press triggers at most one message per name.
    fired.dedup_by(|a, b| a.0 == b.0);
    for (m, a) in fired {
        ctx.post(&m, a);
    }
}

/// The chord pressed this frame as text (`ctrl+shift+k`), for recording a new shortcut.
pub fn recorded_chord(i: &egui::InputState) -> Option<String> {
    i.events.iter().find_map(|e| match e {
        egui::Event::Key { key, pressed: true, modifiers, .. } => {
            let mut parts = Vec::new();
            if modifiers.ctrl || modifiers.command {
                parts.push("ctrl".to_owned());
            }
            if modifiers.alt {
                parts.push("alt".to_owned());
            }
            if modifiers.shift {
                parts.push("shift".to_owned());
            }
            parts.push(key_name(*key));
            Some(parts.join("+"))
        }
        _ => None,
    })
}

fn key_name(k: Key) -> String {
    match k {
        Key::Delete => "delete".into(),
        Key::Backspace => "backspace".into(),
        Key::Enter => "enter".into(),
        Key::Escape => "esc".into(),
        Key::Space => "space".into(),
        Key::Tab => "tab".into(),
        Key::ArrowUp => "up".into(),
        Key::ArrowDown => "down".into(),
        Key::ArrowLeft => "left".into(),
        Key::ArrowRight => "right".into(),
        Key::Equals => "=".into(),
        Key::Minus => "-".into(),
        Key::Comma => ",".into(),
        Key::Period => ".".into(),
        Key::OpenBracket => "[".into(),
        Key::CloseBracket => "]".into(),
        other => other.name().to_lowercase(),
    }
}

fn mods_match(have: Modifiers, want: Modifiers) -> bool {
    let ctrl = have.ctrl || have.command;
    ctrl == (want.ctrl || want.command) && have.shift == want.shift && have.alt == want.alt
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chords() {
        let c = parse("ctrl+shift+z").unwrap();
        assert!(c.mods.ctrl && c.mods.shift);
        assert_eq!(c.key, Key::Z);
        assert_eq!(parse("delete").unwrap().key, Key::Delete);
        assert_eq!(parse("f2").unwrap().key, Key::F2);
    }
}
