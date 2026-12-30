//! One trusted game worker and one lifecycle reservation.
//! Only the crate's trusted adapter may publish
//! stage and admitted readiness evidence. Poll does not perform host I/O.
use std::{
    sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}, mpsc::{self, Receiver, SyncSender}},
    thread::{self, JoinHandle},
};
use crate::application::{
    build::BuildControl,
    camera_input::CameraInput,game_debug::{DebugPort,Report},
    managed_game_lifecycle::{CameraFrame, GameArtifactIdentity, GameCleanupQuarantine, GameFailure, GameRuntimePhase,
        GameSessionError, GameSessionId, GameShutdownOutcome, GameTerminal, ManagedGameLifecycle},
};
use super::{game_runtime_artifacts::VerifiedGameArtifacts, managed_game_readiness::AdmittedGameReadiness};

type Completion = Result<GameShutdownOutcome, GameFailure>;

// One immutable image per worker. Never decode, paint or perform I/O under the lock.
type FrameSlot = Arc<Mutex<Option<Arc<CameraFrame>>>>;

struct Cancellation {
    requested: AtomicBool,
    build: BuildControl,
}

impl Cancellation {
    fn request(&self) {
        // Publish runtime cancellation only after the build control has
        // observed the request. Publishing is not used by game staging.
        self.build.cancel();
        self.requested.store(true, Ordering::Release);
    }
    fn requested(&self) -> bool { self.requested.load(Ordering::Acquire) }
}

enum Event {
    Staged(GameArtifactIdentity),
    Ready(AdmittedGameReadiness),
    Failed(GameFailure),
}

/// Passed by value to exactly one worker; no public sender or unbounded queue.
/// The adapter owns all launched resources and must finish cleanup before
/// returning. A panic is not a successful cleanup acknowledgement.
pub(crate) struct GameWorkerContext {
    pub(super) input: CameraInput,
    pub(super) debug:DebugPort,
    repaint: Option<Box<dyn Fn() + Send + Sync>>,
    frame: FrameSlot,
    session: GameSessionId,
    cancel: Arc<Cancellation>,
    events: SyncSender<Event>,
    staged: Option<GameArtifactIdentity>,
    ready: bool,
    failed: bool,
}

impl GameWorkerContext {
    pub(crate) fn on_frame(&mut self, notify: impl Fn() + Send + Sync + 'static) {
        self.repaint = Some(Box::new(notify));
    }

    pub(crate) fn session(&self) -> GameSessionId { self.session }
    pub(crate) fn cancelled(&self) -> bool { self.cancel.requested() }
    pub(crate) fn build_control(&self) -> &BuildControl { &self.cancel.build }

    /// Publish failure before potentially slow resource cleanup. Only the
    /// first failure event is sent; owner revokes readiness on its next poll.
    pub(crate) fn report_failure(&mut self, failure: GameFailure) -> Result<(), GameFailure> {
        if self.failed { return Ok(()); }
        self.failed = true;
        self.events.try_send(Event::Failed(failure)).map_err(|_| GameFailure::Protocol)?;
        self.cancel.request();
        Ok(())
    }

    /// False means cancellation won; adapter must clean up, not launch.
    pub(crate) fn stage_verified(&mut self, artifacts: &VerifiedGameArtifacts) -> Result<bool, GameFailure> {
        if self.cancelled() { return Ok(false); }
        if self.staged.is_some() { return Err(GameFailure::Protocol); }
        let identity = artifacts.identity().clone();
        self.events.try_send(Event::Staged(identity.clone())).map_err(|_| GameFailure::Protocol)?;
        self.staged = Some(identity);
        Ok(true)
    }

    pub(crate) fn publish_frame(&self, frame: CameraFrame) -> Result<(), GameFailure> {
        if self.staged.is_none() || self.failed || frame.session != self.session {
            return Err(GameFailure::Protocol);
        }
        if self.cancelled() { return Ok(()); }
        let frame = Arc::new(frame);
        let mut slot = self.frame.lock().map_err(|_| GameFailure::Protocol)?;
        let valid = match slot.as_ref() {
            None => !self.ready && frame.director_frame == 0,
            Some(previous) => self.ready && frame.director_frame > previous.director_frame,
        };
        if !valid { return Err(GameFailure::Protocol); }
        let old = slot.replace(frame);
        drop(slot);
        drop(old);
        if let Some(repaint) = &self.repaint { repaint(); }
        Ok(())
    }

    pub(crate) fn publish_debug(&self,report:Report)->Result<(),GameFailure>{
        if !self.ready||self.failed{return Err(GameFailure::Protocol)}
        if self.cancelled(){return Ok(())}
        if !self.debug.publish(report){return Err(GameFailure::Protocol)}
        if let Some(repaint)=&self.repaint{repaint();}Ok(())
    }

    /// Adapter must perform its independent live transport check first.
    /// The admission token cannot be constructed from a raw hash or page marker.
    pub(crate) fn runtime_ready(&mut self, evidence: AdmittedGameReadiness) -> Result<bool, GameFailure> {
        if self.cancelled() { return Ok(false); }
        if self.ready || evidence.session() != self.session { return Err(GameFailure::Protocol); }
        if self.staged.as_ref() != Some(evidence.artifact()) { return Err(GameFailure::ArtifactMismatch); }
        self.events.try_send(Event::Ready(evidence)).map_err(|_| GameFailure::Protocol)?;
        self.ready = true;
        Ok(true)
    }
}

struct ActiveWorker {
    input: CameraInput,
    debug:DebugPort,
    frame: FrameSlot,
    session: GameSessionId,
    cancel: Arc<Cancellation>,
    events: Receiver<Event>,
    thread: JoinHandle<Completion>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WorkerStartError { Session(GameSessionError), Spawn }

/// Owner must remain alive until poll observes Join. Explicit Stop never
/// blocks. Drop is a synchronous cancellation/join safety net, so this
/// foundation must not yet be dropped on the UI thread.
#[derive(Default)]
pub(crate) struct ManagedGameWorkerOwner {
    lifecycle: ManagedGameLifecycle,
    worker: Option<ActiveWorker>,
}

impl ManagedGameWorkerOwner {
    pub(crate) fn quarantine(&self) -> Option<GameCleanupQuarantine> { self.lifecycle.quarantine() }
    pub(crate) fn phase(&self) -> Option<GameRuntimePhase> { self.lifecycle.phase() }
    pub(crate) fn session(&self) -> Option<GameSessionId> { self.lifecycle.session() }
    pub(crate) fn ready_artifact(&self) -> Option<&GameArtifactIdentity> { self.lifecycle.ready_artifact() }
    pub(crate) fn ready_input(&self) -> Option<CameraInput> {
        self.ready_artifact()?;
        Some(self.worker.as_ref()?.input.clone())
    }
    pub(crate) fn ready_debug(&self)->Option<DebugPort>{self.ready_artifact()?;Some(self.worker.as_ref()?.debug.clone())}
    pub(crate) fn ready_frame(&self) -> Option<Arc<CameraFrame>> {
        self.ready_artifact()?;
        self.worker.as_ref()?.frame.lock().ok()?.clone()
    }
    pub(crate) fn last_terminal(&self) -> Option<(GameSessionId, GameTerminal)> { self.lifecycle.last_terminal() }

    pub(crate) fn start(&mut self, run: impl FnOnce(GameWorkerContext) -> Completion + Send + 'static)
        -> Result<GameSessionId, WorkerStartError>
    {
        let session = self.lifecycle.begin().map_err(WorkerStartError::Session)?;
        let cancel = Arc::new(Cancellation { requested: AtomicBool::new(false), build: BuildControl::default() });
        // At most one stage, one readiness, and one failure event.
        let (tx, events) = mpsc::sync_channel(3);
        let frame = FrameSlot::default();
        let input = CameraInput::new(session);let debug=DebugPort::new(session);
        let context = GameWorkerContext { repaint: None, input: input.clone(),debug:debug.clone(), frame: frame.clone(), session, cancel: Arc::clone(&cancel), events: tx, staged: None, ready: false, failed: false };
        let thread = match thread::Builder::new().name("managed-game-runtime".into()).spawn(move || {
            if context.cancelled() { return Ok(GameShutdownOutcome::CancelledBeforeLaunch); }
            run(context)
        }) {
            Ok(thread) => thread,
            Err(_) => {
                self.lifecycle.worker_joined(session, Err(GameFailure::Launch)).expect("reserved session");
                return Err(WorkerStartError::Spawn);
            }
        };
        let sleeper = thread.thread().clone();
        let input = input.with_notify({let sleeper=sleeper.clone();move || sleeper.unpark()});
        let debug=debug.with_notify(move||sleeper.unpark());
        self.worker = Some(ActiveWorker { input,debug, frame, session, cancel, events, thread });
        Ok(session)
    }

    pub(crate) fn request_stop(&mut self, session: GameSessionId) -> Result<bool, GameSessionError> {
        let first = self.lifecycle.request_stop(session)?;
        if let Some(worker) = &self.worker {
            worker.cancel.request();
            worker.thread.thread().unpark();
        }
        Ok(first)
    }

    fn drain(lifecycle: &mut ManagedGameLifecycle, session: GameSessionId,
        cancel: &Cancellation, events: &Receiver<Event>)
    {
        // At most three events. Failure must be recorded even after Stop.
        // Late positive events never revive a stopping session.
        while let Ok(event) = events.try_recv() {
            let result = match event {
                Event::Failed(failure) => {
                    lifecycle.report_failure(session, failure).expect("owned session");
                    cancel.request();
                    continue;
                }
                _ if lifecycle.phase() == Some(GameRuntimePhase::Stopping) => continue,
                Event::Staged(identity) => lifecycle.stage_verified(session, identity),
                Event::Ready(evidence) => lifecycle.runtime_ready(evidence.session(), evidence.artifact()),
            };
            if let Err(error) = result {
                let failure = if error == GameSessionError::ArtifactMismatch { GameFailure::ArtifactMismatch } else { GameFailure::Protocol };
                lifecycle.report_failure(session, failure).expect("owned session");
                cancel.request();
            }
        }
    }

    /// Bounded event drain and Join only after is_finished. No process waits,
    /// sleeps or network I/O in the poll path. Drain again after Join to avoid
    /// losing events published between the first drain and completion.
    pub(crate) fn poll(&mut self) -> Option<GameTerminal> {
        // If the worker is already finished, do not expose a transient Running
        // snapshot from queued readiness to callers before resolving terminal.
        if !self.worker.as_ref()?.thread.is_finished() {
            let worker = self.worker.as_ref()?;
            Self::drain(&mut self.lifecycle, worker.session, &worker.cancel, &worker.events);
            if !worker.thread.is_finished() { return None; }
        }
        let worker = self.worker.take().expect("owned worker");
        let result = worker.thread.join().unwrap_or(Err(GameFailure::WorkerPanicked));
        // The worker cannot publish again. Reuse the same admission policy.
        Self::drain(&mut self.lifecycle, worker.session, &worker.cancel, &worker.events);
        // A pre-launch cancellation requires an owner Stop intent. The
        // trusted adapter owns the truth of its cleanup outcome.
        let result = if self.lifecycle.phase() != Some(GameRuntimePhase::Stopping)
            && matches!(result, Ok(GameShutdownOutcome::CancelledBeforeLaunch)) {
            Err(GameFailure::UnexpectedExit)
        } else { result };
        Some(self.lifecycle.worker_joined(worker.session, result).expect("owned session"))
    }
}

impl Drop for ManagedGameWorkerOwner {
    fn drop(&mut self) {
        if let Some(worker) = self.worker.take() {
            worker.cancel.request();
            // No silent detached worker. This may block if a trusted adapter
            // violates cancellation or OS I/O does not return.
            let _ = worker.thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::{Duration, Instant}};
    use crate::infrastructure::{game_runtime_artifacts::prepare_game_artifacts, managed_game_readiness::GameReadinessAdmission};

    const WAIT: Duration = Duration::from_secs(3);
    fn until(mut condition: impl FnMut() -> bool) {
        let start = Instant::now();
        while !condition() {
            assert!(start.elapsed() < WAIT, "Worker test deadline");
            thread::sleep(Duration::from_millis(2));
        }
    }
    fn artifacts(control: &BuildControl) -> VerifiedGameArtifacts {
        prepare_game_artifacts(b"[]", control, |assets| {
            for (name, data) in [("scene.json", "[]"), ("index.html", "fixture"),
                ("game-entry.mjs", "fixture"), ("config.json", "{}")] {
                fs::write(assets.join(name), data).map_err(|e| e.to_string())?;
            }
            Ok(())
        }).unwrap()
    }
    // Deliberately synthetic admission: these tests qualify worker policy,
    // not the actual private pipe/browser adapter.
    fn evidence(context: &GameWorkerContext, identity: GameArtifactIdentity) -> AdmittedGameReadiness {
        let now = Instant::now();
        let mut admission = GameReadinessAdmission::new(context.session(), identity, now).unwrap();
        let mut frame = admission.challenge_frame().unwrap();
        frame[..4].copy_from_slice(b"GRR1");
        admission.admit(&frame, now).unwrap()
    }

    #[test]
    fn cancellation_during_build_retains_reservation_until_join() {
        let mut owner = ManagedGameWorkerOwner::default();
        let (entered, observed) = mpsc::sync_channel(1);
        let (release, hold) = mpsc::sync_channel(1);
        let id = owner.start(move |context| {
            entered.send(()).unwrap();
            until(|| context.cancelled());
            assert!(context.build_control().is_cancelled());
            hold.recv_timeout(WAIT).unwrap();
            Ok(GameShutdownOutcome::CancelledBeforeLaunch)
        }).unwrap();
        observed.recv_timeout(WAIT).unwrap();
        assert_eq!(owner.phase(), Some(GameRuntimePhase::Building));
        assert_eq!(owner.request_stop(id), Ok(true));
        assert_eq!(owner.request_stop(id), Ok(false));
        assert_eq!(owner.phase(), Some(GameRuntimePhase::Stopping));
        assert_eq!(owner.start(|_| unreachable!()), Err(WorkerStartError::Session(GameSessionError::Busy)));
        assert!(owner.poll().is_none());
        release.send(()).unwrap();
        until(|| owner.poll().is_some());
        assert_eq!(owner.last_terminal(), Some((id, GameTerminal::Stopped(GameShutdownOutcome::CancelledBeforeLaunch))));
        assert!(owner.session().is_none());
    }

    #[test]
    fn starting_and_running_stop_revoke_readiness_and_ignore_late_events() {
        for admit_first in [false, true] {
            let mut owner = ManagedGameWorkerOwner::default();
            let (go, wait) = mpsc::sync_channel(1);
            let (published, received) = mpsc::sync_channel(1);
            let wakes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let counter = wakes.clone();
            let id = owner.start(move |mut context| {
                context.on_frame(move || { counter.fetch_add(1, Ordering::Relaxed); });
                let assets = artifacts(context.build_control());
                assert!(context.stage_verified(&assets)?);
                wait.recv_timeout(WAIT).unwrap();
                let proof = evidence(&context, assets.identity().clone());
                let frame_id = context.session();
                let frame = |director_frame| CameraFrame { session: frame_id, director_frame, scene_pose_revision:None,size: [1, 1], rgba: Arc::new(vec![1, 2, 3, 255]), projection: None };
                context.publish_frame(frame(0))?;
                assert_eq!(context.publish_frame(frame(0)), Err(GameFailure::Protocol));
                assert_eq!(context.publish_frame(frame(1)), Err(GameFailure::Protocol));
                let accepted = context.runtime_ready(proof)?;
                // Simulate a slow UI. Frames never fill the lifecycle event channel.
                for number in 1..=256 { context.publish_frame(frame(number))?; }
                assert_eq!(context.publish_frame(frame(256)), Err(GameFailure::Protocol));
                assert_eq!(context.publish_frame(frame(255)), Err(GameFailure::Protocol));
                published.send(accepted).unwrap();
                until(|| context.cancelled());
                Ok(GameShutdownOutcome::ImmediateStopped)
            }).unwrap();
            until(|| { owner.poll(); owner.phase() == Some(GameRuntimePhase::Starting) });
            if admit_first {
                go.send(()).unwrap();
                assert!(received.recv_timeout(WAIT).unwrap());
                until(|| { owner.poll(); owner.phase() == Some(GameRuntimePhase::Running) });
                assert!(owner.ready_artifact().is_some());
                let latest = owner.ready_frame().unwrap();
                assert_eq!((latest.session, latest.director_frame), (id, 256));
                owner.request_stop(id).unwrap();
            } else {
                // Queue readiness before owner polls it, then Stop wins.
                go.send(()).unwrap();
                assert!(received.recv_timeout(WAIT).unwrap());
                assert!(owner.ready_frame().is_none());
                owner.request_stop(id).unwrap();
            }
            assert_eq!(wakes.load(Ordering::Relaxed), 257);
            assert!(owner.ready_artifact().is_none());
            assert!(owner.ready_frame().is_none());
            until(|| owner.poll().is_some());
            assert_eq!(owner.last_terminal(), Some((id, GameTerminal::Stopped(GameShutdownOutcome::ImmediateStopped))));
            let next = owner.start(|_| Err(GameFailure::Build)).unwrap();
            assert_ne!(id, next);
            assert!(owner.ready_frame().is_none());
            assert_eq!(owner.request_stop(id), Err(GameSessionError::StaleSession));
            until(|| owner.poll().is_some());
            assert_eq!(owner.last_terminal(), Some((next, GameTerminal::Failed(GameFailure::Build))));
        }
    }

    #[test]
    fn stale_stop_after_host_failure_cannot_cancel_a_running_replacement() {
        let mut owner = ManagedGameWorkerOwner::default();
        let previous = owner.start(|_| Err(GameFailure::UnexpectedExit)).unwrap();
        until(|| owner.poll().is_some());
        assert_eq!(owner.last_terminal(), Some((previous, GameTerminal::Failed(GameFailure::UnexpectedExit))));

        let (inspect, check) = mpsc::sync_channel(1);
        let (report, result) = mpsc::sync_channel(1);
        let current = owner.start(move |mut context| {
            let assets = artifacts(context.build_control());
            assert!(context.stage_verified(&assets)?);
            let proof = evidence(&context, assets.identity().clone());
            assert!(context.runtime_ready(proof)?);
            check.recv_timeout(WAIT).unwrap();
            report.send((context.cancelled(), context.build_control().is_cancelled())).unwrap();
            until(|| context.cancelled());
            Ok(GameShutdownOutcome::ImmediateStopped)
        }).unwrap();
        assert_ne!(previous, current);
        assert!(owner.last_terminal().is_none());
        until(|| { owner.poll(); owner.phase() == Some(GameRuntimePhase::Running) });
        let admitted = owner.ready_artifact().unwrap().clone();
        assert_eq!(owner.request_stop(previous), Err(GameSessionError::StaleSession));
        inspect.send(()).unwrap();
        assert_eq!(result.recv_timeout(WAIT).unwrap(), (false, false));
        assert_eq!(owner.session(), Some(current));
        assert_eq!(owner.ready_artifact(), Some(&admitted));
        assert_eq!(owner.request_stop(current), Ok(true));
        until(|| owner.poll().is_some());
        assert_eq!(owner.last_terminal(), Some((current, GameTerminal::Stopped(GameShutdownOutcome::ImmediateStopped))));
        assert!(owner.quarantine().is_none());
    }

    #[test]
    fn dropping_owner_requests_cancellation_and_joins() {
        let mut owner = ManagedGameWorkerOwner::default();
        let (entered, observed) = mpsc::sync_channel(1);
        let (finished, joined) = mpsc::sync_channel(1);
        owner.start(move |context| {
            entered.send(()).unwrap();
            until(|| context.cancelled());
            assert!(context.build_control().is_cancelled());
            finished.send(()).unwrap();
            Ok(GameShutdownOutcome::CancelledBeforeLaunch)
        }).unwrap();
        observed.recv_timeout(WAIT).unwrap();
        drop(owner);
        assert_eq!(joined.try_recv(), Ok(()));
    }

    #[test]
    fn failure_during_running_revokes_readiness_before_cleanup_join() {
        for stop_first in [false, true] {
            let mut owner = ManagedGameWorkerOwner::default();
            let (fail, failing) = mpsc::sync_channel(1);
            let (reported, observed) = mpsc::sync_channel(1);
            let (release, cleanup) = mpsc::sync_channel(1);
            let id = owner.start(move |mut context| {
                let assets = artifacts(context.build_control());
                assert!(context.stage_verified(&assets)?);
                let proof = evidence(&context, assets.identity().clone());
                assert!(context.runtime_ready(proof)?);
                failing.recv_timeout(WAIT).unwrap();
                context.report_failure(GameFailure::UnexpectedExit)?;
                context.report_failure(GameFailure::Protocol)?;
                reported.send(()).unwrap();
                cleanup.recv_timeout(WAIT).unwrap();
                // Even if cleanup succeeds, prior failure cannot become Stop.
                Ok(GameShutdownOutcome::ImmediateStopped)
            }).unwrap();
            until(|| { owner.poll(); owner.phase() == Some(GameRuntimePhase::Running) });
            if stop_first { owner.request_stop(id).unwrap(); }
            fail.send(()).unwrap();
            observed.recv_timeout(WAIT).unwrap();
            assert!(owner.poll().is_none());
            assert_eq!(owner.phase(), Some(GameRuntimePhase::Stopping));
            assert!(owner.ready_artifact().is_none());
            assert!(owner.last_terminal().is_none());
            assert_eq!(owner.start(|_| unreachable!()), Err(WorkerStartError::Session(GameSessionError::Busy)));
            release.send(()).unwrap();
            until(|| owner.poll().is_some());
            assert_eq!(owner.last_terminal(), Some((id, GameTerminal::Failed(GameFailure::UnexpectedExit))));
            let next = owner.start(|_| Err(GameFailure::Build)).unwrap();
            assert_ne!(id, next);
            until(|| owner.poll().is_some());
        }
    }

    #[test]
    fn wrong_identity_and_panic_fail_without_successful_shutdown() {
        let mut owner = ManagedGameWorkerOwner::default();
        let id = owner.start(|mut context| {
            let assets = artifacts(context.build_control());
            assert!(context.stage_verified(&assets)?);
            let wrong = GameArtifactIdentity::new(&"a".repeat(64), &"b".repeat(64)).unwrap();
            let proof = evidence(&context, wrong);
            context.runtime_ready(proof)?;
            unreachable!()
        }).unwrap();
        until(|| owner.poll().is_some());
        assert_eq!(owner.last_terminal(), Some((id, GameTerminal::Failed(GameFailure::ArtifactMismatch))));
        let id = owner.start(|_| panic!("synthetic worker panic")).unwrap();
        until(|| owner.poll().is_some());
        assert_eq!(owner.last_terminal(), Some((id, GameTerminal::Failed(GameFailure::WorkerPanicked))));
        assert_eq!(owner.quarantine().map(|q| (q.session, q.reason)), Some((id, GameFailure::WorkerPanicked)));
        assert_eq!(owner.start(|_| unreachable!()), Err(WorkerStartError::Session(GameSessionError::Quarantined)));
    }

    #[test]
    fn cleanup_failure_after_early_notification_quarantines_owner() {
        let mut owner = ManagedGameWorkerOwner::default();
        let (reported, observed) = mpsc::sync_channel(1);
        let (release, hold) = mpsc::sync_channel(1);
        let id = owner.start(move |mut context| {
            let assets = artifacts(context.build_control());
            assert!(context.stage_verified(&assets)?);
            let proof = evidence(&context, assets.identity().clone());
            assert!(context.runtime_ready(proof)?);
            context.report_failure(GameFailure::UnexpectedExit)?;
            reported.send(()).unwrap();
            hold.recv_timeout(WAIT).unwrap();
            Err(GameFailure::Cleanup)
        }).unwrap();
        observed.recv_timeout(WAIT).unwrap();
        assert!(owner.poll().is_none());
        assert_eq!(owner.phase(), Some(GameRuntimePhase::Stopping));
        assert!(owner.ready_artifact().is_none());
        assert_eq!(owner.start(|_| unreachable!()), Err(WorkerStartError::Session(GameSessionError::Busy)));
        release.send(()).unwrap();
        until(|| owner.poll().is_some());
        assert_eq!(owner.last_terminal(), Some((id, GameTerminal::Failed(GameFailure::Cleanup))));
        assert_eq!(owner.quarantine(), Some(GameCleanupQuarantine {
            session: id, reason: GameFailure::Cleanup, initial_failure: Some(GameFailure::UnexpectedExit),
        }));
        assert_eq!(owner.start(|_| unreachable!()), Err(WorkerStartError::Session(GameSessionError::Quarantined)));
        assert!(owner.poll().is_none());
    }
}
