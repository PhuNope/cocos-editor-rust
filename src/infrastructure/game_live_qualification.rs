//! Test-only Rust ownership of the bounded Engine Camera qualification host.
//! No production worker, cooperative shutdown outcome, UI or Play routing.
use std::{
    fs, io::{Read, Write}, path::{Path, PathBuf},
    process::{Child, Command, ExitStatus, Stdio}, sync::{mpsc, Arc, atomic::{AtomicBool, Ordering}},
    thread::{self, JoinHandle}, time::{Duration, Instant},
};
use crate::application::managed_game_lifecycle::{
    GameArtifactIdentity, GameFailure, GameRuntimePhase, GameSessionError, GameSessionId,
    GameShutdownOutcome, ManagedGameLifecycle,
};
use super::{
    game_runtime_artifacts::VerifiedGameArtifacts,
    host_process::{RunDirectory, wait_controlled},
    managed_game_readiness::{AdmittedGameReadiness, GameReadinessAdmission},
    managed_game_worker::GameWorkerContext,
    game_persistent_qualification::{LeaseWriter, ShutdownBinding, ScopeCleanupBinding},
    web_compilation::read_plain,
};

const FRAME_BYTES: usize = 172;
const STARTUP: Duration = Duration::from_secs(65);
const RESPONSE: Duration = Duration::from_secs(5);
const SHUTDOWN: Duration = Duration::from_secs(12);
const TICK: Duration = Duration::from_millis(20);

fn check_contract(engine: &Path, name: &str, expected: &str) -> Result<(), String> {
    let bytes = read_plain(&engine.join("docs/contracts").join(name), 16 * 1024)
        .map_err(|_| format!("Missing qualification contract: {name}"))?;
    let text = std::str::from_utf8(&bytes).map_err(|_| "Invalid qualification contract")?;
    if text.replace("\r\n", "\n") != expected.replace("\r\n", "\n") {
        return Err(format!("Qualification contract drift: {name}"));
    }
    Ok(())
}

fn marker(path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(path) {
        Ok(info) if info.file_type().is_file() && info.len() == 0 => Ok(true),
        Ok(_) => Err("Invalid private qualification marker".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err("Cannot inspect private qualification marker".into()),
    }
}

struct Host {
    child: Child,
    stop: PathBuf,
    reader: Option<JoinHandle<()>>,
}

impl Host {
    fn live(&mut self) -> Result<(), String> {
        match self.child.try_wait() {
            Ok(None) => Ok(()),
            _ => Err("Qualification host exited before completion".into()),
        }
    }

    fn join_reader(&mut self) -> Result<(), String> {
        if let Some(reader) = self.reader.take() {
            reader.join().map_err(|_| "Qualification pipe reader panicked")?;
        }
        Ok(())
    }

    /// Explicit cleanup boundary, including an already-exited child.
    /// A timeout or failed wait is uncertainty even if fallback reaps it.
    fn finish(&mut self) -> Result<ExitStatus, String> {
        let status = match self.child.try_wait().map_err(|e| e.to_string())? {
            Some(status) => Ok(status),
            None => {
                if !marker(&self.stop)? {
                    fs::OpenOptions::new().write(true).create_new(true).open(&self.stop)
                        .map_err(|_| "Cannot request qualification stop")?;
                }
                // Publish Stop before closing an unsent challenge.
                drop(self.child.stdin.take());
                wait_controlled(&mut self.child, None, SHUTDOWN, "Live qualification host")
            }
        };
        if matches!(self.child.try_wait(), Ok(Some(_))) {
            drop(self.child.stdin.take());
            self.join_reader()?;
        } else {
            return Err("Qualification child not confirmed reaped".into());
        }
        status
    }

    fn stop_and_join(&mut self) -> Result<(), String> {
        if !self.finish()?.success() { return Err("Qualification host failed to finish".into()); }
        Ok(())
    }

    /// Exit 23 is accepted only for a previously validated lease-loss result.
    /// Any other nonzero/signal/wait/reader error has no cleanup proof.
    fn failure_after_cleanup(&mut self, failure: GameFailure) -> GameFailure {
        match self.finish() {
            Ok(status) if status.success() => failure,
            Ok(status) if status.code() == Some(23) && failure == GameFailure::OwnerLeaseExpired => failure,
            _ => GameFailure::Cleanup,
        }
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        // Best-effort cleanup; publish Stop before closing unsent challenge.
        if !matches!(self.child.try_wait(), Ok(Some(_))) {
            let _ = fs::OpenOptions::new().write(true).create_new(true).open(&self.stop);
            drop(self.child.stdin.take());
            let _ = wait_controlled(&mut self.child, None, SHUTDOWN, "Live qualification cleanup");
        }
        // The trusted host does not pass its stdout pipe to Chromium.
        // No hard OS reap/pipe latency or process-tree guarantee.
        if matches!(self.child.try_wait(), Ok(Some(_))) {
            if let Some(reader) = self.reader.take() { let _ = reader.join(); }
        }
    }
}

/// Qualification mode is selected by the caller, never inferred from scene
/// names or supplied by an untrusted host message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CameraQualification {
    Fixture,
    Authored,
    CancellableAuthored,
    PersistentAuthored,
    CrashProbeAuthored,
    ScopedCrashProbeAuthored,
}

impl CameraQualification {
    fn persistent(self) -> bool { self == Self::PersistentAuthored || self.crash_probe() }
    fn crash_probe(self) -> bool { matches!(self, Self::CrashProbeAuthored | Self::ScopedCrashProbeAuthored) }

    fn check_extension(self, engine: &Path) -> Result<(), String> {
        match self {
            Self::Fixture => Ok(()),
            Self::Authored | Self::CancellableAuthored | Self::PersistentAuthored | Self::CrashProbeAuthored | Self::ScopedCrashProbeAuthored => {
                check_contract(engine, "managed-game-generic-camera-v1.md",
                    include_str!("../../docs/contracts/managed-game-generic-camera-v1.md"))?;
                if self == Self::CancellableAuthored || self.persistent() {
                    check_contract(engine, "managed-game-early-stop-v1.md",
                        include_str!("../../docs/contracts/managed-game-early-stop-v1.md"))?;
                }
                if self.persistent() {
                    check_contract(engine, "managed-game-persistent-host-v1.md",
                        include_str!("../../docs/contracts/managed-game-persistent-host-v1.md"))?;
                }
                if self.crash_probe() {
                    if !cfg!(target_os = "linux") { return Err("Browser crash probe requires Linux".into()); }
                    check_contract(engine, "managed-game-browser-crash-v1.md",
                        include_str!("../../docs/contracts/managed-game-browser-crash-v1.md"))?;
                }
                if self == Self::ScopedCrashProbeAuthored {
                    check_contract(engine, "managed-game-linux-scope-v1.md",
                        include_str!("../../docs/contracts/managed-game-linux-scope-v1.md"))?;
                }
                Ok(())
            },
        }
    }

    fn configure(self, command: &mut Command) {
        if self != Self::Fixture { command.arg("--generic-camera"); }
        if self == Self::CancellableAuthored || self.persistent() { command.arg("--cancellable"); }
        if self.persistent() { command.arg("--persistent"); }
        if self.crash_probe() { command.arg("--crash-probe"); }
        if self == Self::ScopedCrashProbeAuthored { command.arg("--linux-scope"); }
    }
}

/// Distinguish pre-spawn errors from failures after ownership was acquired.
struct LaunchError {
    message: String,
    failure: GameFailure,
}

impl From<String> for LaunchError {
    fn from(message: String) -> Self { Self { message, failure: GameFailure::Launch } }
}

impl From<&str> for LaunchError {
    fn from(message: &str) -> Self { message.to_owned().into() }
}

impl LaunchError {
    fn after_spawn(host: &mut Host, message: &str) -> Self {
        Self { message: message.into(), failure: host.failure_after_cleanup(GameFailure::Launch) }
    }
}

// Host is dropped before the private staging directory. The response
// reader remains capped and never exposes raw challenge bytes to the owner.
struct QualificationHost {
    host: Host,
    control: PathBuf,
    response: mpsc::Receiver<std::io::Result<Vec<u8>>>,
    _run: RunDirectory,
}

impl QualificationHost {
    fn launch(node: &Path, engine: &Path, artifacts: &VerifiedGameArtifacts,
        mode: CameraQualification, cancelled: impl Fn() -> bool) -> Result<Option<Self>, LaunchError>
    {
        if !node.is_absolute() || !node.is_file() || !engine.is_absolute() || !engine.is_dir() {
            return Err("Absolute trusted Node and Engine required".into());
        }
        check_contract(engine, "managed-game-live-qualification-v1.md",
            include_str!("../../docs/contracts/managed-game-live-qualification-v1.md"))?;
        check_contract(engine, "managed-game-private-readiness-v1.md",
            include_str!("../../docs/contracts/managed-game-private-readiness-v1.md"))?;
        mode.check_extension(engine)?;
        let script = engine.join("scripts/managed-game/live-qualification-host.mjs");
        if !script.is_file() { return Err("Missing trusted live qualification host".into()); }

        let run = RunDirectory::create()?;
        let root = run.0.canonicalize().map_err(|e| e.to_string())?;
        let assets = root.join("assets");
        let control = root.join("control");
        fs::create_dir(&assets).map_err(|e| e.to_string())?;
        fs::create_dir(&control).map_err(|e| e.to_string())?;
        for path in artifacts.files() {
            if cancelled() { return Ok(None); }
            let dest = assets.join(path);
            fs::create_dir_all(dest.parent().ok_or("Invalid asset destination")?).map_err(|e| e.to_string())?;
            fs::OpenOptions::new().write(true).create_new(true).open(dest)
                .and_then(|mut file| file.write_all(artifacts.asset(path).expect("verified inventory")))
                .map_err(|e| e.to_string())?;
        }

        let identity = artifacts.identity();
        if cancelled() { return Ok(None); }
        let mut command = Command::new(node);
        command.arg(script).arg(&assets).arg(&control)
            .arg(identity.receipt_sha256()).arg(identity.scene_sha256());
        mode.configure(&mut command);
        let child = command.current_dir(engine).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
            .env_remove("NODE_OPTIONS").env_remove("NODE_PATH")
            .spawn().map_err(|_| "Cannot start trusted qualification host")?;
        let mut host = Host { child, stop: control.join("stop"), reader: None };
        let stdout = match host.child.stdout.take() {
            Some(stdout) => stdout,
            None => return Err(LaunchError::after_spawn(&mut host, "Missing private stdout")),
        };
        let (tx, rx) = mpsc::sync_channel(1);
        host.reader = Some(match thread::Builder::new().name("game-qualification-pipe".into()).spawn(move || {
            let mut bytes = Vec::with_capacity(FRAME_BYTES + 1);
            let result = stdout.take((FRAME_BYTES + 1) as u64).read_to_end(&mut bytes).map(|_| bytes);
            let _ = tx.send(result);
        }) {
            Ok(reader) => reader,
            Err(_) => return Err(LaunchError::after_spawn(&mut host, "Cannot start private response reader")),
        });

        Ok(Some(Self { host, control, response: rx, _run: run }))
    }

    fn await_ready(&mut self, id: GameSessionId, identity: &GameArtifactIdentity,
        cancelled: impl Fn() -> bool, before_challenge: impl FnOnce()) -> Result<Option<AdmittedGameReadiness>, String>
    {
        let start = Instant::now();
        loop {
            if cancelled() { return Ok(None); }
            self.host.live()?;
            if marker(&self.control.join("boot-qualified"))? { break; }
            if start.elapsed() >= STARTUP { return Err("Boot-qualified marker deadline".into()); }
            thread::sleep(TICK);
        }
        match self.response.try_recv() {
            Err(mpsc::TryRecvError::Empty) => {}
            _ => return Err("Unexpected pre-challenge private response".into()),
        }
        before_challenge();
        if cancelled() { return Ok(None); }
        let issued = Instant::now();
        let mut admission = GameReadinessAdmission::new(id, identity.clone(), issued)
            .map_err(|_| "Cannot create private challenge")?;
        let challenge = admission.challenge_frame().map_err(|_| "Cannot encode private challenge")?;
        self.host.child.stdin.take().ok_or("Missing private stdin")?.write_all(&challenge)
            .map_err(|_| "Cannot send private challenge")?;
        let reply = loop {
            if cancelled() { admission.revoke(); return Ok(None); }
            self.host.live()?;
            let remaining = RESPONSE.saturating_sub(issued.elapsed());
            if remaining.is_zero() { return Err("Private readiness response deadline".into()); }
            match self.response.recv_timeout(remaining.min(TICK)) {
                Ok(result) => break result.map_err(|_| "Cannot read private readiness response")?,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err("Private readiness reader disconnected".into()),
            }
        };
        let evidence = admission.admit(&reply, Instant::now()).map_err(|_| "Private readiness rejected")?;
        self.host.live()?;
        if cancelled() { return Ok(None); }
        Ok(Some(evidence))
    }

    fn stop_and_join(&mut self) -> Result<(), String> {
        self.host.stop_and_join()?;
        if self.host.child.try_wait().map_err(|e| e.to_string())?.is_none() || self.host.reader.is_some() {
            return Err("Qualification resources not joined".into());
        }
        Ok(())
    }

}

pub(super) fn qualify_owned_host(node: &Path, engine: &Path, artifacts: &VerifiedGameArtifacts,
    mode: CameraQualification) -> Result<(), String>
{
    let mut owner = ManagedGameLifecycle::default();
    let id = owner.begin().map_err(|_| "Cannot reserve qualification session")?;
    let identity = artifacts.identity();
    owner.stage_verified(id, identity.clone()).map_err(|_| "Cannot bind verified stage")?;
    let mut host = QualificationHost::launch(node, engine, artifacts, mode, || false)
        .map_err(|error| error.message)?
        .ok_or("Unexpected qualification cancellation")?;
    assert_eq!(owner.phase(), Some(GameRuntimePhase::Starting));
    assert!(owner.ready_artifact().is_none());
    let evidence = host.await_ready(id, identity, || false, || {})?.ok_or("Unexpected qualification cancellation")?;
    owner.runtime_ready(evidence.session(), evidence.artifact()).map_err(|_| "Cannot admit qualified session")?;
    assert_eq!(owner.phase(), Some(GameRuntimePhase::Running));
    assert_eq!(owner.ready_artifact(), Some(identity));
    assert_eq!(owner.begin(), Err(GameSessionError::Busy));
    let ready = Instant::now();
    while ready.elapsed() < Duration::from_secs(1) {
        host.host.live()?;
        thread::sleep(TICK);
    }
    assert_eq!(owner.request_stop(id), Ok(true));
    assert_eq!(owner.phase(), Some(GameRuntimePhase::Stopping));
    assert!(owner.ready_artifact().is_none());
    assert_eq!(owner.begin(), Err(GameSessionError::Busy));
    host.stop_and_join()?;
    // Qualification exit is not an Engine cooperative shutdown ACK.
    Ok(())
}

/// Worker-owned qualification only. Early cancellation requires the exact
/// opt-in contract. A nonzero exit or missing join is still a failure.
/// The callback is a test-only rendezvous after real boot and before challenge.
pub(super) enum LeasePolicy {
    Maintain,
    AbandonAfterFirstPulse,
    /// Test owner sets this only after observing Running. Lease stays live.
    CrashOnRequest(Arc<AtomicBool>),
}

/// The marker is evidence of the injected browser exit, never cleanup.
/// A generic exit 1 without the marker cannot pass the crash regression.
fn observed_crash(control: &Path, status: ExitStatus, requested: bool) -> bool {
    requested && status.code() == Some(1)
        && matches!(marker(&control.join("crash-observed")), Ok(true))
        && matches!(marker(&control.join("stop")), Ok(false))
        && matches!(fs::symlink_metadata(control.join("shutdown-confirmed.json")),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound)
}

pub(super) fn run_worker_host(node: &Path, engine: &Path, artifacts: &VerifiedGameArtifacts,
    context: &mut GameWorkerContext, before_challenge: impl FnOnce(&GameWorkerContext),
    mode: CameraQualification, lease_policy: LeasePolicy) -> Result<GameShutdownOutcome, GameFailure>
{
    if !(mode == CameraQualification::CancellableAuthored || mode.persistent())
        || mode.crash_probe() != matches!(&lease_policy, LeasePolicy::CrashOnRequest(_))
    {
        return Err(GameFailure::Protocol);
    }
    let Some(mut host) = QualificationHost::launch(node, engine, artifacts,
        mode, || context.cancelled()).map_err(|error| error.failure)?
    else { return Ok(GameShutdownOutcome::CancelledBeforeLaunch); };
    // Keep ownership outside the operation so failures can be published
    // before Drop starts best-effort cleanup.
    let mut scope_binding = None;
    let result = (|| {
        let evidence = host.await_ready(context.session(), artifacts.identity(), || context.cancelled(), || before_challenge(context))
            .map_err(|_| GameFailure::Protocol)?;
        let mut shutdown = None;
        if let Some(evidence) = evidence {
            let mut lease = if mode.persistent() {
                Some(LeaseWriter::new(&host.control))
            } else { None };
            let binding = lease.as_ref().map(|_| ShutdownBinding::from_admitted(&evidence));
            let scoped = (mode == CameraQualification::ScopedCrashProbeAuthored)
                .then(|| ScopeCleanupBinding::from_admitted(&evidence));
            if let Some(lease) = &mut lease {
                lease.pulse_if_due(Instant::now()).map_err(|_| GameFailure::Protocol)?;
            }
            if context.runtime_ready(evidence)? {
                shutdown = binding;
                scope_binding = scoped;
                let mut crash_requested: Option<Instant> = None;
                while !context.cancelled() {
                    match host.host.child.try_wait() {
                        Ok(None) => {}
                        Ok(Some(status)) if mode.crash_probe() => {
                            return Err(if observed_crash(&host.control, status, crash_requested.is_some()) {
                                GameFailure::UnexpectedExit
                            } else { GameFailure::Protocol });
                        }
                        Ok(Some(status)) if mode == CameraQualification::PersistentAuthored && status.code() == Some(23) => {
                            host.host.join_reader().map_err(|_| GameFailure::Cleanup)?;
                            match fs::symlink_metadata(host.control.join("shutdown-confirmed.json")) {
                                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                                _ => return Err(GameFailure::Protocol),
                            }
                            return Err(GameFailure::OwnerLeaseExpired);
                        }
                        Err(_) if mode.crash_probe() => return Err(GameFailure::Protocol),
                        _ => return Err(GameFailure::UnexpectedExit),
                    }
                    if !matches!(&lease_policy, LeasePolicy::AbandonAfterFirstPulse) {
                        if let Some(lease) = &mut lease {
                            lease.pulse_if_due(Instant::now()).map_err(|_| GameFailure::Protocol)?;
                        }
                    }
                    if let LeasePolicy::CrashOnRequest(request) = &lease_policy {
                        if crash_requested.is_none() && request.load(Ordering::Acquire) {
                            fs::OpenOptions::new().write(true).create_new(true).open(host.control.join("crash"))
                                .map_err(|_| GameFailure::Protocol)?;
                            crash_requested = Some(Instant::now());
                        }
                        if crash_requested.is_some_and(|start| start.elapsed() >= Duration::from_secs(18)) {
                            return Err(GameFailure::Protocol);
                        }
                    }
                    thread::sleep(TICK);
                }
            }
        }
        host.stop_and_join().map_err(|_| GameFailure::Cleanup)?;
        if let Some(binding) = shutdown {
            binding.confirm(&host.control).map_err(|_| GameFailure::Cleanup)?;
            return Ok(GameShutdownOutcome::PauseAndCloseConfirmed);
        }
        Ok(GameShutdownOutcome::ImmediateStopped)
    })();
    match result {
        Ok(outcome) => Ok(outcome),
        Err(failure) => {
            // Notify before cleanup, but always execute cleanup even if
            // event delivery fails. Drop is only a final safety net.
            let notification = context.report_failure(failure);
            let final_failure = if mode == CameraQualification::ScopedCrashProbeAuthored
                && failure == GameFailure::UnexpectedExit {
                // Only this opt-in branch can accept exit 1 with scope proof.
                // The preceding crash observation already required request,
                // exact marker, exit 1 and no Stop or shutdown ACK.
                match (host.host.finish(), scope_binding) {
                    (Ok(status), Some(binding)) if status.code() == Some(1) => {
                        if binding.confirm(&host.control).is_ok() { failure } else { GameFailure::Cleanup }
                    }
                    _ => GameFailure::Cleanup,
                }
            } else { host.host.failure_after_cleanup(failure) };
            if final_failure == GameFailure::Cleanup { return Err(final_failure); }
            notification?;
            Err(final_failure)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Real direct subprocess exit/reap and reader Join; no Engine or browser
    // dependency. The current test executable provides deterministic exits.
    fn exited_test_host(run: &RunDirectory, success: bool, reader_panics: bool) -> Host {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .arg(if success { "--list" } else { "--not-a-valid-test-option" })
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
            .spawn().unwrap();
        assert_eq!(child.wait().unwrap().success(), success);
        let reader = thread::spawn(move || { assert!(!reader_panics, "synthetic reader panic"); });
        Host { child, stop: run.0.join("stop"), reader: Some(reader) }
    }

    #[test]
    fn explicit_failure_cleanup_requires_trusted_exit_and_reader_join() {
        for (success, reader_panics, expected) in [
            (true, false, GameFailure::Protocol),
            (false, false, GameFailure::Cleanup),
            (true, true, GameFailure::Cleanup),
        ] {
            let run = RunDirectory::create().unwrap();
            let mut host = exited_test_host(&run, success, reader_panics);
            assert_eq!(host.failure_after_cleanup(GameFailure::Protocol), expected);
            assert!(host.reader.is_none());
            assert!(host.child.try_wait().unwrap().is_some());
            assert!(!host.stop.exists(), "already-exited child needs no stop marker");
        }
    }

    #[test]
    fn post_spawn_launch_error_cannot_hide_cleanup_uncertainty() {
        for success in [false, true] {
            let run = RunDirectory::create().unwrap();
            let mut host = exited_test_host(&run, success, false);
            let error = LaunchError::after_spawn(&mut host, "reader setup failed");
            assert_eq!(error.failure, if success { GameFailure::Launch } else { GameFailure::Cleanup });
            assert_eq!(error.message, "reader setup failed");
            assert!(host.reader.is_none());
        }
    }

    #[test]
    fn generic_camera_is_explicit_and_requires_exact_extension_contract() {
        let run = RunDirectory::create().unwrap();
        let engine = &run.0;
        let relative = "docs/contracts/managed-game-generic-camera-v1.md";
        let path = engine.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        assert!(CameraQualification::Fixture.check_extension(engine).is_ok());
        assert!(CameraQualification::Authored.check_extension(engine).is_err());
        fs::write(&path, "wrong extension").unwrap();
        assert!(CameraQualification::Authored.check_extension(engine).is_err());
        fs::write(&path, vec![b'a'; 16 * 1024 + 1]).unwrap();
        assert!(CameraQualification::Authored.check_extension(engine).is_err());
        fs::write(&path, include_str!("../../docs/contracts/managed-game-generic-camera-v1.md")).unwrap();
        assert!(CameraQualification::Authored.check_extension(engine).is_ok());
        let mut fixture = Command::new("node");
        CameraQualification::Fixture.configure(&mut fixture);
        assert_eq!(fixture.get_args().count(), 0);
        let mut authored = Command::new("node");
        CameraQualification::Authored.configure(&mut authored);
        assert_eq!(authored.get_args().collect::<Vec<_>>(), vec![std::ffi::OsStr::new("--generic-camera")]);
        assert!(CameraQualification::CancellableAuthored.check_extension(engine).is_err());
        fs::write(engine.join("docs/contracts/managed-game-early-stop-v1.md"),
            include_str!("../../docs/contracts/managed-game-early-stop-v1.md")).unwrap();
        assert!(CameraQualification::CancellableAuthored.check_extension(engine).is_ok());
        let mut cancellable = Command::new("node");
        CameraQualification::CancellableAuthored.configure(&mut cancellable);
        assert_eq!(cancellable.get_args().collect::<Vec<_>>(),
            vec![std::ffi::OsStr::new("--generic-camera"), std::ffi::OsStr::new("--cancellable")]);
        assert!(CameraQualification::PersistentAuthored.check_extension(engine).is_err());
        fs::write(engine.join("docs/contracts/managed-game-persistent-host-v1.md"),
            include_str!("../../docs/contracts/managed-game-persistent-host-v1.md")).unwrap();
        assert!(CameraQualification::PersistentAuthored.check_extension(engine).is_ok());
        let mut persistent = Command::new("node");
        CameraQualification::PersistentAuthored.configure(&mut persistent);
        assert_eq!(persistent.get_args().collect::<Vec<_>>(),
            vec![std::ffi::OsStr::new("--generic-camera"), std::ffi::OsStr::new("--cancellable"),
                std::ffi::OsStr::new("--persistent")]);
        assert!(CameraQualification::CrashProbeAuthored.check_extension(engine).is_err());
        fs::write(engine.join("docs/contracts/managed-game-browser-crash-v1.md"),
            include_str!("../../docs/contracts/managed-game-browser-crash-v1.md")).unwrap();
        assert_eq!(CameraQualification::CrashProbeAuthored.check_extension(engine).is_ok(), cfg!(target_os = "linux"));
        let mut crash = Command::new("node");
        CameraQualification::CrashProbeAuthored.configure(&mut crash);
        assert_eq!(crash.get_args().collect::<Vec<_>>(), vec![
            std::ffi::OsStr::new("--generic-camera"), std::ffi::OsStr::new("--cancellable"),
            std::ffi::OsStr::new("--persistent"), std::ffi::OsStr::new("--crash-probe")]);
        assert!(CameraQualification::ScopedCrashProbeAuthored.check_extension(engine).is_err());
        fs::write(engine.join("docs/contracts/managed-game-linux-scope-v1.md"),
            include_str!("../../docs/contracts/managed-game-linux-scope-v1.md")).unwrap();
        assert_eq!(CameraQualification::ScopedCrashProbeAuthored.check_extension(engine).is_ok(), cfg!(target_os = "linux"));
        let mut scoped = Command::new("node");
        CameraQualification::ScopedCrashProbeAuthored.configure(&mut scoped);
        assert_eq!(scoped.get_args().collect::<Vec<_>>(), vec![
            std::ffi::OsStr::new("--generic-camera"), std::ffi::OsStr::new("--cancellable"),
            std::ffi::OsStr::new("--persistent"), std::ffi::OsStr::new("--crash-probe"),
            std::ffi::OsStr::new("--linux-scope")]);
    }
}
