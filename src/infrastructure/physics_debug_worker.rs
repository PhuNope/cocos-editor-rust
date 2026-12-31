//! Explicit opt-in worker owning one trusted runtime child and native or browser debug stream.
//! UI callers request cancellation and poll a single latest-value mailbox;
//! no socket I/O, process wait, frame queue or automatic preview integration.
use std::{
    path::PathBuf,
    process::Command,
    sync::{Arc, Mutex, TryLockError, atomic::{AtomicBool, Ordering}},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use crate::application::{physics_debug_session::DebugLine, physics_debug_playback::{PlaybackCommand, PlaybackError}};
pub use super::physics_debug_playback_mailbox::{PlaybackRequestError, PlaybackWorkerView};
pub use super::physics_debug_browser_launcher::BrowserDebugShutdownOutcome;
pub use super::physics_debug_preview_assets::PreviewSettingsProvenance;
use super::physics_debug_playback_mailbox::PlaybackMailbox;
use super::{
    physics_debug_launcher::{DebugLaunchError, PreparedDebugLaunch},
    physics_debug_browser_launcher::{BrowserDebugLaunchError, BrowserDebugStopError, LaunchedBrowserDebugHost, PreparedBrowserDebugLaunch},
    physics_debug_http::BrowserDebugStatus,
    physics_debug_http_server::{BrowserDebugPoll, BrowserDebugServerError},
    physics_debug_preview_assets::{AuthoredPreviewMode, PreviewAssetError, PreviewAssets, VerifiedPlaybackAssets},
    physics_debug_preview_build::PreparedAuthoredAssets,
    physics_debug_preview_launch::{PreviewLaunchError, TrustedCompiledPreview},
    physics_debug_transport::DebugTransportError,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DebugWorkerFailure {
    Launch(DebugLaunchError),
    Transport(DebugTransportError),
    MissingListener,
    BrowserAssets(PreviewAssetError),
    PreviewLaunch(PreviewLaunchError),
    AuthoredBinding(super::physics_debug_authored_binding::AuthoredBindingError),
    AuthoredBuild(String),
    BrowserLaunch(BrowserDebugLaunchError),
    BrowserServer(BrowserDebugServerError),
    BrowserStop(BrowserDebugStopError),
    BrowserResponseLost,
    BrowserClosed,
    BrowserExpiredBeforeFrame,
    SessionLifetimeExpired,
    Playback(PlaybackError),
    ChildExit,
    ChildWait(std::io::ErrorKind),
    Panicked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DebugWorkerStatus {
    Starting,
    Building,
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

/// Last observed normalized project configuration, not current package
/// integrity or live solver attestation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsDrift { Matching, Changed, Unavailable }

#[derive(Clone, Copy)]
struct SettingsObservation {
    drift: SettingsDrift,
    checked_at: Instant,
}

const SETTINGS_CHECK_INTERVAL: Duration = Duration::from_secs(1);
const SETTINGS_MAX_AGE: Duration = Duration::from_secs(3);

impl SettingsObservation {
    fn fresh_drift(self, now: Instant) -> Option<SettingsDrift> {
        let age = now.checked_duration_since(self.checked_at)?;
        (age <= SETTINGS_MAX_AGE).then_some(self.drift)
    }
}

fn observe_settings(project: &std::path::Path, proof: &PreviewSettingsProvenance) -> SettingsDrift {
    match super::build::current_authored_preview_settings(project) {
        Ok((digest, settings)) if digest == proof.solver_manifest_sha256()
            && &settings == proof.physics() => SettingsDrift::Matching,
        Ok(_) => SettingsDrift::Changed,
        Err(_) => SettingsDrift::Unavailable,
    }
}

// The scoped helper is separate from HTTP polling. Dropping the sender
// wakes it promptly between reads; join runs on the worker, never UI.
// Individual filesystem calls are not hard real-time bounded.
fn monitor_settings(project: &std::path::Path, proof: &PreviewSettingsProvenance, mailbox: &Mailbox,
    stop: std::sync::mpsc::Receiver<()>)
{
    while !mailbox.cancelled() {
        let checked_at = Instant::now();
        let drift = observe_settings(project, proof);
        if mailbox.cancelled() { break; }
        *mailbox.settings_observation.lock().unwrap_or_else(|p| p.into_inner()) =
            Some(SettingsObservation { drift, checked_at });
        match stop.recv_timeout(SETTINGS_CHECK_INTERVAL) {
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {},
            _ => break,
        }
    }
}

struct Mailbox {
    cancelled: AtomicBool,
    staging_control: crate::application::build::BuildControl,
    latest: Mutex<DebugWorkerSnapshot>,
    playback: Mutex<PlaybackMailbox>,
    shutdown_outcome: Mutex<Option<BrowserDebugShutdownOutcome>>,
    settings_provenance: Mutex<Option<Arc<PreviewSettingsProvenance>>>,
    settings_observation: Mutex<Option<SettingsObservation>>,
    #[cfg(test)]
    pause_after_command_write: AtomicBool,
    #[cfg(test)]
    command_write_observed: AtomicBool,
}

impl Mailbox {
    fn cancelled(&self) -> bool { self.cancelled.load(Ordering::Acquire) }

    fn revoke_playback(&self) {
        self.playback.lock().unwrap_or_else(|p| p.into_inner()).close();
    }

    // Atomically inspect and revoke. A queued, dispatching or awaiting
    // command is conservatively ineligible for cooperative drain.
    fn revoke_playback_for_shutdown(&self) -> bool {
        let mut playback = self.playback.lock().unwrap_or_else(|p| p.into_inner());
        let idle = playback.view().is_some_and(|view| view.pending.is_none());
        playback.close();
        idle
    }

    // Test-only rendezvous after the real HTTP 200 command response write,
    // before another poll can consume its execution ACK. No locks or I/O
    // are held; an assertion failure or owner drop cancels the wait.
    #[cfg(test)]
    fn await_stop_after_command_write(&self) {
        if !self.pause_after_command_write.swap(false, Ordering::AcqRel) { return; }
        self.command_write_observed.store(true, Ordering::Release);
        let deadline = Instant::now() + Duration::from_secs(2);
        while !self.cancelled() {
            assert!(Instant::now() < deadline, "Test did not request Stop after command write");
            thread::sleep(Duration::from_millis(1));
        }
    }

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
        Self::spawn(move |mailbox| run(command, mailbox))
    }

    /// Explicit trusted browser host and already-staged immutable assets.
    /// Binding, credential generation, launch and polling run off-thread.
    pub fn start_browser(command: Command, assets: PreviewAssets) -> std::io::Result<Self> {
        Self::spawn(move |mailbox| run_browser(command, assets, false, mailbox))
    }

    /// Read the trusted producer inventory and files on the worker as well.
    /// Cancellation is checked before and after bounded snapshot loading,
    /// not during individual filesystem operations.
    pub fn start_compiled_browser(command: Command, output: PathBuf) -> std::io::Result<Self> {
        Self::start_compiled(command, output, false)
    }

    /// Trusted host must accept a final stop-marker path argument. Use
    /// this only with an explicitly cooperating host, never arbitrary commands.
    pub fn start_managed_browser(command: Command, assets: PreviewAssets) -> std::io::Result<Self> {
        Self::spawn(move |mailbox| run_browser(command, assets, true, mailbox))
    }

    pub fn start_managed_compiled_browser(command: Command, output: PathBuf) -> std::io::Result<Self> {
        Self::start_compiled(command, output, true)
    }

    /// Explicit trusted compiled preview; all filesystem checks, command
    /// construction, asset loading and child launch happen off-thread.
    pub fn start_trusted_preview(request: TrustedCompiledPreview) -> std::io::Result<Self> {
        Self::spawn(move |mailbox| {
            if mailbox.cancelled() { return DebugWorkerStatus::Stopped; }
            match request.into_command() {
                Ok((command, output)) => {
                    if mailbox.cancelled() { return DebugWorkerStatus::Stopped; }
                    match PreviewAssets::from_receipted_preview(&output) {
                        Ok(assets) => run_browser(command, assets, true, mailbox),
                        Err(_) if mailbox.cancelled() => DebugWorkerStatus::Stopped,
                        Err(error) => DebugWorkerStatus::Failed(DebugWorkerFailure::BrowserAssets(error)),
                    }
                }
                Err(_) if mailbox.cancelled() => DebugWorkerStatus::Stopped,
                Err(error) => DebugWorkerStatus::Failed(DebugWorkerFailure::PreviewLaunch(error)),
            }
        })
    }

    /// Dedicated authored native preview entry. Export comparison and all
    /// filesystem/host work stay on the worker, before binding the server.
    /// Does not assign a presentation association; caller handoff is separate.
    pub fn start_trusted_authored_preview(request: TrustedCompiledPreview,
        snapshot: crate::application::build::BuildSnapshot) -> std::io::Result<Self>
    {
        Self::spawn(move |mailbox| {
            if mailbox.cancelled() { return DebugWorkerStatus::Stopped; }
            let binding = match super::physics_debug_authored_binding::AuthoredPreviewBinding::from_snapshot(&snapshot) {
                Ok(binding) => binding,
                Err(_) if mailbox.cancelled() => return DebugWorkerStatus::Stopped,
                Err(error) => return DebugWorkerStatus::Failed(DebugWorkerFailure::AuthoredBinding(error)),
            };
            if mailbox.cancelled() { return DebugWorkerStatus::Stopped; }
            match request.into_command() {
                Ok((command, output)) => {
                    if mailbox.cancelled() { return DebugWorkerStatus::Stopped; }
                    match PreviewAssets::from_authored_preview(&output, &binding) {
                        Ok(assets) => run_browser(command, assets, true, mailbox),
                        Err(_) if mailbox.cancelled() => DebugWorkerStatus::Stopped,
                        Err(error) => DebugWorkerStatus::Failed(DebugWorkerFailure::BrowserAssets(error)),
                    }
                }
                Err(_) if mailbox.cancelled() => DebugWorkerStatus::Stopped,
                Err(error) => DebugWorkerStatus::Failed(DebugWorkerFailure::PreviewLaunch(error)),
            }
        })
    }

    /// Build and launch from one retained snapshot and the project's
    /// explicit verified solver configuration; no output publication.
    pub fn start_build_authored_preview(request: super::physics_debug_preview_build::TrustedAuthoredPreviewBuild,
        project: PathBuf, snapshot: crate::application::build::BuildSnapshot) -> std::io::Result<Self>
    {
        Self::spawn_with_status(DebugWorkerStatus::Building, move |mailbox| {
            if mailbox.cancelled() { return DebugWorkerStatus::Stopped; }
            let continuous = request.simulation() == AuthoredPreviewMode::Continuous;
            match request.prepare(&project, &snapshot, &mailbox.staging_control) {
                Ok((command, assets)) => {
                    // Owned build is the only entry that publishes provenance.
                    // This is still hidden until an authenticated frame.
                    let provenance = assets.settings_provenance().cloned().map(Arc::new);
                    *mailbox.settings_provenance.lock().unwrap_or_else(|p| p.into_inner()) = provenance.clone();
                    thread::scope(|scope| {
                        let (stop, receive) = std::sync::mpsc::channel();
                        if let Some(proof) = provenance {
                            let project = &project;
                            // Failure to spawn only leaves the comparison unavailable.
                            let _ = thread::Builder::new().name("physics-settings".into())
                                .spawn_scoped(scope, move || monitor_settings(project, &proof, mailbox, receive));
                        }
                        let status = match assets {
                            PreparedAuthoredAssets::Frames(assets) => run_browser_with_lifetime(command, assets, true, mailbox,
                                continuous.then_some(Duration::from_secs(15 * 60))),
                            PreparedAuthoredAssets::Playback(verified) =>
                                run_verified_playback_with_shutdown(command, verified, mailbox, BrowserShutdownPolicy::Cooperative),
                        };
                        drop(stop);
                        status
                    })
                }
                Err(_) if mailbox.cancelled() => DebugWorkerStatus::Stopped,
                Err(error) => DebugWorkerStatus::Failed(DebugWorkerFailure::AuthoredBuild(error)),
            }
        })
    }

    /// Legacy verified prebuilt regression; deliberately keep the old
    /// stop-marker path independently qualified after production opt-in.
    #[cfg(test)]
    pub(super) fn start_verified_playback(command: Command, verified: VerifiedPlaybackAssets)
        -> std::io::Result<Self>
    {
        Self::spawn(move |mailbox| run_verified_playback(command, verified, mailbox))
    }

    // Prebuilt qualification uses the same cooperative policy as the
    // owned Playback build, without skipping its independent asset proof.
    #[cfg(test)]
    fn start_verified_cooperative_playback(command: Command, verified: VerifiedPlaybackAssets)
        -> std::io::Result<Self>
    {
        Self::spawn(move |mailbox| run_verified_playback_with_shutdown(command, verified, mailbox,
            BrowserShutdownPolicy::Cooperative))
    }

    fn start_compiled(command: Command, output: PathBuf, managed: bool) -> std::io::Result<Self> {
        Self::spawn(move |mailbox| run_compiled(command, output, managed, mailbox))
    }

    fn spawn(run: impl FnOnce(&Mailbox) -> DebugWorkerStatus + Send + 'static)
        -> std::io::Result<Self>
    {
        Self::spawn_with_status(DebugWorkerStatus::Starting, run)
    }

    fn spawn_with_status(initial: DebugWorkerStatus,
        run: impl FnOnce(&Mailbox) -> DebugWorkerStatus + Send + 'static)
        -> std::io::Result<Self>
    {
        let mailbox = Arc::new(Mailbox {
            cancelled: AtomicBool::new(false),
            staging_control: crate::application::build::BuildControl::default(),
            latest: Mutex::new(DebugWorkerSnapshot::empty(initial)),
            playback: Mutex::new(PlaybackMailbox::default()),
            shutdown_outcome: Mutex::new(None),
            settings_provenance: Mutex::new(None),
            settings_observation: Mutex::new(None),
            #[cfg(test)]
            pause_after_command_write: AtomicBool::new(false),
            #[cfg(test)]
            command_write_observed: AtomicBool::new(false),
        });
        let shared = mailbox.clone();
        let thread = thread::Builder::new().name("physics-debug".into()).spawn(move || {
            // RAII resources unwind before the terminal snapshot is published.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&shared)));
            let status = match result {
                Ok(status) => status,
                Err(_) => DebugWorkerStatus::Failed(DebugWorkerFailure::Panicked),
            };
            shared.revoke_playback();
            *shared.settings_provenance.lock().unwrap_or_else(|p| p.into_inner()) = None;
            *shared.settings_observation.lock().unwrap_or_else(|p| p.into_inner()) = None;
            shared.publish(DebugWorkerSnapshot::empty(status));
        })?;
        Ok(Self { mailbox, thread: Some(thread) })
    }

    pub fn request_stop(&self) {
        self.mailbox.cancelled.store(true, Ordering::Release);
        self.mailbox.staging_control.cancel();
    }

    /// Nonblocking UI handoff; success means queued, not executed.
    pub fn request_playback(&self, command: PlaybackCommand) -> Result<(), PlaybackRequestError> {
        if self.mailbox.cancelled() { return Err(PlaybackRequestError::Unavailable); }
        let mut playback = self.mailbox.playback.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => PlaybackRequestError::Contended,
            TryLockError::Poisoned(_) => PlaybackRequestError::Unavailable,
        })?;
        if self.mailbox.cancelled() { return Err(PlaybackRequestError::Unavailable); }
        playback.submit(command, Instant::now())
    }

    pub fn try_playback_view(&self) -> Option<PlaybackWorkerView> {
        if self.mailbox.cancelled() { return None; }
        let view = self.mailbox.playback.try_lock().ok()?.view();
        if self.mailbox.cancelled() { None } else { view }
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

    /// Detached, immutable provenance of the owned build's staged inputs.
    /// Never read project files on the UI thread or report an unconnected
    /// worker's config as active. Stop and terminal state revoke the view.
    pub fn try_settings_provenance(&self) -> Option<Arc<PreviewSettingsProvenance>> {
        let connected = || self.try_snapshot().is_some_and(|frame|
            frame.status == DebugWorkerStatus::Connected && frame.sequence.is_some());
        if self.mailbox.cancelled() || !connected() { return None; }
        let proof = self.mailbox.settings_provenance.try_lock().ok()?.clone();
        if self.mailbox.cancelled() || !connected() { None } else { proof }
    }

    /// Only expose fresh observations for the still-connected owned session.
    /// Missing, stale or contended observations never imply matching.
    pub fn try_settings_drift(&self) -> Option<SettingsDrift> {
        self.try_settings_provenance()?;
        let observed = (*self.mailbox.settings_observation.try_lock().ok()?)?;
        let drift = observed.fresh_drift(Instant::now())?;
        self.try_settings_provenance()?;
        Some(drift)
    }

    /// Nonblocking, available only after the terminal snapshot. A missing
    /// outcome is not confirmation (native worker, early failure, or contention).
    pub fn try_shutdown_outcome(&self) -> Option<BrowserDebugShutdownOutcome> {
        if !self.try_snapshot()?.status.terminal() { return None; }
        *self.mailbox.shutdown_outcome.try_lock().ok()?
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

fn run_compiled(command: Command, output: PathBuf, managed: bool, mailbox: &Mailbox) -> DebugWorkerStatus {
    if mailbox.cancelled() { return DebugWorkerStatus::Stopped; }
    match PreviewAssets::from_compiled_preview(&output) {
        Ok(assets) => run_browser(command, assets, managed, mailbox),
        Err(_) if mailbox.cancelled() => DebugWorkerStatus::Stopped,
        Err(error) => DebugWorkerStatus::Failed(DebugWorkerFailure::BrowserAssets(error)),
    }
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

fn run_browser(command: Command, assets: PreviewAssets, managed: bool, mailbox: &Mailbox) -> DebugWorkerStatus {
    run_browser_with_lifetime(command, assets, managed, mailbox, None)
}

fn run_browser_with_lifetime(command: Command, assets: PreviewAssets, managed: bool,
    mailbox: &Mailbox, lifetime: Option<Duration>) -> DebugWorkerStatus {
    let cancelled = || mailbox.cancelled();
    if cancelled() { return DebugWorkerStatus::Stopped; }
    let prepared = match PreparedBrowserDebugLaunch::prepare(assets) {
        Ok(value) => value,
        Err(error) => return DebugWorkerStatus::Failed(DebugWorkerFailure::BrowserLaunch(error)),
    };
    run_prepared_browser(command, prepared, managed, mailbox, lifetime, false, BrowserShutdownPolicy::Legacy)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BrowserShutdownPolicy { Legacy, Cooperative }

impl BrowserShutdownPolicy {
    fn cooperative(self) -> bool { self == Self::Cooperative }

    fn admit(self, stopped: bool, idle_playback: bool, active_receiver: bool, lifetime_valid: bool) -> bool {
        self.cooperative() && stopped && idle_playback && active_receiver && lifetime_valid
    }

    fn cancel_http(self, received: bool, cancelled: bool, expired: bool) -> bool {
        expired || (cancelled && !(self.cooperative() && received))
    }
}

#[cfg(test)]
fn run_verified_playback(command: Command, verified: VerifiedPlaybackAssets, mailbox: &Mailbox) -> DebugWorkerStatus {
    run_verified_playback_with_shutdown(command, verified, mailbox, BrowserShutdownPolicy::Legacy)
}

fn run_verified_playback_with_shutdown(command: Command, verified: VerifiedPlaybackAssets, mailbox: &Mailbox,
    policy: BrowserShutdownPolicy) -> DebugWorkerStatus {
    if mailbox.cancelled() { return DebugWorkerStatus::Stopped; }
    let prepared = match PreparedBrowserDebugLaunch::prepare_verified_playback(verified) {
        Ok(value) => value,
        Err(error) => return DebugWorkerStatus::Failed(DebugWorkerFailure::BrowserLaunch(error)),
    };
    run_prepared_browser(command, prepared, true, mailbox, Some(Duration::from_secs(15 * 60)), true, policy)
}

fn run_prepared_browser(mut command: Command, prepared: PreparedBrowserDebugLaunch, managed: bool,
    mailbox: &Mailbox, lifetime: Option<Duration>, playback: bool, policy: BrowserShutdownPolicy) -> DebugWorkerStatus {
    if mailbox.cancelled() { return DebugWorkerStatus::Stopped; }
    let launch = if policy.cooperative() { prepared.launch_with_shutdown_marker(&mut command) }
        else if managed { prepared.launch_with_stop_marker(&mut command) }
        else { prepared.launch(&mut command) };
    let mut host = match launch {
        Ok(value) => value,
        Err(error) => return DebugWorkerStatus::Failed(DebugWorkerFailure::BrowserLaunch(error)),
    };
    let deadline = lifetime.map(|duration| Instant::now() + duration);
    let status = poll_browser(&mut host, mailbox, deadline, playback, policy);
    let idle_playback = mailbox.revoke_playback_for_shutdown();
    // A terminal snapshot is not published until shutdown and direct-child
    // fallback have completed. No geometry or control view survives Stop.
    mailbox.publish(DebugWorkerSnapshot::empty(DebugWorkerStatus::Stopping));
    let cooperative = policy.admit(status == DebugWorkerStatus::Stopped, idle_playback,
        host.server().status() == BrowserDebugStatus::Active,
        deadline.is_none_or(|at| Instant::now() < at));
    let result = if cooperative { host.shutdown_cooperatively() } else { host.shutdown() };
    match result {
        Ok(outcome) => {
            *mailbox.shutdown_outcome.lock().unwrap_or_else(|p| p.into_inner()) = Some(outcome);
            status
        }
        Err(error) => DebugWorkerStatus::Failed(DebugWorkerFailure::BrowserStop(error)),
    }
}

fn poll_browser(host: &mut LaunchedBrowserDebugHost, mailbox: &Mailbox, deadline: Option<Instant>, playback: bool,
    policy: BrowserShutdownPolicy) -> DebugWorkerStatus {
    let expired = || deadline.is_some_and(|at| Instant::now() >= at);
    mailbox.publish(DebugWorkerSnapshot::empty(DebugWorkerStatus::AwaitingPeer));
    let mut received = false;
    loop {
        if mailbox.cancelled() { return DebugWorkerStatus::Stopped; }
        if expired() { return DebugWorkerStatus::Failed(DebugWorkerFailure::SessionLifetimeExpired); }
        if playback && received {
            // No network or server calls while holding the mailbox mutex.
            let queued = mailbox.playback.lock().unwrap_or_else(|p| p.into_inner()).take(Instant::now());
            let command = match queued {
                Ok(command) => command,
                Err(error) => return DebugWorkerStatus::Failed(DebugWorkerFailure::Playback(error)),
            };
            if let Some(command) = command {
                if mailbox.cancelled() { return DebugWorkerStatus::Stopped; }
                let sequence = match host.server().enqueue_playback_at(command.command, command.submitted) {
                    Ok(sequence) => sequence,
                    Err(error) => return DebugWorkerStatus::Failed(DebugWorkerFailure::Playback(error)),
                };
                if let Err(error) = mailbox.playback.lock().unwrap_or_else(|p| p.into_inner()).dispatched(sequence) {
                    return DebugWorkerStatus::Failed(DebugWorkerFailure::Playback(error));
                }
            }
        }
        // After an acknowledged frame, cooperative Stop lets the current
        // bounded HTTP poll settle. The lifetime deadline still cancels it.
        // No subsequent owner command or frame is published on cancellation.
        let result = host.server().poll_once(&|| policy.cancel_http(received, mailbox.cancelled(), expired()));
        #[cfg(test)]
        if policy.cooperative() && matches!(&result, Ok(BrowserDebugPoll::PlaybackResponded(200))) {
            mailbox.await_stop_after_command_write();
        }
        if mailbox.cancelled() {
            if policy.cooperative() && matches!(&result, Err(_) | Ok(BrowserDebugPoll::ResponseLost | BrowserDebugPoll::Finished(_))) {
                // An ambiguous/lost exchange cannot qualify for drain.
                host.server().close();
            }
            return DebugWorkerStatus::Stopped;
        }
        if expired() { return DebugWorkerStatus::Failed(DebugWorkerFailure::SessionLifetimeExpired); }
        match result {
            Ok(BrowserDebugPoll::Responded(204)) => {
                // A successful local response write is required before
                // publication. Recheck expiry before reading the frame.
                let session = host.server().session();
                let Some(sequence) = session.sequence() else {
                    return DebugWorkerStatus::Disconnected;
                };
                received = true;
                mailbox.publish(DebugWorkerSnapshot {
                    status: DebugWorkerStatus::Connected,
                    sequence: Some(sequence),
                    lines: Arc::from(session.lines()),
                });
            }
            Ok(BrowserDebugPoll::Finished(BrowserDebugStatus::Expired)) => {
                return if received { DebugWorkerStatus::Disconnected }
                    else { DebugWorkerStatus::Failed(DebugWorkerFailure::BrowserExpiredBeforeFrame) };
            }
            Ok(BrowserDebugPoll::Finished(_)) => {
                return DebugWorkerStatus::Failed(DebugWorkerFailure::BrowserClosed);
            }
            Ok(BrowserDebugPoll::ResponseLost) => {
                // The HTTP server closes only for lost debug acknowledgements;
                // an asset GET response loss alone is not a session failure.
                if host.server().status() == BrowserDebugStatus::Closed {
                    return DebugWorkerStatus::Failed(DebugWorkerFailure::BrowserResponseLost);
                }
            }
            Ok(_) => {}
            Err(error) => return DebugWorkerStatus::Failed(DebugWorkerFailure::BrowserServer(error)),
        }
        // poll_once has finished writing any ACK response. Only now can
        // the UI observe the new confirmed state; failed/expired sessions
        // return no snapshot and are revoked before cleanup.
        if playback && received {
            let Some(confirmed) = host.server().playback_snapshot() else {
                return DebugWorkerStatus::Failed(DebugWorkerFailure::BrowserClosed);
            };
            if let Err(error) = mailbox.playback.lock().unwrap_or_else(|p| p.into_inner()).observe(confirmed) {
                return DebugWorkerStatus::Failed(DebugWorkerFailure::Playback(error));
            }
        }
        match host.try_wait() {
            Ok(None) => {}
            Ok(Some(status)) if status.success() && received => return DebugWorkerStatus::Disconnected,
            Ok(Some(_)) => return DebugWorkerStatus::Failed(DebugWorkerFailure::ChildExit),
            Err(error) => return DebugWorkerStatus::Failed(DebugWorkerFailure::ChildWait(error.kind())),
        }
        thread::sleep(Duration::from_millis(5));
    }
    // The outer owner closes the receiver and shuts down the host.
}

fn transport_status(error: DebugTransportError, cancelled: bool) -> DebugWorkerStatus {
    if cancelled || error == DebugTransportError::Cancelled {
        DebugWorkerStatus::Stopped
    } else {
        DebugWorkerStatus::Failed(DebugWorkerFailure::Transport(error))
    }
}

#[cfg(test)]
pub(crate) fn single_frame_browser_worker_fixture() -> PhysicsDebugWorker {
    PhysicsDebugWorker::start_browser(tests::browser_probe_command("first"), tests::browser_assets()).unwrap()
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

    /// Actual Engine TS sampler + Node peer, launched by the production Rust
    /// worker. CI supplies a pinned checkout; missing prerequisites fail.
    #[test]
    #[ignore = "requires pinned Engine checkout and Node host; explicitly run by Verify"]
    fn actual_engine_sampled_worker_roundtrip() {
        use crate::application::physics_debug_session::{DebugLineRole, DebugPoint};
        use crate::infrastructure::host_process::RunDirectory;
        use std::{fs, path::PathBuf};

        let root = PathBuf::from(std::env::var_os("COCOS_PHYSICS_DEBUG_ENGINE_ROOT")
            .expect("COCOS_PHYSICS_DEBUG_ENGINE_ROOT is required"));
        let node = PathBuf::from(std::env::var_os("COCOS_PHYSICS_DEBUG_NODE")
            .expect("COCOS_PHYSICS_DEBUG_NODE is required"));
        assert!(root.is_absolute() && root.is_dir());
        assert!(node.is_absolute() && node.is_file());
        let probe = root.join("scripts/physics/physics-debug-sampled-probe.cjs");
        assert!(probe.is_file(), "Pinned Engine sampled probe is required");

        // Test-only marker contains no credential or command. Its existence
        // lets a slow CI observer explicitly request empty frames.
        let directory = RunDirectory::create().expect("Create isolated probe directory");
        let marker = directory.0.join("clear");
        assert!(marker.is_absolute() && !marker.exists());
        let mut command = Command::new(node);
        command.arg(probe).arg("--hold-until-stop").arg(&marker).current_dir(&root);

        // Join even on assertion failure, before the marker directory drops.
        // This is a test thread, not the Editor UI thread.
        struct WorkerGuard(Option<PhysicsDebugWorker>);
        impl Drop for WorkerGuard {
            fn drop(&mut self) {
                if let Some(worker) = self.0.take() {
                    let _ = worker.stop_and_join();
                }
            }
        }
        let mut owner = WorkerGuard(Some(PhysicsDebugWorker::start(command).expect("Start actual Node worker")));
        let worker = owner.0.as_ref().unwrap();

        fn assert_origin(snapshot: &DebugWorkerSnapshot) -> u32 {
            assert_eq!(snapshot.status, DebugWorkerStatus::Connected);
            let sequence = snapshot.sequence.expect("Sampled sequence");
            let x = f64::from(sequence) * 10.;
            assert_eq!(snapshot.lines.len(), 2);
            assert_eq!(snapshot.lines[0].role, DebugLineRole::DynamicOrigin);
            assert_eq!(snapshot.lines[0].from, DebugPoint { x: x - 2., y: 20. });
            assert_eq!(snapshot.lines[0].to, DebugPoint { x: x + 2., y: 20. });
            assert_eq!(snapshot.lines[1].role, DebugLineRole::DynamicOrigin);
            assert_eq!(snapshot.lines[1].from, DebugPoint { x, y: 18. });
            assert_eq!(snapshot.lines[1].to, DebugPoint { x, y: 22. });
            sequence
        }

        // The mailbox is latest-only: observing sequence 1 specifically
        // would incorrectly require the UI to see every sample.
        let first = wait_for(worker, |s| s.sequence.is_some() && !s.lines.is_empty());
        let first_sequence = assert_origin(&first);
        let second = wait_for(worker, |s| s.sequence.is_some_and(|n| n > first_sequence));
        let second_sequence = assert_origin(&second);
        assert!(!Arc::ptr_eq(&first.lines, &second.lines));
        assert_eq!(assert_origin(&first), first_sequence);

        fs::write(&marker, []).expect("Request empty frame from CI probe");
        let cleared = wait_for(worker, |s| s.status == DebugWorkerStatus::Connected
            && s.sequence.is_some_and(|n| n > second_sequence) && s.lines.is_empty());
        let clear_sequence = cleared.sequence.unwrap();
        // Observe another empty frame: clearing is a connected state, not
        // an EOF/teardown artifact or a one-shot fixture.
        let next = wait_for(worker, |s| s.status == DebugWorkerStatus::Connected
            && s.sequence.is_some_and(|n| n > clear_sequence));
        assert!(next.lines.is_empty());
        assert_eq!(assert_origin(&second), second_sequence);

        worker.request_stop();
        let stopped = wait_for(worker, |s| s.status.terminal());
        assert_eq!(stopped.status, DebugWorkerStatus::Stopped);
        assert_eq!(stopped.sequence, None);
        assert!(stopped.lines.is_empty());
        owner.0.take().unwrap().stop_and_join().expect("Join actual Engine worker");
    }

    pub(super) fn browser_assets() -> PreviewAssets {
        use crate::infrastructure::physics_debug_preview_assets::PreviewAssetKind;
        let mut assets = PreviewAssets::default();
        assets.insert("/", PreviewAssetKind::Html, b"<html>worker fixture</html>".to_vec()).unwrap();
        assets
    }

    pub(super) fn browser_probe_command(mode: &str) -> Command {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.args(["--exact", "infrastructure::physics_debug_worker::tests::browser_worker_child_probe", "--ignored"])
            .env("COCOS_BROWSER_WORKER_PROBE", mode);
        command
    }

    #[test]
    #[ignore = "explicit subprocess for browser worker lifecycle tests"]
    fn browser_worker_child_probe() {
        let Ok(mode) = std::env::var("COCOS_BROWSER_WORKER_PROBE") else { return; };
        let mut bootstrap = [0u8; 54];
        std::io::stdin().read_exact(&mut bootstrap).unwrap();
        assert_eq!(&bootstrap[..4], b"CDB1");
        if mode == "exit" { return; }
        if mode == "wait" {
            thread::sleep(Duration::from_secs(20));
            return;
        }
        let port = u16::from_be_bytes(bootstrap[4..6].try_into().unwrap());
        let address = format!("127.0.0.1:{port}");
        let session = bootstrap[6..22].iter().map(|b| format!("{b:02x}")).collect::<String>();
        let token = bootstrap[22..].iter().map(|b| format!("{b:02x}")).collect::<String>();
        let mut packet: Value = serde_json::from_str(include_str!("../../docs/contracts/physics-debug-2d-v1.json")).unwrap();
        packet["session"] = json!(session);
        for sequence in 1..=2 {
            packet["sequence"] = json!(sequence);
            if sequence == 2 { packet["frame"]["lines"] = json!([]); }
            let payload = serde_json::to_vec(&packet).unwrap();
            let mut stream = TcpStream::connect(&address).unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
            write!(stream, "POST /__cocos_debug/physics-2d/v1/frame HTTP/1.1\r\nHost: {address}\r\nOrigin: http://{address}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n", payload.len()).unwrap();
            stream.write_all(&payload).unwrap();
            let mut response = String::new();
            stream.read_to_string(&mut response).unwrap();
            assert!(response.starts_with("HTTP/1.1 204 "));
            if mode == "first" { break; }
        }
        // No extra frames; allow the owner to observe expiry or cancel.
        thread::sleep(Duration::from_secs(20));
    }

    #[test]
    fn browser_worker_publishes_latest_empty_frame_and_expires() {
        let worker = PhysicsDebugWorker::start_browser(browser_probe_command("clear"), browser_assets()).unwrap();
        let frame = wait_for(&worker, |s| s.sequence == Some(2));
        assert_eq!(frame.status, DebugWorkerStatus::Connected);
        assert!(frame.lines.is_empty());
        let terminal = wait_for(&worker, |s| s.status.terminal());
        assert_eq!(terminal.status, DebugWorkerStatus::Disconnected);
        assert_eq!(terminal.sequence, None);
        assert!(terminal.lines.is_empty());
        worker.stop_and_join().unwrap();
    }

    #[test]
    fn playback_handle_is_nonblocking_and_stop_revokes_even_under_contention() {
        let worker = PhysicsDebugWorker::spawn(|mailbox| {
            while !mailbox.cancelled() { thread::sleep(Duration::from_millis(5)); }
            DebugWorkerStatus::Stopped
        }).unwrap();
        {
            let mut mailbox = worker.mailbox.playback.lock().unwrap();
            use crate::application::physics_debug_playback::{PlaybackSnapshot, PlaybackState};
            mailbox.observe(PlaybackSnapshot { state: PlaybackState::Running, completed_steps: 0, acknowledged_sequence: 0 }).unwrap();
            assert!(worker.try_playback_view().is_none());
            assert_eq!(worker.request_playback(PlaybackCommand::Pause), Err(PlaybackRequestError::Contended));
            worker.request_stop();
            assert!(worker.try_playback_view().is_none());
            assert_eq!(worker.request_playback(PlaybackCommand::Pause), Err(PlaybackRequestError::Unavailable));
        }
        let terminal = wait_for(&worker, |s| s.status.terminal());
        assert_eq!(terminal.status, DebugWorkerStatus::Stopped);
        assert!(worker.try_playback_view().is_none());
        worker.stop_and_join().unwrap();
    }

    #[test]
    fn bounded_browser_lifetime_expires_before_first_frame() {
        let worker = PhysicsDebugWorker::spawn(move |mailbox| {
            run_browser_with_lifetime(browser_probe_command("wait"), browser_assets(), false,
                mailbox, Some(Duration::from_millis(100)))
        }).unwrap();
        let terminal = wait_for(&worker, |s| s.status.terminal());
        assert_eq!(terminal.status, DebugWorkerStatus::Failed(DebugWorkerFailure::SessionLifetimeExpired));
        assert_eq!(terminal.sequence, None);
        assert!(terminal.lines.is_empty());
        worker.stop_and_join().unwrap();
    }

    #[test]
    fn browser_worker_stops_and_preserves_detached_snapshot() {
        let worker = PhysicsDebugWorker::start_browser(browser_probe_command("first"), browser_assets()).unwrap();
        let frame = wait_for(&worker, |s| s.sequence == Some(1));
        assert!(worker.try_playback_view().is_none());
        assert_eq!(worker.request_playback(PlaybackCommand::Pause), Err(PlaybackRequestError::Unavailable));
        assert_eq!(frame.lines.len(), 3);
        let again = worker.try_snapshot().unwrap();
        assert!(Arc::ptr_eq(&frame.lines, &again.lines));
        worker.request_stop();
        let stopped = wait_for(&worker, |s| s.status.terminal());
        assert_eq!(stopped.status, DebugWorkerStatus::Stopped);
        assert_eq!(stopped.sequence, None);
        assert!(stopped.lines.is_empty());
        assert_eq!(frame.lines.len(), 3);
        worker.stop_and_join().unwrap();
    }

    #[test]
    fn browser_worker_stop_before_frame_and_early_child_exit() {
        let worker = PhysicsDebugWorker::start_browser(browser_probe_command("wait"), browser_assets()).unwrap();
        wait_for(&worker, |s| s.status == DebugWorkerStatus::AwaitingPeer);
        worker.request_stop();
        assert_eq!(wait_for(&worker, |s| s.status.terminal()).status, DebugWorkerStatus::Stopped);
        worker.stop_and_join().unwrap();
        let worker = PhysicsDebugWorker::start_browser(browser_probe_command("exit"), browser_assets()).unwrap();
        let terminal = wait_for(&worker, |s| s.status.terminal());
        assert_eq!(terminal.status, DebugWorkerStatus::Failed(DebugWorkerFailure::ChildExit));
        assert!(terminal.lines.is_empty());
        worker.stop_and_join().unwrap();
    }

    #[test]
    fn settings_observation_never_promotes_stale_or_future_samples() {
        let checked_at = Instant::now();
        for drift in [SettingsDrift::Matching, SettingsDrift::Changed, SettingsDrift::Unavailable] {
            let observed = SettingsObservation { drift, checked_at };
            assert_eq!(observed.fresh_drift(checked_at), Some(drift));
            assert_eq!(observed.fresh_drift(checked_at + SETTINGS_MAX_AGE), Some(drift));
            assert_eq!(observed.fresh_drift(checked_at + SETTINGS_MAX_AGE + Duration::from_nanos(1)), None);
            let future = SettingsObservation { drift, checked_at: checked_at + Duration::from_secs(1) };
            assert_eq!(future.fresh_drift(checked_at), None);
        }
    }

    #[test]
    fn cooperative_worker_stop_policy_fails_closed() {
        use BrowserShutdownPolicy::*;
        assert!(Cooperative.admit(true, true, true, true));
        assert!(!Legacy.admit(true, true, true, true));
        for (stopped, idle, active, valid) in [(false,true,true,true), (true,false,true,true),
            (true,true,false,true), (true,true,true,false)] {
            assert!(!Cooperative.admit(stopped, idle, active, valid));
        }
        assert!(Legacy.cancel_http(true, true, false));
        assert!(Cooperative.cancel_http(false, true, false));
        assert!(!Cooperative.cancel_http(true, true, false));
        assert!(Cooperative.cancel_http(true, false, true));
        assert!(Cooperative.cancel_http(true, true, true));
    }

    #[test]
    fn browser_worker_failure_snapshot_clones_typed_errors() {
        for failure in [
            DebugWorkerFailure::BrowserAssets(PreviewAssetError::InvalidInventory),
            DebugWorkerFailure::BrowserLaunch(BrowserDebugLaunchError::Assets(PreviewAssetError::MissingPage)),
            DebugWorkerFailure::BrowserServer(BrowserDebugServerError::Cancelled),
            DebugWorkerFailure::BrowserStop(BrowserDebugStopError::Deadline),
        ] {
            let original = DebugWorkerSnapshot::empty(DebugWorkerStatus::Failed(failure));
            let cloned = original.clone();
            assert_eq!(original.status, cloned.status);
            assert!(cloned.lines.is_empty());
        }
    }

    fn managed_engine_command(root: PathBuf, node: PathBuf, chrome: PathBuf) -> Command {
        // Invoke the real Engine CLI, not the CI-only marker wrapper.
        let engine_contract = std::fs::read_to_string(root.join("docs/contracts/physics-debug-host-stop-v1.md"))
            .expect("Pinned Engine stop contract required");
        assert_eq!(engine_contract.replace("\r\n", "\n"),
            include_str!("../../docs/contracts/physics-debug-host-stop-v1.md").replace("\r\n", "\n"),
            "Cross-repository stop contract drift");
        let cli = root.join("scripts/physics/physics-debug-chromium-host.cjs");
        assert!(cli.is_file() && chrome.is_file());
        let mut command = Command::new(node);
        command.arg(cli).arg(chrome).arg("--headless").current_dir(root);
        command
    }

    // On assertion failure join on the test thread, never on the UI.
    struct ManagedWorkerGuard(Option<PhysicsDebugWorker>);
    impl Drop for ManagedWorkerGuard {
        fn drop(&mut self) {
            if let Some(worker) = self.0.take() {
                let _ = worker.stop_and_join();
            }
        }
    }

    fn required_browser_path(name: &str) -> PathBuf {
        let path = PathBuf::from(std::env::var_os(name).expect("Missing browser worker prerequisite"));
        assert!(path.is_absolute(), "{name} must be absolute");
        path
    }

    /// Linux Verify explicitly supplies the pinned Engine host and real
    /// Chromium. The existing staged-module fixture sends a clear frame.
    #[test]
    #[ignore = "requires pinned Engine checkout, Node and Chromium"]
    fn actual_browser_worker_managed_roundtrip() {
        use std::path::Path;
        let root = required_browser_path("COCOS_PHYSICS_DEBUG_ENGINE_ROOT");
        let node = required_browser_path("COCOS_PHYSICS_DEBUG_NODE");
        let chrome = required_browser_path("COCOS_TEST_CHROME");
        let probe = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/physics/chromium-debug-probe.cjs");
        let output = Command::new(&node).arg(&probe).arg("--assets").arg(&root).output().unwrap();
        assert!(output.status.success() && output.stdout.len() <= 1024 * 1024);
        let staged: std::collections::BTreeMap<String, String> = serde_json::from_slice(&output.stdout).unwrap();
        let mut assets = PreviewAssets::default();
        for (path, source) in staged {
            let kind = if path == "/" { super::super::physics_debug_preview_assets::PreviewAssetKind::Html }
                else { super::super::physics_debug_preview_assets::PreviewAssetKind::JavaScript };
            assets.insert(&path, kind, source.into_bytes()).unwrap();
        }
        let command = managed_engine_command(root, node, chrome);
        let worker = PhysicsDebugWorker::start_managed_browser(command, assets).unwrap();
        let mut owner = ManagedWorkerGuard(Some(worker));
        let worker = owner.0.as_ref().unwrap();
        let frame = wait_for(worker, |s| s.sequence == Some(2));
        assert_eq!(frame.status, DebugWorkerStatus::Connected);
        assert!(frame.lines.is_empty());
        worker.request_stop();
        let terminal = wait_for(worker, |s| s.status.terminal());
        assert_eq!(terminal.status, DebugWorkerStatus::Stopped);
        assert_eq!(terminal.sequence, None);
        assert!(terminal.lines.is_empty());
        owner.0.take().unwrap().stop_and_join().unwrap();
    }

    /// Required by Engine WASM CI with the exact output previously
    /// qualified by the Node oracle and direct Rust receiver. The mailbox
    /// is intentionally latest-only: an observer can skip sequences 1/2.
    #[test]
    #[ignore = "requires trusted compiled Engine WASM preview and actual Chromium"]
    fn actual_compiled_browser_worker_managed_roundtrip() {
        let root = required_browser_path("COCOS_PHYSICS_DEBUG_ENGINE_ROOT");
        let node = required_browser_path("COCOS_PHYSICS_DEBUG_NODE");
        let chrome = required_browser_path("COCOS_TEST_CHROME");
        let output = required_browser_path("COCOS_COMPILED_DEBUG_PREVIEW");
        assert!(output.join("inventory.json").is_file());
        assert!(output.join("assets").is_dir());
        let command = managed_engine_command(root, node, chrome);
        let worker = PhysicsDebugWorker::start_managed_compiled_browser(command, output)
            .expect("Start actual compiled browser worker");
        assert_compiled_worker_roundtrip(worker);
    }

    /// Same actual compiled solver bytes, but through the typed launch and
    /// strict receipt verifier. Engine CI runs this separately; not a mock.
    #[test]
    #[ignore = "requires actual Engine receipt, compiled WASM and Chromium"]
    fn actual_receipted_trusted_preview_worker_roundtrip() {
        use crate::infrastructure::physics_debug_preview_launch::PreviewBrowserMode;
        let root = required_browser_path("COCOS_PHYSICS_DEBUG_ENGINE_ROOT");
        let node = required_browser_path("COCOS_PHYSICS_DEBUG_NODE");
        let chrome = required_browser_path("COCOS_TEST_CHROME");
        let output = required_browser_path("COCOS_COMPILED_DEBUG_PREVIEW");
        assert!(output.join("receipt.json").is_file());
        assert!(output.join("inventory.json").is_file());
        let receipt_contract = std::fs::read_to_string(root.join("docs/contracts/physics-debug-preview-receipt-v1.md")).unwrap();
        assert_eq!(receipt_contract.replace("\r\n", "\n"),
            include_str!("../../docs/contracts/physics-debug-preview-receipt-v1.md").replace("\r\n", "\n"),
            "Cross-repository receipt contract drift");
        let stop_contract = std::fs::read_to_string(root.join("docs/contracts/physics-debug-host-stop-v1.md")).unwrap();
        assert_eq!(stop_contract.replace("\r\n", "\n"),
            include_str!("../../docs/contracts/physics-debug-host-stop-v1.md").replace("\r\n", "\n"),
            "Cross-repository stop contract drift");
        let request = TrustedCompiledPreview::new(node, root, chrome, output, PreviewBrowserMode::Headless).unwrap();
        // CI-only override is explicit and compiled out of production.
        let request = if std::env::var("COCOS_CHROMIUM_NO_SANDBOX").as_deref() == Ok("1") {
            request.with_ci_no_sandbox()
        } else { request };
        let worker = PhysicsDebugWorker::start_trusted_preview(request).expect("Start actual receipt-qualified worker");
        assert_compiled_worker_roundtrip(worker);
    }

    mod authored_fixture {
        use crate::domain::{Scene, Component, ComponentId, NodeId, Value, Vec2, Vec3};
        include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/physics/authored_scene.rs"));
    }

    /// Real managed Chromium, authenticated HTTP receiver and the same
    /// nonblocking request/view APIs intended for the Editor owner.
    #[test]
    #[ignore = "requires receipted controlled preview, real solver and Chromium"]
    fn actual_verified_playback_worker_roundtrip() {
        qualify_prebuilt_playback_worker(false);
    }

    #[test]
    #[ignore = "requires pinned cooperative Engine CLI, verified preview and real Chromium"]
    fn actual_verified_cooperative_playback_worker_roundtrip() {
        qualify_prebuilt_playback_worker(true);
    }

    fn qualify_prebuilt_playback_worker(cooperative: bool) {
        let (command, verified) = verified_playback_fixture();
        let worker = if cooperative {
            PhysicsDebugWorker::start_verified_cooperative_playback(command, verified)
        } else {
            PhysicsDebugWorker::start_verified_playback(command, verified)
        }.unwrap();
        qualify_playback_worker(ManagedWorkerGuard(Some(worker)), cooperative);
    }

    // Same independent authored binding, solver digest and receipted
    // compiled assets as the ordinary actual playback qualification.
    fn verified_playback_fixture() -> (Command, VerifiedPlaybackAssets) {
        use crate::application::build::{BuildControl, BuildSnapshot};
        use crate::infrastructure::{build::stage_authored_preview_solver,
            host_process::RunDirectory, physics_debug_authored_binding::AuthoredPreviewBinding,
            physics_debug_preview_launch::PreviewBrowserMode};
        let snapshot = BuildSnapshot { audio_mixer:Default::default(), runtime_systems:Default::default(),
            project_name: "PhysicsPlayerExport".into(), scene: authored_fixture::authored_scene().unwrap(),
            scene_url: None, design: (640.,480.), interfaces: Default::default(), implementations: Default::default(),
        };
        let binding = AuthoredPreviewBinding::from_snapshot(&snapshot).unwrap();
        let output = required_browser_path("COCOS_PLAYBACK_DEBUG_PREVIEW");
        let project = required_browser_path("COCOS_PLAYBACK_PROJECT");
        let stage = RunDirectory::create().unwrap();
        let (digest, expected) = stage_authored_preview_solver(&project, &stage.0, &BuildControl::default()).unwrap();
        assert_eq!(digest, std::env::var("COCOS_BOX2D_WASM_MANIFEST_SHA256").unwrap());
        let verified = PreviewAssets::from_verified_playback(&output, &binding, &expected, &digest).unwrap();
        let request = TrustedCompiledPreview::new(required_browser_path("COCOS_PHYSICS_DEBUG_NODE"),
            required_browser_path("COCOS_PHYSICS_DEBUG_ENGINE_ROOT"), required_browser_path("COCOS_TEST_CHROME"),
            output, PreviewBrowserMode::Headless).unwrap();
        let request = if std::env::var("COCOS_CHROMIUM_NO_SANDBOX").as_deref() == Ok("1") {
            request.with_ci_no_sandbox()
        } else { request };
        let (command, _) = request.into_command().unwrap();
        (command, verified)
    }

    /// Real CLI, before any Rust HTTP poll: startup cannot complete its
    /// initial acknowledged frame. The sibling immediate marker must
    /// terminate the host without claiming cooperative scene cleanup.
    #[test]
    #[ignore = "requires pinned cooperative Engine CLI and verified preview"]
    fn actual_cooperative_host_early_stop_fallback() {
        let (mut command, verified) = verified_playback_fixture();
        let prepared = PreparedBrowserDebugLaunch::prepare_verified_playback(verified).unwrap();
        let mut host = prepared.launch_with_shutdown_marker(&mut command).unwrap();
        assert_eq!(host.server().status(), BrowserDebugStatus::AwaitingFrame);
        assert!(host.server().session().sequence().is_none());
        assert_eq!(host.shutdown(), Ok(BrowserDebugShutdownOutcome::ImmediateStopped));
    }

    /// Force the queued-before-dispatch ordering without sleeps or retries
    /// of an accepted command. This is a test-only scheduling seam; the
    /// real worker, HTTP receiver, solver and CLI handle the subsequent Stop.
    #[test]
    #[ignore = "requires pinned cooperative Engine CLI, verified preview and real Chromium"]
    fn actual_cooperative_worker_pending_stop_fallback() {
        use crate::application::physics_debug_playback::PlaybackState;
        let (command, verified) = verified_playback_fixture();
        let mut owner = ManagedWorkerGuard(Some(
            PhysicsDebugWorker::start_verified_cooperative_playback(command, verified).unwrap()));
        let worker = owner.0.as_ref().unwrap();
        let retained = wait_for(worker, |frame| frame.status == DebugWorkerStatus::Connected
            && frame.sequence.is_some() && !frame.lines.is_empty());
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(view) = worker.try_playback_view() {
                assert_eq!(view.confirmed.state, PlaybackState::Running);
                assert_eq!(view.confirmed.acknowledged_sequence, 0);
                assert!(view.pending.is_none());
                break;
            }
            if let Some(frame) = worker.try_snapshot() {
                assert!(!frame.status.terminal(), "Worker ended before pending Stop: {:?}", frame.status);
            }
            assert!(Instant::now() < deadline, "Pending Stop admission deadline");
            thread::sleep(Duration::from_millis(5));
        }
        {
            // Hold only the short mailbox mutex, not a socket/process
            // lock. Submit and cancel before the worker can take the slot.
            let mut playback = worker.mailbox.playback.lock().unwrap();
            playback.submit(PlaybackCommand::Pause, Instant::now()).unwrap();
            assert_eq!(playback.view().unwrap().pending, Some(PlaybackCommand::Pause));
            worker.request_stop();
        }
        assert!(worker.try_playback_view().is_none());
        assert_eq!(worker.request_playback(PlaybackCommand::Pause), Err(PlaybackRequestError::Unavailable));
        let terminal = wait_for(worker, |s| s.status.terminal());
        assert_eq!(terminal.status, DebugWorkerStatus::Stopped);
        assert!(terminal.sequence.is_none() && terminal.lines.is_empty());
        assert_eq!(worker.try_shutdown_outcome(), Some(BrowserDebugShutdownOutcome::ImmediateStopped));
        assert!(!retained.lines.is_empty());
        owner.0.take().unwrap().stop_and_join().unwrap();
    }

    /// Stop after the actual authenticated HTTP command response was
    /// written, before the worker can poll/accept its execution ACK.
    /// The browser may already have executed the command; do not infer
    /// nonexecution or promote the last confirmed state.
    #[test]
    #[ignore = "requires pinned cooperative Engine CLI, verified preview and real Chromium"]
    fn actual_cooperative_worker_awaiting_ack_stop_fallback() {
        use crate::application::physics_debug_playback::PlaybackState;
        let (command, verified) = verified_playback_fixture();
        let mut owner = ManagedWorkerGuard(Some(
            PhysicsDebugWorker::start_verified_cooperative_playback(command, verified).unwrap()));
        let worker = owner.0.as_ref().unwrap();
        let retained = wait_for(worker, |frame| frame.status == DebugWorkerStatus::Connected
            && frame.sequence.is_some() && !frame.lines.is_empty());
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if let Some(view) = worker.try_playback_view() {
                assert_eq!(view.confirmed.state, PlaybackState::Running);
                assert_eq!(view.confirmed.acknowledged_sequence, 0);
                assert!(view.pending.is_none());
                break;
            }
            if let Some(frame) = worker.try_snapshot() {
                assert!(!frame.status.terminal(), "Worker ended before ACK Stop: {:?}", frame.status);
            }
            assert!(Instant::now() < deadline, "ACK Stop admission deadline");
            thread::sleep(Duration::from_millis(5));
        }
        worker.mailbox.pause_after_command_write.store(true, Ordering::Release);
        loop {
            match worker.request_playback(PlaybackCommand::Pause) {
                Ok(()) => break,
                Err(PlaybackRequestError::Contended) => {},
                Err(error) => panic!("Pause rejected: {error:?}"),
            }
            assert!(Instant::now() < deadline, "Pause submission deadline");
            thread::sleep(Duration::from_millis(1));
        }
        while !worker.mailbox.command_write_observed.load(Ordering::Acquire) {
            if let Some(frame) = worker.try_snapshot() {
                assert!(!frame.status.terminal(), "Worker ended before command write: {:?}", frame.status);
            }
            assert!(Instant::now() < deadline, "Actual HTTP command write deadline");
            thread::sleep(Duration::from_millis(1));
        }
        let view = worker.try_playback_view().expect("Awaiting ACK view");
        assert_eq!(view.pending, Some(PlaybackCommand::Pause));
        assert_eq!(view.confirmed.state, PlaybackState::Running);
        assert_eq!(view.confirmed.acknowledged_sequence, 0);
        assert_eq!(worker.try_shutdown_outcome(), None);
        worker.request_stop();
        assert!(worker.try_playback_view().is_none());
        assert_eq!(worker.request_playback(PlaybackCommand::Pause), Err(PlaybackRequestError::Unavailable));
        let terminal = wait_for(worker, |s| s.status.terminal());
        assert_eq!(terminal.status, DebugWorkerStatus::Stopped);
        assert!(terminal.sequence.is_none() && terminal.lines.is_empty());
        assert_eq!(worker.try_shutdown_outcome(), Some(BrowserDebugShutdownOutcome::ImmediateStopped));
        assert!(!retained.lines.is_empty());
        owner.0.take().unwrap().stop_and_join().unwrap();
    }

    /// Actual owned stage, not prebuilt artifact admission. Use a fresh
    /// project with the verified solver inputs and a previous output sentinel.
    #[test]
    #[ignore = "requires Engine build tools, actual solver and Chromium"]
    fn actual_owned_playback_worker_roundtrip() {
        use crate::application::build::BuildSnapshot;
        use crate::infrastructure::{host_process::RunDirectory,
            physics_debug_preview_build::TrustedAuthoredPreviewBuild,
            physics_debug_preview_launch::PreviewBrowserMode};
        use std::fs;
        let directory = RunDirectory::create().unwrap();
        let project = directory.0.canonicalize().unwrap();
        let source = required_browser_path("COCOS_PLAYBACK_PROJECT");
        let package = project.join("settings/physics-package");
        fs::create_dir_all(&package).unwrap();
        fs::create_dir(project.join("assets")).unwrap();
        for entry in fs::read_dir(source.join("settings/physics-package")).unwrap() {
            let entry = entry.unwrap();
            assert!(entry.file_type().unwrap().is_file());
            fs::copy(entry.path(), package.join(entry.file_name())).unwrap();
        }
        let config = fs::read(source.join("settings/physics-web.json")).unwrap();
        fs::write(project.join("settings/physics-web.json"), &config).unwrap();
        let sentinel = project.join("build/web/previous-output.txt");
        fs::create_dir_all(sentinel.parent().unwrap()).unwrap();
        fs::write(&sentinel, b"previous published output").unwrap();
        let snapshot = BuildSnapshot { audio_mixer:Default::default(), runtime_systems:Default::default(),
            project_name: "PhysicsPlayerExport".into(), scene: authored_fixture::authored_scene().unwrap(),
            scene_url: None, design: (640.,480.), interfaces: Default::default(), implementations: Default::default(),
        };
        let request = TrustedAuthoredPreviewBuild::new(required_browser_path("COCOS_PHYSICS_DEBUG_NODE"),
            required_browser_path("COCOS_PHYSICS_DEBUG_ENGINE_ROOT"), required_browser_path("COCOS_TEST_CHROME"),
            PreviewBrowserMode::Headless).unwrap().with_playback();
        let request = if std::env::var("COCOS_CHROMIUM_NO_SANDBOX").as_deref() == Ok("1") {
            request.with_ci_no_sandbox()
        } else { request };
        let owner = ManagedWorkerGuard(Some(PhysicsDebugWorker::start_build_authored_preview(request, project.clone(), snapshot).unwrap()));
        let worker = owner.0.as_ref().unwrap();
        // The owned stage has a separate bounded compile deadline. Wait
        // for capability publication before starting the existing 15s oracle.
        let startup = Instant::now() + Duration::from_secs(330);
        loop {
            if let Some(frame) = worker.try_snapshot() {
                assert!(!frame.status.terminal(), "Owned playback failed: {:?}", frame.status);
            }
            if worker.try_playback_view().is_some() { break; }
            assert!(Instant::now() < startup, "Owned playback startup deadline");
            thread::sleep(Duration::from_millis(5));
        }
        let proof = worker.try_settings_provenance().expect("Verified owned settings provenance");
        assert_eq!(proof.mode(), AuthoredPreviewMode::Playback);
        assert_eq!(proof.solver_manifest_sha256(), std::env::var("COCOS_BOX2D_WASM_MANIFEST_SHA256").unwrap());
        let staged_settings = proof.physics().clone();
        let await_drift = |expected| {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                if worker.try_settings_drift() == Some(expected) { break; }
                if let Some(frame) = worker.try_snapshot() {
                    assert!(!frame.status.terminal(), "Worker ended during settings comparison");
                }
                assert!(Instant::now() < deadline, "Settings observation deadline: {expected:?}");
                thread::sleep(Duration::from_millis(5));
            }
        };
        await_drift(SettingsDrift::Matching);
        let settings_path = project.join("settings/physics-web.json");
        let mut changed: serde_json::Value = serde_json::from_slice(&config).unwrap();
        changed["capacity"] = serde_json::json!(1);
        fs::write(&settings_path, serde_json::to_vec(&changed).unwrap()).unwrap();
        await_drift(SettingsDrift::Changed);
        assert_eq!(worker.try_settings_provenance().unwrap().as_ref(), proof.as_ref());
        fs::write(&settings_path, b"invalid JSON").unwrap();
        await_drift(SettingsDrift::Unavailable);
        fs::write(&settings_path, &config).unwrap();
        await_drift(SettingsDrift::Matching);
        qualify_playback_worker(owner, true);
        assert_eq!(proof.physics(), &staged_settings);
        assert_eq!(fs::read(&sentinel).unwrap(), b"previous published output");
        assert_eq!(fs::read_dir(sentinel.parent().unwrap()).unwrap().count(), 1);
        assert_eq!(fs::read(project.join("settings/physics-web.json")).unwrap(), config);
    }

    fn qualify_playback_worker(mut owner: ManagedWorkerGuard, cooperative: bool) {
        use crate::application::{physics_debug_playback::{PlaybackSnapshot, PlaybackState},
            physics_debug_session::DebugLineRole};
        let worker = owner.0.as_ref().unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        let check_live = || {
            assert!(Instant::now() < deadline, "Controlled worker qualification deadline");
            if let Some(frame) = worker.try_snapshot() {
                assert!(!frame.status.terminal(), "Controlled worker ended: {:?}", frame.status);
            }
        };
        let await_ack = |sequence: u32, state: PlaybackState| -> PlaybackSnapshot {
            loop {
                check_live();
                if let Some(view) = worker.try_playback_view() {
                    assert!(view.confirmed.acknowledged_sequence <= sequence);
                    if view.confirmed.acknowledged_sequence == sequence {
                        assert_eq!(view.confirmed.state, state);
                        assert_eq!(view.pending, None);
                        return view.confirmed;
                    }
                }
                thread::sleep(Duration::from_millis(5));
            }
        };
        let submit = |command| {
            loop {
                check_live();
                match worker.request_playback(command) {
                    Ok(()) => break,
                    // Lock contention means the command was never queued.
                    // Do not resend anything accepted by the mailbox.
                    Err(PlaybackRequestError::Contended) => thread::sleep(Duration::from_millis(5)),
                    Err(error) => panic!("Controlled command rejected: {error:?}"),
                }
            }
        };
        let next_frame = |after: u32| -> DebugWorkerSnapshot {
            loop {
                check_live();
                if let Some(frame) = worker.try_snapshot() {
                    if let Some(sequence) = frame.sequence {
                        assert_eq!(frame.status, DebugWorkerStatus::Connected);
                        assert!(sequence >= after);
                        if sequence > after { return frame; }
                    }
                }
                thread::sleep(Duration::from_millis(5));
            }
        };
        let dynamic_x = |frame: &DebugWorkerSnapshot| {
            assert!(frame.lines.len() > 22 && frame.lines.len() <= 8192);
            assert_eq!(frame.lines.iter().filter(|line| line.role == DebugLineRole::JointLink).count(), 1);
            let origins: Vec<_> = frame.lines.iter().filter(|line| line.role == DebugLineRole::DynamicOrigin).collect();
            assert_eq!(origins.len(), 2);
            let x = (origins[0].from.x + origins[0].to.x) / 2.;
            assert!(x.is_finite());
            x
        };
        // The geometry and control views are independently latest-only.
        // After an ACK, discard the currently retained geometry and sample
        // strictly newer sequences; a renderer frame is not an ACK.
        let samples_after_ack = |prior: u32| -> (u32, Vec<f64>) {
            let barrier = next_frame(prior);
            let mut sequence = barrier.sequence.unwrap();
            let mut samples = Vec::with_capacity(3);
            for _ in 0..3 {
                let frame = next_frame(sequence);
                sequence = frame.sequence.unwrap();
                samples.push(dynamic_x(&frame));
            }
            (sequence, samples)
        };
        let initial = await_ack(0, PlaybackState::Running);
        assert_eq!(initial.completed_steps, 0); // lower bound, not live telemetry
        let first = next_frame(0);
        let moving = next_frame(first.sequence.unwrap());
        let mut sequence = moving.sequence.unwrap();
        assert!(sequence >= 2);
        dynamic_x(&moving);
        submit(PlaybackCommand::Pause);
        let pause = await_ack(1, PlaybackState::Paused);
        let (last, paused) = samples_after_ack(sequence);
        sequence = last;
        assert!(paused.iter().all(|x| (x-paused[0]).abs() < 1e-6), "Paused geometry moved");
        submit(PlaybackCommand::Step);
        let step = await_ack(2, PlaybackState::Paused);
        assert_eq!(step.completed_steps, pause.completed_steps + 1);
        let (last, stepped) = samples_after_ack(sequence);
        sequence = last;
        assert!(stepped.iter().all(|x| (x-stepped[0]).abs() < 1e-6), "Step did not stay paused");
        assert!((stepped[0]-paused[0]).abs() > 1e-6, "Step did not move geometry");
        submit(PlaybackCommand::Resume);
        let resume = await_ack(3, PlaybackState::Running);
        assert_eq!(resume.completed_steps, step.completed_steps);
        let (last, resumed) = samples_after_ack(sequence);
        assert!(resumed.iter().any(|x| (x-stepped[0]).abs() > 1e-5), "Resume did not move geometry");
        let retained = next_frame(last);
        worker.request_stop();
        assert!(worker.try_playback_view().is_none());
        assert!(worker.try_settings_provenance().is_none());
        assert!(worker.try_settings_drift().is_none());
        assert_eq!(worker.request_playback(PlaybackCommand::Pause), Err(PlaybackRequestError::Unavailable));
        let terminal = wait_for(worker, |s| s.status.terminal());
        assert_eq!(terminal.status, DebugWorkerStatus::Stopped);
        assert!(worker.try_settings_provenance().is_none());
        assert_eq!(terminal.sequence, None);
        assert!(terminal.lines.is_empty());
        assert!(!retained.lines.is_empty());
        assert!(worker.try_playback_view().is_none());
        if cooperative {
            assert_eq!(worker.try_shutdown_outcome(), Some(BrowserDebugShutdownOutcome::CooperativeConfirmed));
        }
        owner.0.take().unwrap().stop_and_join().unwrap();
    }

    /// Actual Rust-exported SceneAsset, Engine compiled ESM + solver WASM,
    /// independent authored snapshot binding, and managed browser transport.
    #[test]
    #[ignore = "requires actual authored native export and compiled Chromium preview"]
    fn actual_authored_trusted_preview_worker_roundtrip() {
        use crate::application::{build::BuildSnapshot, physics_debug_session::DebugLineRole};
        use crate::infrastructure::{physics_debug_authored_binding::AuthoredPreviewBinding,
            physics_debug_preview_launch::PreviewBrowserMode};
        let root = required_browser_path("COCOS_PHYSICS_DEBUG_ENGINE_ROOT");
        let node = required_browser_path("COCOS_PHYSICS_DEBUG_NODE");
        let chrome = required_browser_path("COCOS_TEST_CHROME");
        let output = required_browser_path("COCOS_AUTHORED_DEBUG_PREVIEW");
        let export = required_browser_path("COCOS_PHYSICS_EDITOR_OUTPUT");
        for (path, expected) in [
            ("physics-debug-authored-preview-v1.md", include_str!("../../docs/contracts/physics-debug-authored-preview-v1.md")),
            ("physics-debug-preview-receipt-v1.md", include_str!("../../docs/contracts/physics-debug-preview-receipt-v1.md")),
            ("physics-debug-host-stop-v1.md", include_str!("../../docs/contracts/physics-debug-host-stop-v1.md")),
        ] {
            let actual = std::fs::read_to_string(root.join("docs/contracts").join(path)).unwrap();
            assert_eq!(actual.replace("\r\n", "\n"), expected.replace("\r\n", "\n"), "Contract drift: {path}");
        }
        let snapshot = BuildSnapshot { audio_mixer:Default::default(), runtime_systems:Default::default(),
            project_name: "PhysicsPlayerExport".into(),
            scene: authored_fixture::authored_scene().unwrap(),
            scene_url: None, design: (640., 480.),
            interfaces: Default::default(), implementations: Default::default(),
        };
        let binding = AuthoredPreviewBinding::from_snapshot(&snapshot).unwrap();
        let exported = std::fs::read(export.join("scenes/current.cocos.scene")).unwrap();
        assert_eq!(exported.as_slice(), binding.native_scene(), "Production exporter drift");
        let request = TrustedCompiledPreview::new(node, root, chrome, output, PreviewBrowserMode::Headless).unwrap();
        let request = if std::env::var("COCOS_CHROMIUM_NO_SANDBOX").as_deref() == Ok("1") {
            request.with_ci_no_sandbox()
        } else { request };
        let mut owner = ManagedWorkerGuard(Some(
            PhysicsDebugWorker::start_trusted_authored_preview(request, snapshot)
                .expect("Start actual authored preview worker")));
        let worker = owner.0.as_ref().unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        let mut last_sequence = 0;
        let mut first_x = None;
        let mut retained = None;
        let cleared = loop {
            if let Some(frame) = worker.try_snapshot() {
                assert!(!frame.status.terminal(), "Authored worker ended before clear: {:?}", frame.status);
                if let Some(sequence) = frame.sequence {
                    assert_eq!(frame.status, DebugWorkerStatus::Connected);
                    assert!((1..=3).contains(&sequence) && sequence >= last_sequence);
                    if sequence == 3 {
                        assert!(frame.lines.is_empty());
                        break frame;
                    }
                    if sequence > last_sequence {
                        assert!(frame.lines.len() > 22 && frame.lines.len() <= 8192);
                        assert_eq!(frame.lines.iter().filter(|l| l.role == DebugLineRole::JointLink).count(), 1);
                        let origins: Vec<_> = frame.lines.iter().filter(|l| l.role == DebugLineRole::DynamicOrigin).collect();
                        assert_eq!(origins.len(), 2);
                        assert!(frame.lines.iter().all(|l| [l.from.x, l.from.y, l.to.x, l.to.y].iter().all(|n| n.is_finite())));
                        let x = (origins[0].from.x + origins[0].to.x) / 2.;
                        if sequence == 1 {
                            assert!((x - 64.).abs() < 1., "Expected authored mover position");
                            first_x = Some(x);
                        } else if let Some(before) = first_x {
                            assert!((x - before).abs() > 1e-5, "Expected authored body motion");
                        }
                        last_sequence = sequence;
                        retained = Some(frame);
                    }
                }
            }
            assert!(Instant::now() < deadline, "Authored clear frame deadline");
            thread::sleep(Duration::from_millis(5));
        };
        // Latest-only mailbox may skip either early frame; the independent
        // Node oracle verifies both. Require at least one actual geometry
        // observation here as well, not just an empty frame.
        let retained = retained.expect("No authored geometry observed before clear");
        let count = retained.lines.len();
        assert!(!Arc::ptr_eq(&retained.lines, &cleared.lines));
        worker.request_stop();
        let terminal = wait_for(worker, |s| s.status.terminal());
        assert_eq!(terminal.status, DebugWorkerStatus::Stopped);
        assert_eq!(terminal.sequence, None);
        assert!(terminal.lines.is_empty());
        owner.0.take().unwrap().stop_and_join().expect("Join managed authored worker");
        assert_eq!(retained.lines.len(), count);
    }

    fn assert_compiled_worker_roundtrip(worker: PhysicsDebugWorker) {
        use crate::application::physics_debug_session::DebugLineRole;
        let mut owner = ManagedWorkerGuard(Some(worker));
        let worker = owner.0.as_ref().unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        let mut last_sequence = 0u32;
        let mut initial_y = None;
        let mut retained = None;
        let cleared = loop {
            if let Some(snapshot) = worker.try_snapshot() {
                assert!(!snapshot.status.terminal(),
                    "Compiled worker ended before clear frame: {:?}", snapshot.status);
                if let Some(sequence) = snapshot.sequence {
                    assert_eq!(snapshot.status, DebugWorkerStatus::Connected);
                    assert!((1..=3).contains(&sequence));
                    assert!(sequence >= last_sequence, "Mailbox sequence regressed");
                    if sequence == 3 {
                        assert!(snapshot.lines.is_empty(), "Destroyed scene must clear mailbox");
                        break snapshot;
                    }
                    if sequence > last_sequence {
                        assert_eq!(snapshot.lines.len(), 22);
                        for (role, count) in [(DebugLineRole::ColliderOutline, 16),
                            (DebugLineRole::GeometryAabb, 4), (DebugLineRole::DynamicOrigin, 2)] {
                            assert_eq!(snapshot.lines.iter().filter(|line| line.role == role).count(), count);
                        }
                        let origin = snapshot.lines.iter().find(|line| line.role == DebugLineRole::DynamicOrigin).unwrap();
                        let y = (origin.from.y + origin.to.y) / 2.0;
                        assert!(y.is_finite());
                        if sequence == 1 { initial_y = Some(y); }
                        if sequence == 2 {
                            if let Some(before) = initial_y {
                                assert!(y < before - 1.0, "Native solver must move body");
                            }
                        }
                        retained = Some(snapshot);
                        last_sequence = sequence;
                    }
                }
            }
            assert!(Instant::now() < deadline, "Compiled mailbox clear-frame deadline");
            thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(cleared.sequence, Some(3));
        // Retained views may outlive replacement/stop; the mailbox does
        // not mutate them. The direct receiver gate checks all 3 frames
        // regardless of observer scheduling, including motion.
        if let Some(snapshot) = retained.as_ref() {
            assert_eq!(snapshot.lines.len(), 22);
            assert!(!Arc::ptr_eq(&snapshot.lines, &cleared.lines));
        }
        worker.request_stop();
        let terminal = wait_for(worker, |s| s.status.terminal());
        assert_eq!(terminal.status, DebugWorkerStatus::Stopped);
        assert_eq!(terminal.sequence, None);
        assert!(terminal.lines.is_empty());
        owner.0.take().unwrap().stop_and_join().expect("Join managed compiled worker");
        if let Some(snapshot) = retained {
            assert_eq!(snapshot.lines.len(), 22);
        }
    }

    #[test]
    fn authored_worker_rejects_unsupported_scene_before_host_validation() {
        use crate::infrastructure::{physics_debug_authored_binding::test_snapshot,
            physics_debug_preview_launch::PreviewBrowserMode};
        let mut snapshot = test_snapshot();
        let node = snapshot.scene.nodes().find(|n| n.id != snapshot.scene.root).unwrap().id;
        snapshot.scene.node_mut(node).unwrap().components[0].type_id = "game.Player".into();
        let path = std::env::temp_dir().canonicalize().unwrap();
        let request = TrustedCompiledPreview::new(path.join("missing-node"), path.clone(),
            path.clone(), path, PreviewBrowserMode::Headless).unwrap();
        let worker = PhysicsDebugWorker::start_trusted_authored_preview(request, snapshot).unwrap();
        let terminal = wait_for(&worker, |s| s.status.terminal());
        assert!(matches!(terminal.status, DebugWorkerStatus::Failed(DebugWorkerFailure::AuthoredBinding(
            super::super::physics_debug_authored_binding::AuthoredBindingError::UnsupportedComponent(_)))));
        assert!(terminal.lines.is_empty());
        assert_eq!(terminal.sequence, None);
        worker.stop_and_join().unwrap();
    }

    #[test]
    fn trusted_preview_reports_missing_path_on_worker_and_clears_geometry() {
        use crate::infrastructure::physics_debug_preview_launch::{PreviewBrowserMode, PreviewLaunchPath};
        let directory = crate::infrastructure::host_process::RunDirectory::create().unwrap();
        let root = directory.0.canonicalize().unwrap();
        let request = TrustedCompiledPreview::new(root.join("missing-node"), root.clone(), root.clone(), root,
            PreviewBrowserMode::Headless).unwrap();
        let worker = PhysicsDebugWorker::start_trusted_preview(request).unwrap();
        let terminal = wait_for(&worker, |s| s.status.terminal());
        assert_eq!(terminal.status, DebugWorkerStatus::Failed(DebugWorkerFailure::PreviewLaunch(
            PreviewLaunchError::Io(PreviewLaunchPath::Node, std::io::ErrorKind::NotFound))));
        assert!(terminal.lines.is_empty());
        assert_eq!(terminal.sequence, None);
        worker.stop_and_join().unwrap();
    }

    #[test]
    fn browser_worker_invalid_inventory_and_launch_fail_closed() {
        let directory = crate::infrastructure::host_process::RunDirectory::create().unwrap();
        let worker = PhysicsDebugWorker::start_compiled_browser(Command::new(""), directory.0.clone()).unwrap();
        let terminal = wait_for(&worker, |s| s.status.terminal());
        assert!(matches!(terminal.status, DebugWorkerStatus::Failed(DebugWorkerFailure::BrowserAssets(_))));
        assert!(terminal.lines.is_empty());
        worker.stop_and_join().unwrap();
        let worker = PhysicsDebugWorker::start_browser(Command::new(""), browser_assets()).unwrap();
        let terminal = wait_for(&worker, |s| s.status.terminal());
        assert!(matches!(terminal.status, DebugWorkerStatus::Failed(DebugWorkerFailure::BrowserLaunch(_))));
        assert!(terminal.lines.is_empty());
        worker.stop_and_join().unwrap();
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
