//! Session-local, bounded editor-to-game input. No general command channel.
use std::sync::{Arc, Mutex};
use serde::Serialize;
use super::managed_game_lifecycle::GameSessionId;

const MAX_EVENTS: usize = 16;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub(crate) enum CameraKey {
    KeyW, KeyA, KeyS, KeyD, ArrowLeft, ArrowRight, ArrowUp, ArrowDown, Space,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "lowercase")]
pub(crate) enum CameraEvent {
    Move { x: u16, y: u16 },
    Button { x: u16, y: u16, down: bool },
    Key { code: CameraKey, down: bool },
    Pilot { enabled: bool },
    Reset,
}

#[derive(Clone)]
pub(crate) struct CameraInput {
    session: GameSessionId,
    pending: Arc<Mutex<Vec<CameraEvent>>>,
    notify: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl CameraInput {
    pub(crate) fn new(session: GameSessionId) -> Self {
        Self { session, pending: Arc::default(), notify: None }
    }

    pub(crate) fn with_notify(mut self, notify: impl Fn() + Send + Sync + 'static) -> Self {
        self.notify = Some(Arc::new(notify));
        self
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.pending.lock().expect("camera input queue").is_empty()
    }

    pub(crate) fn submit(&self, session: GameSessionId, event: CameraEvent) {
        if session != self.session { return; }
        let mut events = self.pending.lock().expect("camera input queue");
        let wake = events.is_empty();
        if matches!(event, CameraEvent::Move { .. })
            && matches!(events.last(), Some(CameraEvent::Move { .. })) {
            events.pop();
        }
        // Never drop just one release edge and leave the host holding a key.
        if events.len() >= MAX_EVENTS {
            // A toggle is persistent session state. Preserve its latest value
            // even when the transient movement queue has to be discarded.
            let pilot = std::iter::once(&event).chain(events.iter().rev())
                .find(|item| matches!(item, CameraEvent::Pilot { .. })).copied();
            events.clear();
            events.push(CameraEvent::Reset);
            events.extend(pilot);
        } else {
            events.push(event);
        }
        drop(events);
        if wake {
            if let Some(notify) = &self.notify { notify(); }
        }
    }

    pub(crate) fn take(&self) -> Vec<CameraEvent> {
        std::mem::take(&mut *self.pending.lock().expect("camera input queue"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::managed_game_lifecycle::ManagedGameLifecycle;

    #[test]
    fn submitting_an_empty_queue_wakes_once_per_batch_outside_the_lock() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let session = ManagedGameLifecycle::default().begin().unwrap();
        let queue = CameraInput::new(session);
        let reader = queue.clone();
        let wakes = Arc::new(AtomicUsize::new(0));
        let count = wakes.clone();
        let input = queue.with_notify(move || {
            assert!(!reader.is_empty());
            count.fetch_add(1, Ordering::Relaxed);
        });
        input.submit(session, CameraEvent::Reset);
        input.submit(session, CameraEvent::Reset);
        assert_eq!(wakes.load(Ordering::Relaxed), 1);
        assert_eq!(input.take().len(), 2);
        input.submit(session, CameraEvent::Reset);
        assert_eq!(wakes.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn preserves_taps_coalesces_moves_and_resets_on_overflow() {
        let mut ledger = ManagedGameLifecycle::default();
        let id = ledger.begin().unwrap();
        let input = CameraInput::new(id);
        for x in 1..500 { input.submit(id, CameraEvent::Move { x, y: 1 }); }
        let button = |down| CameraEvent::Button { x: 3, y: 4, down };
        input.submit(id, button(true));
        input.submit(id, button(false));
        assert_eq!(input.take(), [CameraEvent::Move { x: 499, y: 1 }, button(true), button(false)]);
        for _ in 0..=MAX_EVENTS { input.submit(id, button(true)); }
        assert_eq!(input.take(), [CameraEvent::Reset]);
        input.submit(id, CameraEvent::Pilot { enabled: true });
        for _ in 0..MAX_EVENTS { input.submit(id, button(true)); }
        assert_eq!(input.take(), [CameraEvent::Reset, CameraEvent::Pilot { enabled: true }]);
        for _ in 0..MAX_EVENTS { input.submit(id, button(true)); }
        input.submit(id, CameraEvent::Pilot { enabled: false });
        assert_eq!(input.take(), [CameraEvent::Reset, CameraEvent::Pilot { enabled: false }]);
        ledger.worker_joined(id, Err(super::super::managed_game_lifecycle::GameFailure::Build)).unwrap();
        let next = CameraInput::new(ledger.begin().unwrap());
        next.submit(id, button(true));
        assert!(next.take().is_empty());
    }
}
