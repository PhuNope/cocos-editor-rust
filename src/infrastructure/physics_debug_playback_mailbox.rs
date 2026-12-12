//! UI-to-worker single-slot handoff, separate from the authenticated HTTP
//! ledger. Never hold its mutex across I/O. No credentials or packet data.
use crate::application::physics_debug_playback::{PlaybackCommand, PlaybackError, PlaybackSnapshot,
    PlaybackState, PLAYBACK_COMMAND_TIMEOUT};
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaybackWorkerView {
    pub confirmed: PlaybackSnapshot,
    pub pending: Option<PlaybackCommand>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybackRequestError { Unavailable, Busy, InvalidTransition, Contended }

#[derive(Clone, Copy)]
pub(super) struct QueuedCommand {
    pub(super) command: PlaybackCommand,
    pub(super) submitted: Instant,
}

#[derive(Clone, Copy)]
enum Pending {
    Queued(QueuedCommand),
    Dispatching(QueuedCommand),
    Awaiting { request: QueuedCommand, sequence: u32 },
}

impl Pending {
    fn request(self) -> QueuedCommand {
        match self {
            Self::Queued(request) | Self::Dispatching(request) | Self::Awaiting { request, .. } => request,
        }
    }
}

#[derive(Default)]
pub(super) struct PlaybackMailbox {
    confirmed: Option<PlaybackSnapshot>,
    pending: Option<Pending>,
    closed: bool,
}

impl PlaybackMailbox {
    pub(super) fn view(&self) -> Option<PlaybackWorkerView> {
        Some(PlaybackWorkerView {
            confirmed: self.confirmed?,
            pending: self.pending.map(|pending| pending.request().command),
        })
    }

    pub(super) fn submit(&mut self, command: PlaybackCommand, now: Instant) -> Result<(), PlaybackRequestError> {
        let confirmed = self.confirmed.ok_or(PlaybackRequestError::Unavailable)?;
        if self.pending.is_some() { return Err(PlaybackRequestError::Busy); }
        if !matches!((confirmed.state, command),
            (PlaybackState::Running, PlaybackCommand::Pause) |
            (PlaybackState::Paused, PlaybackCommand::Resume | PlaybackCommand::Step)) {
            return Err(PlaybackRequestError::InvalidTransition);
        }
        self.pending = Some(Pending::Queued(QueuedCommand { command, submitted: now }));
        Ok(())
    }

    /// Publish only a server snapshot read after a successful local response
    /// write. Repeated confirmed state is allowed; unsolicited changes fail.
    pub(super) fn observe(&mut self, next: PlaybackSnapshot) -> Result<(), PlaybackError> {
        if self.closed { return Err(PlaybackError::Closed); }
        let Some(before) = self.confirmed else {
            if next.acknowledged_sequence != 0 || next.state != PlaybackState::Running || next.completed_steps != 0 {
                self.close();
                return Err(PlaybackError::InvalidResult);
            }
            self.confirmed = Some(next);
            return Ok(());
        };
        if next == before { return Ok(()); }
        let accepted = matches!(self.pending, Some(Pending::Awaiting { sequence, .. })
            if sequence == next.acknowledged_sequence);
        if !accepted {
            self.close();
            return Err(PlaybackError::WrongSequence);
        }
        // The authenticated HTTP ledger already validated transition and
        // exact step count. The mailbox correlates its own pending sequence.
        self.confirmed = Some(next);
        self.pending = None;
        Ok(())
    }

    /// Taking is not completion: keep the UI slot reserved until an ACK.
    pub(super) fn take(&mut self, now: Instant) -> Result<Option<QueuedCommand>, PlaybackError> {
        if self.closed { return Err(PlaybackError::Closed); }
        if self.pending.is_some_and(|pending| now.saturating_duration_since(pending.request().submitted) >= PLAYBACK_COMMAND_TIMEOUT) {
            self.close();
            return Err(PlaybackError::Expired);
        }
        if let Some(Pending::Queued(request)) = self.pending {
            self.pending = Some(Pending::Dispatching(request));
            Ok(Some(request))
        } else { Ok(None) }
    }

    pub(super) fn dispatched(&mut self, sequence: u32) -> Result<(), PlaybackError> {
        if let (Some(Pending::Dispatching(request)), Some(confirmed)) = (self.pending, self.confirmed) {
            if confirmed.acknowledged_sequence.checked_add(1) == Some(sequence) {
                self.pending = Some(Pending::Awaiting { request, sequence });
                return Ok(());
            }
        }
        self.close();
        Err(PlaybackError::WrongSequence)
    }

    pub(super) fn close(&mut self) {
        self.closed = true;
        self.confirmed = None;
        self.pending = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    fn snapshot(state: PlaybackState, completed_steps: u64, acknowledged_sequence: u32) -> PlaybackSnapshot {
        PlaybackSnapshot { state, completed_steps, acknowledged_sequence }
    }
    #[test]
    fn one_slot_stays_reserved_until_execution_ack() {
        let now = Instant::now();
        let mut mailbox = PlaybackMailbox::default();
        assert_eq!(mailbox.submit(PlaybackCommand::Pause, now), Err(PlaybackRequestError::Unavailable));
        let running = snapshot(PlaybackState::Running,0,0);
        mailbox.observe(running).unwrap();
        assert_eq!(mailbox.submit(PlaybackCommand::Step, now), Err(PlaybackRequestError::InvalidTransition));
        mailbox.submit(PlaybackCommand::Pause, now).unwrap();
        assert_eq!(mailbox.take(now).unwrap().unwrap().command,PlaybackCommand::Pause);
        assert!(mailbox.take(now).unwrap().is_none());
        assert_eq!(mailbox.submit(PlaybackCommand::Pause,now),Err(PlaybackRequestError::Busy));
        mailbox.dispatched(1).unwrap();
        mailbox.observe(running).unwrap();
        assert_eq!(mailbox.view().unwrap().confirmed,running);
        assert_eq!(mailbox.view().unwrap().pending,Some(PlaybackCommand::Pause));
        let paused = snapshot(PlaybackState::Paused,42,1);
        mailbox.observe(paused).unwrap();
        assert_eq!(mailbox.view().unwrap().pending,None);
        mailbox.submit(PlaybackCommand::Step,now).unwrap();
        mailbox.take(now).unwrap();
        mailbox.dispatched(2).unwrap();
        mailbox.observe(snapshot(PlaybackState::Paused,43,2)).unwrap();
        assert_eq!(mailbox.view().unwrap().confirmed.completed_steps,43);
    }

    #[test]
    fn timeout_covers_queue_and_dispatched_command_without_retry() {
        for dispatched in [false,true] {
            let now = Instant::now();
            let mut mailbox = PlaybackMailbox::default();
            mailbox.observe(snapshot(PlaybackState::Running,0,0)).unwrap();
            mailbox.submit(PlaybackCommand::Pause,now).unwrap();
            if dispatched {
                mailbox.take(now).unwrap();
                mailbox.dispatched(1).unwrap();
            }
            assert!(matches!(mailbox.take(now+Duration::from_secs(2)),Err(PlaybackError::Expired)));
            assert!(mailbox.view().is_none());
            assert_eq!(mailbox.submit(PlaybackCommand::Pause,now),Err(PlaybackRequestError::Unavailable));
        }
    }

    #[test]
    fn pending_command_is_not_idle_in_any_dispatch_phase() {
        let now = Instant::now();
        for phase in 0..3 {
            let mut mailbox = PlaybackMailbox::default();
            mailbox.observe(snapshot(PlaybackState::Running, 0, 0)).unwrap();
            mailbox.submit(PlaybackCommand::Pause, now).unwrap();
            if phase >= 1 { mailbox.take(now).unwrap().unwrap(); }
            if phase >= 2 { mailbox.dispatched(1).unwrap(); }
            assert_eq!(mailbox.view().unwrap().pending, Some(PlaybackCommand::Pause));
            mailbox.close();
            assert!(mailbox.view().is_none());
            assert_eq!(mailbox.submit(PlaybackCommand::Pause, now), Err(PlaybackRequestError::Unavailable));
            assert_eq!(mailbox.observe(snapshot(PlaybackState::Paused, 1, 1)), Err(PlaybackError::Closed));
        }
    }

    #[test]
    fn unsolicited_ack_or_close_cannot_reopen_mailbox() {
        let mut mailbox = PlaybackMailbox::default();
        let running = snapshot(PlaybackState::Running,0,0);
        mailbox.observe(running).unwrap();
        assert_eq!(mailbox.observe(snapshot(PlaybackState::Paused,1,1)),Err(PlaybackError::WrongSequence));
        assert!(mailbox.view().is_none());
        assert_eq!(mailbox.observe(running),Err(PlaybackError::Closed));
        let mut mailbox = PlaybackMailbox::default();
        mailbox.observe(running).unwrap();
        mailbox.close();
        assert_eq!(mailbox.observe(running),Err(PlaybackError::Closed));
    }
}
