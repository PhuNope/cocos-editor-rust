//! Explicit opt-in worker owning one trusted runtime child and debug stream.
//! UI callers request cancellation and poll a single latest-value mailbox;
//! no socket I/O, process wait, frame queue or automatic preview integration.
use std::{
    process::Command,
    sync::{Arc, Mutex, TryLockError, atomic::{AtomicBool, Ordering}},
    thread::{self, JoinHandle},
    time::Duration,
};

use crate::application::physics_debug_session::DebugLine;
use super::{
    physics_debug_launcher::{DebugLaunchError, PreparedDebugLaunch},
    physics_debug_transport::DebugTransportError,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DebugWorkerFailure {
    Launch(DebugLaunchError),
    Transport(DebugTransportError),
    MissingListener,
    Panicked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DebugWorkerStatus {
    Starting,
    AwaitingPeer,
    Connected,
    Stopping,
    Stopped,
    Disconnected,
    Failed(DebugWorkerFailure),
}

impl DebugWorkerStatus {
    pub fn terminal(&self) -> bool {
        matches!(self, Self::Stopped | Self::Disconnected | Self::Failed(_))
    }
}

/// Detached immutable view. Cloning the view shares a bounded frame;
/// it does not copy lines or enqueue earlier frames.
#[derive(Clone, Debug)]
pub struct DebugWorkerSnapshot {
    pub status: DebugWorkerStatus,
    pub sequence: Option<u32>,
    pub lines: Arc<[DebugLine]>,
}

impl DebugWorkerSnapshot {
    fn empty(status: DebugWorkerStatus) -> Self {
        Self { status, sequence: None, lines: Arc::from([]) }
    }
}

struct Mailbox {
    cancelled: AtomicBool,
    latest: Mutex<DebugWorkerSnapshot>,
}

impl Mailbox {
    fn cancelled(&self) -> bool { self.cancelled.load(Ordering::Acquire) }

    fn publish(&self, snapshot: DebugWorkerSnapshot) {
        *self.latest.lock().unwrap_or_else(|poison| poison.into_inner()) = snapshot;
    }
}

/// Drop signals cancellation without joining on the UI thread. An explicit
/// owner may join off-thread when deterministic teardown is required.
/// Socket polls are bounded; OS process launch/kill/reap are not hard real-time.
pub struct PhysicsDebugWorker {
    mailbox: Arc<Mailbox>,
    thread: Option<JoinHandle<()>>,
}

impl PhysicsDebugWorker {
    /// Command must refer to an already trusted executable. The worker
    /// provisions fresh secrets and launches it; no secret in the handle.
    pub fn start(command: Command) -> std::io::Result<Self> {
        let mailbox = Arc::new(Mailbox {
            cancelled: AtomicBool::new(false),
            latest: Mutex::new(DebugWorkerSnapshot::empty(DebugWorkerStatus::Starting)),
        });
        let shared = mailbox.clone();
        let thread = thread::Builder::new().name("physics-debug".into()).spawn(move || {
            // RAII resources unwind before the terminal snapshot is published.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(command, &shared)));
            let status = match result {
                Ok(status) => status,
                Err(_) => DebugWorkerStatus::Failed(DebugWorkerFailure::Panicked),
            };
            shared.publish(DebugWorkerSnapshot::empty(status));
        })?;
        Ok(Self { mailbox, thread: Some(thread) })
    }

    pub fn request_stop(&self) {
        self.mailbox.cancelled.store(true, Ordering::Release);
    }

    /// Never waits for the writer. None means retry on a later UI tick.
    /// Suppress stale geometry immediately after a local stop request.
    pub fn try_snapshot(&self) -> Option<DebugWorkerSnapshot> {
        let snapshot = match self.mailbox.latest.try_lock() {
            Ok(value) => value.clone(),
            Err(TryLockError::WouldBlock) => return None,
            Err(TryLockError::Poisoned(poison)) => poison.into_inner().clone(),
        };
        if self.mailbox.cancelled() && !snapshot.status.terminal() {
            Some(DebugWorkerSnapshot::empty(DebugWorkerStatus::Stopping))
        } else {
            Some(snapshot)
        }
    }

    pub fn is_finished(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Blocking; call only from a non-UI owner or after is_finished().
    pub fn stop_and_join(mut self) -> thread::Result<()> {
        self.request_stop();
        self.thread.take().map_or(Ok(()), JoinHandle::join)
    }
}

impl Drop for PhysicsDebugWorker {
    fn drop(&mut self) { self.request_stop(); }
}

fn run(mut command: Command, mailbox: &Mailbox) -> DebugWorkerStatus {
    let cancelled = || mailbox.cancelled();
    if cancelled() { return DebugWorkerStatus::Stopped; }
    let prepared = match PreparedDebugLaunch::prepare() {
        Ok(value) => value,
        Err(error) => return DebugWorkerStatus::Failed(DebugWorkerFailure::Launch(error)),
    };
    if cancelled() { return DebugWorkerStatus::Stopped; }
    let mut peer = match prepared.launch(&mut command) {
        Ok(value) => value,
        Err(error) => return DebugWorkerStatus::Failed(DebugWorkerFailure::Launch(error)),
    };
    if cancelled() { return DebugWorkerStatus::Stopped; }
    let Some(listener) = peer.take_listener() else {
        return DebugWorkerStatus::Failed(DebugWorkerFailure::MissingListener);
    };
    mailbox.publish(DebugWorkerSnapshot::empty(DebugWorkerStatus::AwaitingPeer));
    let mut connection = match listener.accept_controlled(Duration::from_secs(10), &cancelled) {
        Ok(value) => value,
        Err(error) => return transport_status(error, cancelled()),
    };
    mailbox.publish(DebugWorkerSnapshot::empty(DebugWorkerStatus::Connected));
    loop {
        match connection.receive_controlled(&cancelled) {
            Ok(true) => {
                if cancelled() { return DebugWorkerStatus::Stopped; }
                let session = connection.session();
                mailbox.publish(DebugWorkerSnapshot {
                    status: DebugWorkerStatus::Connected,
                    sequence: session.sequence(),
                    lines: Arc::from(session.lines()),
                });
            }
            Ok(false) => return if cancelled() { DebugWorkerStatus::Stopped } else { DebugWorkerStatus::Disconnected },
            Err(error) => return transport_status(error, cancelled()),
        }
    }
    // connection drops before peer, so socket and owned child are cleaned
    // before the outer worker publishes its terminal snapshot.
}

fn transport_status(error: DebugTransportError, cancelled: bool) -> DebugWorkerStatus {
    if cancelled || error == DebugTransportError::Cancelled {
        DebugWorkerStatus::Stopped
    } else {
        DebugWorkerStatus::Failed(DebugWorkerFailure::Transport(error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::{Read, Write}, net::{Ipv4Addr, TcpStream}, time::Instant};
    use serde_json::{Value, json};

    fn probe_command(mode: &str) -> Command {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.args(["--exact", "infrastructure::physics_debug_worker::tests::worker_child_probe", "--ignored"])
            .env("COCOS_DEBUG_WORKER_PROBE", mode);
        command
    }

    #[test]
    #[ignore = "explicit subprocess probe for worker lifecycle tests"]
    fn worker_child_probe() {
        let Ok(mode) = std::env::var("COCOS_DEBUG_WORKER_PROBE") else { return; };
        let mut bootstrap = [0u8; 54];
        std::io::stdin().read_exact(&mut bootstrap).unwrap();
        assert_eq!(&bootstrap[..4], b"CDB1");
        if mode == "wait" {
            thread::sleep(Duration::from_secs(20));
            return;
        }
        let port = u16::from_be_bytes(bootstrap[4..6].try_into().unwrap());
        let session = bootstrap[6..22].iter().map(|b| format!("{b:02x}")).collect::<String>();
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        stream.write_all(b"CPD1").unwrap();
        stream.write_all(&bootstrap[22..]).unwrap();
        let mut packet: Value = serde_json::from_str(
            include_str!("../../docs/contracts/physics-debug-2d-v1.json")).unwrap();
        packet["session"] = json!(session);
        for sequence in 1..=3 {
            packet["sequence"] = json!(sequence);
            if sequence == 2 { packet["frame"]["lines"] = json!([]); }
            if sequence == 3 {
                packet["frame"]["lines"] = json!([{
                    "from":{"x":10,"y":20}, "to":{"x":30,"y":40}, "role":"joint-link"
                }]);
            }
            let payload = serde_json::to_vec(&packet).unwrap();
            stream.write_all(&(payload.len() as u32).to_be_bytes()).unwrap();
            stream.write_all(&payload).unwrap();
        }
        if mode == "eof" { return; }
        if mode == "bad" {
            stream.write_all(&0u32.to_be_bytes()).unwrap();
            return;
        }
        // Incomplete next frame tests cancellation during a read. Keep the
        // child alive until the receiver closes or its owner kills it.
        stream.write_all(&[0, 0]).unwrap();
        let _ = stream.read(&mut [0; 1]);
    }

    fn wait_for(worker: &PhysicsDebugWorker, predicate: impl Fn(&DebugWorkerSnapshot) -> bool)
        -> DebugWorkerSnapshot {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(snapshot) = worker.try_snapshot() {
                if predicate(&snapshot) { return snapshot; }
                assert!(!snapshot.status.terminal(), "Unexpected terminal status {:?}", snapshot.status);
            }
            assert!(Instant::now() < deadline, "Worker snapshot deadline");
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn worker_keeps_only_latest_frame_and_stops_during_partial_read() {
        let worker = PhysicsDebugWorker::start(probe_command("live")).unwrap();
        let latest = wait_for(&worker, |s| s.sequence == Some(3));
        assert_eq!(latest.status, DebugWorkerStatus::Connected);
        assert_eq!(latest.lines.len(), 1);
        assert_eq!(latest.lines[0].from.x, 10.);
        assert_eq!(latest.lines[0].to.y, 40.);
        let again = worker.try_snapshot().unwrap();
        assert!(Arc::ptr_eq(&latest.lines, &again.lines));
        worker.request_stop();
        let stopped = wait_for(&worker, |s| s.status.terminal());
        assert_eq!(stopped.status, DebugWorkerStatus::Stopped);
        assert!(stopped.lines.is_empty());
        assert_eq!(stopped.sequence, None);
        // An already acquired immutable snapshot remains valid.
        assert_eq!(latest.lines.len(), 1);
        worker.stop_and_join().unwrap();
    }

    #[test]
    fn worker_can_stop_before_peer_connects() {
        let worker = PhysicsDebugWorker::start(probe_command("wait")).unwrap();
        wait_for(&worker, |s| s.status == DebugWorkerStatus::AwaitingPeer);
        worker.request_stop();
        let stopped = wait_for(&worker, |s| s.status.terminal());
        assert_eq!(stopped.status, DebugWorkerStatus::Stopped);
        assert!(stopped.lines.is_empty());
        worker.stop_and_join().unwrap();
    }

    #[test]
    fn worker_eof_and_protocol_error_clear_the_mailbox() {
        for (mode, expected) in [
            ("eof", DebugWorkerStatus::Disconnected),
            ("bad", DebugWorkerStatus::Failed(DebugWorkerFailure::Transport(DebugTransportError::InvalidLength))),
        ] {
            let worker = PhysicsDebugWorker::start(probe_command(mode)).unwrap();
            let terminal = wait_for(&worker, |s| s.status.terminal());
            assert_eq!(terminal.status, expected);
            assert!(terminal.lines.is_empty());
            assert_eq!(terminal.sequence, None);
            worker.stop_and_join().unwrap();
        }
    }

    #[test]
    fn worker_launch_failure_is_terminal_and_poll_never_waits_for_lock() {
        let worker = PhysicsDebugWorker::start(Command::new("")).unwrap();
        let terminal = wait_for(&worker, |s| s.status.terminal());
        assert!(matches!(terminal.status, DebugWorkerStatus::Failed(DebugWorkerFailure::Launch(DebugLaunchError::Spawn(_)))));
        let held = worker.mailbox.latest.lock().unwrap();
        assert!(worker.try_snapshot().is_none());
        drop(held);
        worker.stop_and_join().unwrap();
    }
}
