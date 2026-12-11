//! Stateless egui playback controls. Rendering never submits an intent,
//! caches a confirmed state, or starts a runtime. The owner rechecks every
//! returned command against the current authored scene and worker.
use crate::{
    application::physics_debug_playback::{PlaybackCommand, PlaybackState},
    infrastructure::physics_debug_worker::PlaybackWorkerView,
};

fn label(command: PlaybackCommand) -> &'static str {
    match command {
        PlaybackCommand::Pause => "Pause",
        PlaybackCommand::Resume => "Resume",
        PlaybackCommand::Step => "Step",
    }
}

fn enabled(view: Option<PlaybackWorkerView>, command: PlaybackCommand) -> bool {
    view.is_some_and(|view| view.pending.is_none() && matches!(
        (view.confirmed.state, command),
        (PlaybackState::Running, PlaybackCommand::Pause) |
        (PlaybackState::Paused, PlaybackCommand::Resume | PlaybackCommand::Step)
    ))
}

pub(super) fn draw(ui: &mut egui::Ui, view: Option<PlaybackWorkerView>, unavailable: &str)
    -> Option<PlaybackCommand>
{
    let mut intent = None;
    for command in [PlaybackCommand::Pause, PlaybackCommand::Resume, PlaybackCommand::Step] {
        let response = ui.add_enabled(intent.is_none() && enabled(view, command), egui::Button::new(label(command)))
            .on_hover_text(match command {
                PlaybackCommand::Pause => "Pause physics simulation",
                PlaybackCommand::Resume => "Resume physics simulation",
                PlaybackCommand::Step => "Execute exactly one fixed step while paused",
            })
            .on_disabled_hover_text("Requires a confirmed compatible state and no pending command");
        #[cfg(test)]
        ui.ctx().data_mut(|data| data.insert_temp(egui::Id::unique(("test-playback-control", label(command))), response.rect));
        if response.clicked() { intent = Some(command); }
    }
    match view {
        Some(view) => {
            let confirmed = match view.confirmed.state {
                PlaybackState::Running => "Running",
                PlaybackState::Paused => "Paused",
            };
            let status = if let Some(command) = view.pending {
                format!("{confirmed} · {} pending", label(command))
            } else {
                format!("{confirmed} · ACK {}", view.confirmed.acknowledged_sequence)
            };
            ui.label(status).on_hover_text("Confirmed runtime state; pending commands are not executed yet. ACK counts commands, not simulation steps.");
        }
        None => { ui.weak(unavailable); }
    }
    intent
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::physics_debug_playback::PlaybackSnapshot;
    use egui::{Event, Id, PointerButton, Pos2, RawInput, Rect, vec2};

    fn view(state: PlaybackState, pending: Option<PlaybackCommand>) -> PlaybackWorkerView {
        PlaybackWorkerView { confirmed: PlaybackSnapshot {
            state, completed_steps: 20, acknowledged_sequence: 1,
        }, pending }
    }

    fn click(view: Option<PlaybackWorkerView>, command: PlaybackCommand) -> Vec<PlaybackCommand> {
        let gui = egui::Context::default();
        let mut intents = Vec::new();
        let mut frame = |events| {
            let input = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000., 300.))),
                events, focused: true, ..Default::default() };
            let mut output = gui.run_ui(input, |ui| {
                ui.horizontal(|ui| {
                    if let Some(intent) = draw(ui, view, "Unavailable") { intents.push(intent); }
                });
            });
            output.textures_delta.clear();
        };
        frame(vec![]);
        frame(vec![]);
        let pos = gui.data(|data| data.get_temp::<Rect>(Id::unique(("test-playback-control", label(command)))))
            .expect("Rendered control").center();
        frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(vec![Event::PointerButton { pos, button: PointerButton::Primary, pressed,
                modifiers: Default::default() }]);
        }
        frame(vec![]);
        intents
    }

    #[test]
    fn pointer_intents_require_confirmed_transition_and_never_repeat_on_render() {
        let running = Some(view(PlaybackState::Running, None));
        let paused = Some(view(PlaybackState::Paused, None));
        assert_eq!(click(running, PlaybackCommand::Pause), vec![PlaybackCommand::Pause]);
        assert!(click(running, PlaybackCommand::Resume).is_empty());
        assert!(click(running, PlaybackCommand::Step).is_empty());
        assert!(click(paused, PlaybackCommand::Pause).is_empty());
        assert_eq!(click(paused, PlaybackCommand::Resume), vec![PlaybackCommand::Resume]);
        assert_eq!(click(paused, PlaybackCommand::Step), vec![PlaybackCommand::Step]);
    }

    #[test]
    fn pending_or_missing_view_disables_every_pointer_intent() {
        for view in [None, Some(view(PlaybackState::Running, Some(PlaybackCommand::Pause))),
            Some(view(PlaybackState::Paused, Some(PlaybackCommand::Step))),
            Some(view(PlaybackState::Paused, Some(PlaybackCommand::Resume)))] {
            for command in [PlaybackCommand::Pause, PlaybackCommand::Resume, PlaybackCommand::Step] {
                assert!(click(view, command).is_empty());
            }
        }
    }
}
