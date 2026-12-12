//! Single-slot, session-bound playback command ledger. Pure application
//! policy: the infrastructure adapter MUST authenticate before exchange,
//! enforce HTTP budgets/deadlines, and close on ambiguous response delivery.
//! No socket, worker, credentials, renderer, or automatic command retry.
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

pub const MAX_PLAYBACK_PACKET_BYTES: usize = 1024;
pub const PLAYBACK_COMMAND_TIMEOUT: Duration = Duration::from_secs(2);
const MAX_SAFE_STEPS: u64 = 9_007_199_254_740_991;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlaybackCommand { Pause, Resume, Step }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PlaybackState { Running, Paused }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlaybackSnapshot {
    pub state: PlaybackState,
    pub completed_steps: u64,
    pub acknowledged_sequence: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackCommandPacket {
    version: u32,
    kind: &'static str,
    session: String,
    sequence: u32,
    command: PlaybackCommand,
}

#[derive(Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
enum InboundPacket {
    #[serde(rename = "physics-playback-poll")]
    Poll { version: u32, session: String },
    #[serde(rename = "physics-playback-ack")]
    Ack {
        version: u32, session: String, sequence: u32,
        state: PlaybackState,
        #[serde(rename = "completedSteps")]
        completed_steps: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlaybackExchange {
    Idle,
    Command(PlaybackCommandPacket),
    Acknowledged(PlaybackSnapshot),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaybackError {
    InvalidSession, Closed, Busy, InvalidTransition, SequenceExhausted,
    Expired, ByteBudget, Malformed, WrongVersion, WrongSession,
    UnexpectedPoll, UnexpectedAcknowledgement, WrongSequence, InvalidResult,
}

struct Pending {
    sequence: u32,
    command: PlaybackCommand,
    deadline: Instant,
    dispatched: bool,
}

/// Construct for an explicitly admitted continuous runtime; the transport
/// must not expose or exchange it before the first authenticated frame.
/// Running/0 is the initial lower bound on steps,
/// not telemetry of the current live world. The snapshot changes only on ack.
pub struct PlaybackSession {
    session: String,
    confirmed: PlaybackSnapshot,
    pending: Option<Pending>,
    closed: bool,
}

impl PlaybackSession {
    pub fn new(session: &str) -> Result<Self, PlaybackError> {
        if session.len() != 32 || !session.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f')) {
            return Err(PlaybackError::InvalidSession);
        }
        Ok(Self { session: session.into(), confirmed: PlaybackSnapshot {
            state: PlaybackState::Running, completed_steps: 0, acknowledged_sequence: 0,
        }, pending: None, closed: false })
    }

    pub fn confirmed(&self) -> Option<PlaybackSnapshot> {
        (!self.closed).then_some(self.confirmed)
    }

    pub fn pending_command(&self) -> Option<PlaybackCommand> {
        self.pending.as_ref().map(|pending| pending.command)
    }

    pub fn pending_deadline(&self) -> Option<Instant> {
        self.pending.as_ref().map(|pending| pending.deadline)
    }

    /// Stop, lost reply, disconnect, or transport failure revokes the ledger.
    /// Never reuse this instance for another runtime.
    pub fn close(&mut self) {
        self.closed = true;
        self.pending = None;
    }

    /// Owner must poll this even without inbound traffic. A command that
    /// expires before or after dispatch is terminal; delivery may be ambiguous.
    pub fn check_deadline(&mut self, now: Instant) -> Result<(), PlaybackError> {
        if self.closed { return Err(PlaybackError::Closed); }
        if self.pending.as_ref().is_some_and(|pending| now >= pending.deadline) {
            self.close();
            return Err(PlaybackError::Expired);
        }
        Ok(())
    }

    /// Invalid local transitions do not consume a sequence or mutate state.
    pub fn enqueue(&mut self, command: PlaybackCommand, now: Instant) -> Result<u32, PlaybackError> {
        self.check_deadline(now)?;
        if self.pending.is_some() { return Err(PlaybackError::Busy); }
        if !matches!((self.confirmed.state, command),
            (PlaybackState::Running, PlaybackCommand::Pause) |
            (PlaybackState::Paused, PlaybackCommand::Resume | PlaybackCommand::Step)) {
            return Err(PlaybackError::InvalidTransition);
        }
        let Some(sequence) = self.confirmed.acknowledged_sequence.checked_add(1) else {
            self.close();
            return Err(PlaybackError::SequenceExhausted);
        };
        self.pending = Some(Pending { sequence, command, deadline: now + PLAYBACK_COMMAND_TIMEOUT, dispatched: false });
        Ok(sequence)
    }

    /// Authenticated packets only. Unauthenticated/misrouted traffic must
    /// never reach this method or revoke a valid session. All authenticated
    /// protocol errors are terminal. After any uncertain response write,
    /// the adapter must call close before exposing results to the UI.
    pub fn exchange_authenticated(&mut self, bytes: &[u8], now: Instant) -> Result<PlaybackExchange, PlaybackError> {
        self.check_deadline(now)?;
        let result = self.exchange(bytes);
        if result.is_err() { self.close(); }
        result
    }

    fn exchange(&mut self, bytes: &[u8]) -> Result<PlaybackExchange, PlaybackError> {
        if bytes.len() > MAX_PLAYBACK_PACKET_BYTES { return Err(PlaybackError::ByteBudget); }
        let packet: InboundPacket = serde_json::from_slice(bytes).map_err(|_| PlaybackError::Malformed)?;
        match packet {
            InboundPacket::Poll { version, session } => {
                self.validate_envelope(version, &session)?;
                let Some(pending) = &mut self.pending else { return Ok(PlaybackExchange::Idle); };
                if pending.dispatched { return Err(PlaybackError::UnexpectedPoll); }
                pending.dispatched = true;
                Ok(PlaybackExchange::Command(PlaybackCommandPacket {
                    version: 1, kind: "physics-playback-command", session,
                    sequence: pending.sequence, command: pending.command,
                }))
            }
            InboundPacket::Ack { version, session, sequence, state, completed_steps } => {
                self.validate_envelope(version, &session)?;
                let pending = self.pending.as_ref().filter(|p| p.dispatched)
                    .ok_or(PlaybackError::UnexpectedAcknowledgement)?;
                if sequence != pending.sequence { return Err(PlaybackError::WrongSequence); }
                let valid = completed_steps <= MAX_SAFE_STEPS && match pending.command {
                    PlaybackCommand::Pause => state == PlaybackState::Paused
                        && completed_steps >= self.confirmed.completed_steps,
                    PlaybackCommand::Resume => state == PlaybackState::Running
                        && completed_steps == self.confirmed.completed_steps,
                    PlaybackCommand::Step => state == PlaybackState::Paused
                        && self.confirmed.completed_steps.checked_add(1) == Some(completed_steps),
                };
                if !valid { return Err(PlaybackError::InvalidResult); }
                self.confirmed = PlaybackSnapshot { state, completed_steps, acknowledged_sequence: sequence };
                self.pending = None;
                Ok(PlaybackExchange::Acknowledged(self.confirmed))
            }
        }
    }

    fn validate_envelope(&self, version: u32, session: &str) -> Result<(), PlaybackError> {
        if version != 1 { return Err(PlaybackError::WrongVersion); }
        if session != self.session { return Err(PlaybackError::WrongSession); }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    const ID: &str = "0123456789abcdef0123456789abcdef";
    fn poll() -> Value { json!({"version":1,"kind":"physics-playback-poll","session":ID}) }
    fn ack(sequence: u32, state: &str, steps: u64) -> Value {
        json!({"version":1,"kind":"physics-playback-ack","session":ID,
            "sequence":sequence,"state":state,"completedSteps":steps})
    }
    fn exchange(ledger: &mut PlaybackSession, packet: &Value, now: Instant) -> Result<PlaybackExchange, PlaybackError> {
        ledger.exchange_authenticated(&serde_json::to_vec(packet).unwrap(), now)
    }
    fn dispatch(ledger: &mut PlaybackSession, command: PlaybackCommand, sequence: u32, now: Instant) {
        assert_eq!(ledger.enqueue(command, now), Ok(sequence));
        let PlaybackExchange::Command(packet) = exchange(ledger, &poll(), now).unwrap() else { panic!("Expected command"); };
        assert_eq!(serde_json::to_value(packet).unwrap(), json!({
            "version":1,"kind":"physics-playback-command","session":ID,"sequence":sequence,"command":command
        }));
    }
    fn pause(ledger: &mut PlaybackSession, now: Instant) {
        dispatch(ledger, PlaybackCommand::Pause, 1, now);
        exchange(ledger, &ack(1, "paused", 42), now).unwrap();
    }

    #[test]
    fn only_execution_ack_changes_confirmed_state_and_step_count() {
        let now = Instant::now();
        let mut ledger = PlaybackSession::new(ID).unwrap();
        assert_eq!(exchange(&mut ledger, &poll(), now), Ok(PlaybackExchange::Idle));
        let initial = ledger.confirmed().unwrap();
        assert_eq!(ledger.enqueue(PlaybackCommand::Step, now), Err(PlaybackError::InvalidTransition));
        dispatch(&mut ledger, PlaybackCommand::Pause, 1, now);
        assert_eq!(ledger.confirmed(), Some(initial));
        assert_eq!(ledger.enqueue(PlaybackCommand::Resume, now), Err(PlaybackError::Busy));
        assert_eq!(exchange(&mut ledger, &ack(1,"paused",42), now),
            Ok(PlaybackExchange::Acknowledged(PlaybackSnapshot { state: PlaybackState::Paused, completed_steps: 42, acknowledged_sequence: 1 })));
        dispatch(&mut ledger, PlaybackCommand::Step, 2, now);
        assert_eq!(ledger.confirmed().unwrap().completed_steps, 42);
        assert_eq!(ledger.enqueue(PlaybackCommand::Step, now), Err(PlaybackError::Busy));
        exchange(&mut ledger, &ack(2,"paused",43), now).unwrap();
        dispatch(&mut ledger, PlaybackCommand::Resume, 3, now);
        exchange(&mut ledger, &ack(3,"running",43), now).unwrap();
        dispatch(&mut ledger, PlaybackCommand::Pause, 4, now);
        exchange(&mut ledger, &ack(4,"paused",60), now).unwrap();
        assert_eq!(ledger.confirmed().unwrap().completed_steps, 60);
        assert_eq!(ledger.pending_command(), None);
    }

    #[test]
    fn ambiguous_dispatch_and_unsolicited_or_duplicate_ack_are_terminal() {
        let now = Instant::now();
        let mut ledger = PlaybackSession::new(ID).unwrap();
        assert_eq!(exchange(&mut ledger, &ack(1,"paused",0), now), Err(PlaybackError::UnexpectedAcknowledgement));
        assert_eq!(ledger.confirmed(), None);
        let mut ledger = PlaybackSession::new(ID).unwrap();
        dispatch(&mut ledger, PlaybackCommand::Pause, 1, now);
        assert_eq!(exchange(&mut ledger, &poll(), now), Err(PlaybackError::UnexpectedPoll));
        assert_eq!(ledger.enqueue(PlaybackCommand::Pause, now), Err(PlaybackError::Closed));
        let mut ledger = PlaybackSession::new(ID).unwrap();
        pause(&mut ledger, now);
        assert_eq!(exchange(&mut ledger, &ack(1,"paused",42), now), Err(PlaybackError::UnexpectedAcknowledgement));
        assert_eq!(ledger.confirmed(), None);
    }

    #[test]
    fn step_ack_must_be_exact_and_correlated() {
        let now = Instant::now();
        for (packet, expected) in [
            (ack(1,"paused",43), PlaybackError::WrongSequence),
            (ack(3,"paused",43), PlaybackError::WrongSequence),
            (ack(2,"running",43), PlaybackError::InvalidResult),
            (ack(2,"paused",42), PlaybackError::InvalidResult),
            (ack(2,"paused",44), PlaybackError::InvalidResult),
            (ack(2,"paused",MAX_SAFE_STEPS+1), PlaybackError::InvalidResult),
        ] {
            let mut ledger = PlaybackSession::new(ID).unwrap();
            pause(&mut ledger, now);
            dispatch(&mut ledger, PlaybackCommand::Step, 2, now);
            assert_eq!(exchange(&mut ledger, &packet, now), Err(expected));
            assert_eq!(ledger.confirmed(), None);
            assert_eq!(ledger.pending_command(), None);
        }
    }

    #[test]
    fn pause_cannot_regress_and_resume_cannot_advance_steps() {
        let now = Instant::now();
        let mut ledger = PlaybackSession::new(ID).unwrap();
        pause(&mut ledger, now);
        dispatch(&mut ledger, PlaybackCommand::Resume, 2, now);
        assert_eq!(exchange(&mut ledger, &ack(2,"running",43), now), Err(PlaybackError::InvalidResult));
        let mut ledger = PlaybackSession::new(ID).unwrap();
        pause(&mut ledger, now);
        dispatch(&mut ledger, PlaybackCommand::Resume, 2, now);
        exchange(&mut ledger, &ack(2,"running",42), now).unwrap();
        dispatch(&mut ledger, PlaybackCommand::Pause, 3, now);
        assert_eq!(exchange(&mut ledger, &ack(3,"paused",41), now), Err(PlaybackError::InvalidResult));
    }

    #[test]
    fn expiry_is_absolute_before_or_after_dispatch_and_close_revokes() {
        let now = Instant::now();
        for sent in [false,true] {
            let mut ledger = PlaybackSession::new(ID).unwrap();
            ledger.enqueue(PlaybackCommand::Pause, now).unwrap();
            if sent { exchange(&mut ledger, &poll(), now).unwrap(); }
            assert!(ledger.check_deadline(now + PLAYBACK_COMMAND_TIMEOUT - Duration::from_nanos(1)).is_ok());
            assert_eq!(ledger.check_deadline(now + PLAYBACK_COMMAND_TIMEOUT), Err(PlaybackError::Expired));
            assert_eq!(ledger.confirmed(), None);
            assert_eq!(ledger.pending_command(), None);
            assert_eq!(exchange(&mut ledger, &poll(), now), Err(PlaybackError::Closed));
        }
        let mut ledger = PlaybackSession::new(ID).unwrap();
        dispatch(&mut ledger, PlaybackCommand::Pause, 1, now);
        ledger.close();
        assert_eq!(exchange(&mut ledger, &ack(1,"paused",0), now), Err(PlaybackError::Closed));
        assert_eq!(ledger.confirmed(), None);
    }

    #[test]
    fn strict_wire_and_session_checks_fail_closed() {
        let now = Instant::now();
        assert!(matches!(PlaybackSession::new("bad"), Err(PlaybackError::InvalidSession)));
        let mut wrong_version = poll(); wrong_version["version"] = json!(2);
        let mut wrong_session = poll(); wrong_session["session"] = json!("abcdef0123456789abcdef0123456789");
        let mut extra = poll(); extra["extra"] = json!(true);
        for (bytes, expected) in [
            (serde_json::to_vec(&wrong_version).unwrap(), PlaybackError::WrongVersion),
            (serde_json::to_vec(&wrong_session).unwrap(), PlaybackError::WrongSession),
            (serde_json::to_vec(&extra).unwrap(), PlaybackError::Malformed),
            (format!(r#"{{"version":1,"version":1,"kind":"physics-playback-poll","session":"{ID}"}}"#).into_bytes(), PlaybackError::Malformed),
            (vec![b' '; MAX_PLAYBACK_PACKET_BYTES+1], PlaybackError::ByteBudget),
        ] {
            let mut ledger = PlaybackSession::new(ID).unwrap();
            assert_eq!(ledger.exchange_authenticated(&bytes, now), Err(expected));
            assert_eq!(ledger.confirmed(), None);
        }
    }

    #[test]
    fn sequence_never_wraps() {
        let now = Instant::now();
        let mut ledger = PlaybackSession::new(ID).unwrap();
        ledger.confirmed.acknowledged_sequence = u32::MAX;
        assert_eq!(ledger.enqueue(PlaybackCommand::Pause, now), Err(PlaybackError::SequenceExhausted));
        assert_eq!(ledger.confirmed(), None);
    }
}
