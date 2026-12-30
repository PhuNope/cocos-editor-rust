//! Camera host ownership. The editor selects only contained EditorCamera or SceneCamera with a maintained
//! lease. Fault injection and uncontained modes have no UI or project route.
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

// Only fixed tokens from the private diagnostic file may reach CI logs.
// This is observability, never lifecycle evidence or a trusted receipt.
fn failure_tokens(bytes: &[u8]) -> Option<[&str; 4]> {
    if bytes.len() > 256 { return None; }
    let text = std::str::from_utf8(bytes).ok()?.strip_suffix('\n')?;
    let fields: Vec<_> = text.split(' ').collect();
    let ["v1", phase, pipe, child, cleanup] = fields.as_slice() else { return None; };
    if !matches!(*phase, "stage" | "authored-snapshot" | "chromium-launch" | "create-target"
        | "navigate" | "await-scene" | "director-oracle" | "render-submission-oracle"
        | "live-qualification"
        | "live-debug" | "live-probe" | "live-lease" | "live-input" | "live-stream"
        | "stop-input-release" | "stop-pause-evaluate" | "stop-pause-state" | "stop-pause-probe" | "stop-paused-frame" | "stop-paused-scene"
        | "host-preflight" | "unknown")
        || !matches!(*pipe, "none" | "input-error" | "output-error" | "input-close"
            | "output-close" | "output-eof" | "invalid-chunk" | "message-budget"
            | "invalid-json" | "invalid-message" | "reply-mismatch" | "command-deadline"
            | "write-error" | "explicit-close" | "unknown")
        || !matches!(*child, "not-started" | "live" | "exit-zero" | "exit-nonzero" | "signal" | "unknown")
        || !matches!(*cleanup, "cleanup-failed" | "cleanup-not-failed" | "cleanup-unknown") {
        return None;
    }
    Some([*phase, *pipe, *child, *cleanup])
}

fn report_host_failure(control: &Path) {
    match read_plain(&control.join("qualification-failure.txt"), 256) {
        Ok(bytes) => match failure_tokens(&bytes) {
            Some([phase, pipe, child, cleanup]) =>
                eprintln!("Managed game host failure: phase={phase} cdp={pipe} child={child} cleanup={cleanup}"),
            None => eprintln!("Managed game host failure evidence invalid"),
        },
        Err(_) => eprintln!("Managed game host failure evidence unavailable"),
    }
}

// A scoped process has exactly one child owner. Never duplicate a Child
// handle or transfer the cgroup to the process being supervised.
enum HostProcess {
    Direct(Child),
    #[cfg(target_os = "linux")]
    OuterScope(super::game_linux_scope::LinuxGameScope),
    #[cfg(windows)]
    WindowsJob {
        job: super::game_windows_job::WindowsGameJob,
        stdin: Option<fs::File>,
        temporary: PathBuf,
    },
}

impl HostProcess {
    fn try_wait(&mut self) -> Result<Option<ExitStatus>, String> {
        match self {
            Self::Direct(child) => child.try_wait().map_err(|error| error.to_string()),
            #[cfg(target_os = "linux")]
            Self::OuterScope(scope) => scope.child_mut()?.try_wait().map_err(|error| error.to_string()),
            #[cfg(windows)]
            Self::WindowsJob { job, .. } => job.try_wait(),
        }
    }

    fn take_stdin(&mut self) -> Option<Box<dyn Write + Send>> {
        match self {
            Self::Direct(child) => child.stdin.take().map(|pipe| Box::new(pipe) as _),
            #[cfg(target_os = "linux")]
            Self::OuterScope(scope) => scope.child_mut().ok()?.stdin.take().map(|pipe| Box::new(pipe) as _),
            #[cfg(windows)]
            Self::WindowsJob { stdin, .. } => stdin.take().map(|pipe| Box::new(pipe) as _),
        }
    }

    fn take_stdout(&mut self) -> Option<Box<dyn Read + Send>> {
        match self {
            Self::Direct(child) => child.stdout.take().map(|pipe| Box::new(pipe) as _),
            #[cfg(target_os = "linux")]
            Self::OuterScope(scope) => scope.child_mut().ok()?.stdout.take().map(|pipe| Box::new(pipe) as _),
            #[cfg(windows)]
            Self::WindowsJob { .. } => None,
        }
    }

    fn wait_stop(&mut self) -> Result<ExitStatus, String> {
        match self {
            Self::Direct(child) => wait_controlled(child, None, SHUTDOWN, "Live qualification host"),
            #[cfg(target_os = "linux")]
            Self::OuterScope(scope) => wait_controlled(scope.child_mut()?, None, SHUTDOWN, "Live qualification host"),
            #[cfg(windows)]
            Self::WindowsJob { job, .. } => {
                let start = Instant::now();
                loop {
                    if let Some(status) = job.try_wait()? { return Ok(status); }
                    if start.elapsed() >= SHUTDOWN { return Err("Windows host Stop deadline".into()); }
                    thread::sleep(TICK);
                }
            }
        }
    }

    fn close_scope(&mut self) -> Result<(), String> {
        match self {
            Self::Direct(_) => Ok(()),
            #[cfg(target_os = "linux")]
            Self::OuterScope(scope) => {
                if !scope.is_closed() { scope.close()?; }
                Ok(())
            }
            #[cfg(windows)]
            Self::WindowsJob { job, temporary, .. } => {
                if !job.is_closed() { job.close()?; }
                super::game_windows_job::remove_private_temp(temporary)
            }
        }
    }

    fn check_outer_membership(&self) -> Result<(), String> {
        match self {
            #[cfg(target_os = "linux")]
            Self::OuterScope(scope) if scope.has_additional_members()? => Ok(()),
            #[cfg(windows)]
            Self::WindowsJob { job, .. } if job.active_processes()? >= 2 => Ok(()),
            _ => Err("Outer scope host and browser membership not confirmed".into()),
        }
    }

    fn inject_host_death(&mut self) -> Result<(), String> {
        match self {
            #[cfg(target_os = "linux")]
            Self::OuterScope(scope) => {
                // Child::kill only targets the owned handle; no external PID.
                let child = scope.child_mut()?;
                if child.try_wait().map_err(|error| error.to_string())?.is_some() {
                    return Err("Host exited before death injection".into());
                }
                // Do not reap here: normal worker loop observes the exit,
                // publishes failure, then executes independent cleanup.
                child.kill().map_err(|error| error.to_string())?;
                Ok(())
            }
            #[cfg(windows)]
            Self::WindowsJob { job, .. } => job.inject_host_death(),
            _ => Err("Host death probe requires owned containment".into()),
        }
    }
}

struct Host {
    process: HostProcess,
    stop: PathBuf,
    reader: Option<JoinHandle<()>>,
    diagnostic: Option<JoinHandle<std::io::Result<u64>>>,
    reader_cancel: Arc<AtomicBool>,
}

impl Host {
    fn try_wait(&mut self) -> Result<Option<ExitStatus>, String> { self.process.try_wait() }

    fn live(&mut self) -> Result<(), String> {
        match self.try_wait() {
            Ok(None) => Ok(()),
            _ => Err("Qualification host exited before completion".into()),
        }
    }

    fn join_reader(&mut self) -> Result<(), String> {
        // Bound Join after explicit process cleanup. A leaked writer must
        // not stall the worker forever or be accepted as cleanup proof.
        let start = Instant::now();
        while self.reader.as_ref().is_some_and(|reader| !reader.is_finished())
            || self.diagnostic.as_ref().is_some_and(|reader| !reader.is_finished()) {
            if start.elapsed() >= SHUTDOWN { return Err("Qualification reader Join deadline".into()); }
            thread::sleep(TICK);
        }
        if let Some(reader) = self.reader.take() {
            reader.join().map_err(|_| "Qualification pipe reader panicked")?;
        }
        if let Some(reader) = self.diagnostic.take() {
            reader.join().map_err(|_| "Qualification diagnostic reader panicked")?
                .map_err(|_| "Qualification diagnostic read failed")?;
        }
        Ok(())
    }

    /// Explicit cleanup boundary, including an already-exited child.
    /// A timeout or failed wait is uncertainty even if fallback reaps it.
    fn finish(&mut self) -> Result<ExitStatus, String> {
        let status = (|| {
            match self.try_wait().map_err(|e| e.to_string())? {
                Some(status) => Ok(status),
                None => {
                    if !marker(&self.stop)? {
                        fs::OpenOptions::new().write(true).create_new(true).open(&self.stop)
                            .map_err(|_| "Cannot request qualification stop")?;
                    }
                    // Publish Stop before closing an unsent challenge.
                    drop(self.process.take_stdin());
                    self.process.wait_stop()
                }
            }
        })();
        // Even when Stop or wait failed, the outer owner must attempt
        // independent subtree cleanup. Keep the original wait error.
        let cleanup = self.process.close_scope();
        self.reader_cancel.store(true, Ordering::Release);
        if cleanup.is_err() { eprintln!("Managed game scope cleanup failed"); }
        cleanup?;
        if matches!(self.try_wait(), Ok(Some(_))) {
            drop(self.process.take_stdin());
            self.join_reader().inspect_err(|_| eprintln!("Managed game reader Join failed"))?;
        } else {
            eprintln!("Managed game direct exit unconfirmed");
            return Err("Qualification child not confirmed reaped".into());
        }
        match &status {
            Ok(exit) if !exit.success() => eprintln!("Managed game host exited unsuccessfully: code={:?}", exit.code()),
            Err(_) => eprintln!("Managed game host wait/Stop failed"),
            _ => {}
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
        // Preserve the direct-child fallback even if a malformed Stop
        // marker prevented explicit finish. Scope cleanup is independent.
        if !matches!(self.try_wait(), Ok(Some(_))) {
            let _ = fs::OpenOptions::new().write(true).create_new(true).open(&self.stop);
            drop(self.process.take_stdin());
            let _ = self.process.wait_stop();
        }
        let cleanup = self.process.close_scope();
        self.reader_cancel.store(true, Ordering::Release);
        if cleanup.is_ok() && matches!(self.try_wait(), Ok(Some(_))) {
            let _ = self.join_reader();
        }
    }
}

/// Qualification mode is selected by the caller, never inferred from scene
/// names or supplied by an untrusted host message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CameraQualification {
    EditorCamera,
    MaterialPreview,
    GameDebug,
    SceneCamera,
    Fixture,
    Authored,
    CancellableAuthored,
    PersistentAuthored,
    CrashProbeAuthored,
    ScopedCrashProbeAuthored,
    OuterScopePersistent,
    OuterScopeHostDeath,
    WindowsJobPersistent,
    WindowsJobHostDeath,
}

impl CameraQualification {
    fn editor_stream(self)->bool{matches!(self,Self::EditorCamera|Self::MaterialPreview|Self::SceneCamera|Self::GameDebug)}
    fn persistent(self) -> bool { self == Self::PersistentAuthored || self.crash_probe() || self.outer_scope() || self.windows_job() }
    fn outer_scope(self) -> bool { (self.editor_stream() && cfg!(target_os = "linux")) || matches!(self, Self::OuterScopePersistent | Self::OuterScopeHostDeath) }
    fn windows_job(self) -> bool { (self.editor_stream() && cfg!(windows)) || matches!(self, Self::WindowsJobPersistent | Self::WindowsJobHostDeath) }
    fn host_death_probe(self) -> bool { matches!(self, Self::OuterScopeHostDeath | Self::WindowsJobHostDeath) }
    fn crash_probe(self) -> bool { matches!(self, Self::CrashProbeAuthored | Self::ScopedCrashProbeAuthored) }

    fn check_extension(self, engine: &Path) -> Result<(), String> {
        match self {
            Self::Fixture => Ok(()),
            Self::EditorCamera | Self::MaterialPreview | Self::SceneCamera | Self::GameDebug | Self::Authored | Self::CancellableAuthored | Self::PersistentAuthored | Self::CrashProbeAuthored | Self::ScopedCrashProbeAuthored | Self::OuterScopePersistent | Self::OuterScopeHostDeath | Self::WindowsJobPersistent | Self::WindowsJobHostDeath => {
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
                if self.outer_scope() {
                    if !cfg!(target_os = "linux") { return Err("Outer scope requires Linux".into()); }
                    check_contract(engine, "managed-game-linux-outer-scope-v1.md",
                        include_str!("../../docs/contracts/managed-game-linux-outer-scope-v1.md"))?;
                }
                if self.windows_job() {
                    if !cfg!(windows) { return Err("Windows Job qualification requires Windows".into()); }
                    check_contract(engine, "managed-game-windows-job-v1.md",
                        include_str!("../../docs/contracts/managed-game-windows-job-v1.md"))?;
                    check_contract(engine, "managed-game-windows-job-pipes-v1.md",
                        include_str!("../../docs/contracts/managed-game-windows-job-pipes-v1.md"))?;
                    check_contract(engine, "managed-game-windows-job-readiness-v1.md",
                        include_str!("../../docs/contracts/managed-game-windows-job-readiness-v1.md"))?;
                    if self.host_death_probe() {
                        check_contract(engine, "managed-game-windows-job-host-death-v1.md",
                            include_str!("../../docs/contracts/managed-game-windows-job-host-death-v1.md"))?;
                    }
                }
                Ok(())
            },
        }
    }

    fn configure(self, command: &mut Command) {
        if self != Self::Fixture { command.arg("--generic-camera"); }
        if self == Self::CancellableAuthored || self.persistent() { command.arg("--cancellable"); }
        if self.persistent() { command.arg("--persistent"); }
        if self.editor_stream() {
            command.arg(if self==Self::SceneCamera{
                if cfg!(test){"--scene-camera-ci"}else{"--scene-camera"}
            }else if self==Self::GameDebug{"--game-debug"}
            else if self==Self::MaterialPreview{
                // The detached material preview is read-only. CI still observes
                // actual render submissions, but must not demand input edges.
                if cfg!(test){"--editor-camera-ci"}else{"--editor-camera"}
            }else if cfg!(test){"--editor-input-ci"}else{"--editor-camera"});
        }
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
        if !cfg!(test) && !mode.editor_stream() {
            return Err("Only the contained editor Camera is available".into());
        }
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
        #[allow(unused_mut)]
        let mut diagnostic = None;
        #[cfg(windows)]
        let mut windows_response = None;
        let process = if mode.windows_job() {
            #[cfg(windows)]
            {
                use super::{game_windows_job::{WindowsGameJob, JobPipes},
                    game_windows_readiness_pipe::WindowsReadinessPipe};
                let response = WindowsReadinessPipe::create()?;
                command.arg("--windows-readiness-pipe").arg(response.name());
                let mut job = WindowsGameJob::create()?;
                let temporary = root.join("host-tmp");
                fs::create_dir(&temporary).map_err(|error| error.to_string())?;
                let args: Vec<_> = command.get_args().collect();
                let JobPipes { stdin, stdout, mut stderr } = match job.launch_runtime(node, &args, engine, &temporary) {
                    Ok(pipes) => pipes,
                    Err(message) => {
                        let failure = if job.close().is_ok() { GameFailure::Launch } else { GameFailure::Cleanup };
                        return Err(LaunchError { message, failure });
                    }
                };
                // stdout is not a readiness channel on Windows.
                drop(stdout);
                let pid = match job.child_pid() {
                    Ok(pid) => pid,
                    Err(message) => {
                        let failure = if job.close().is_ok() { GameFailure::Launch } else { GameFailure::Cleanup };
                        return Err(LaunchError { message, failure });
                    }
                };
                windows_response = Some((response, pid));
                // Drain diagnostic bytes without retaining arbitrary output.
                diagnostic = Some(match thread::Builder::new().name("game-qualification-stderr".into())
                    .spawn(move || std::io::copy(&mut stderr, &mut std::io::sink())) {
                    Ok(reader) => reader,
                    Err(_) => {
                        let failure = if job.close().is_ok() { GameFailure::Launch } else { GameFailure::Cleanup };
                        return Err(LaunchError { message: "Cannot start diagnostic reader".into(), failure });
                    }
                });
                HostProcess::WindowsJob { job, stdin: Some(stdin), temporary }
            }
            #[cfg(not(windows))]
            { return Err("Windows Job qualification requires Windows".into()); }
        } else if mode.outer_scope() {
            #[cfg(target_os = "linux")]
            {
                use super::game_linux_scope::LinuxGameScope;
                let mut scope = LinuxGameScope::create()?;
                let args: Vec<_> = command.get_args().collect();
                if let Err(message) = scope.launch_in(node, &args, Some(engine)) {
                    let failure = if scope.close().is_ok() { GameFailure::Launch } else { GameFailure::Cleanup };
                    return Err(LaunchError { message, failure });
                }
                HostProcess::OuterScope(scope)
            }
            #[cfg(not(target_os = "linux"))]
            { return Err("Outer scope requires Linux".into()); }
        } else {
            HostProcess::Direct(command.current_dir(engine).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
                .env_remove("NODE_OPTIONS").env_remove("NODE_PATH")
                .spawn().map_err(|_| "Cannot start trusted qualification host")?)
        };
        let mut host = Host { process, stop: control.join("stop"), reader: None, diagnostic,
            reader_cancel: Arc::new(AtomicBool::new(false)) };
        let (tx, rx) = mpsc::sync_channel(1);
        let reader: Box<dyn FnOnce() -> std::io::Result<Vec<u8>> + Send> = if mode.windows_job() {
            #[cfg(windows)]
            {
                let (pipe, pid) = windows_response.expect("Windows Job response prepared before launch");
                let cancelled = Arc::clone(&host.reader_cancel);
                Box::new(move || pipe.read_response(pid, &cancelled, STARTUP + RESPONSE + SHUTDOWN))
            }
            #[cfg(not(windows))]
            { unreachable!("Windows mode rejected before launch") }
        } else {
            let stdout = match host.process.take_stdout() {
                Some(stdout) => stdout,
                None => return Err(LaunchError::after_spawn(&mut host, "Missing private stdout")),
            };
            Box::new(move || {
                let mut bytes = Vec::with_capacity(FRAME_BYTES + 1);
                stdout.take((FRAME_BYTES + 1) as u64).read_to_end(&mut bytes).map(|_| bytes)
            })
        };
        host.reader = Some(match thread::Builder::new().name("game-qualification-pipe".into()).spawn(move || {
            let _ = tx.send(reader());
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
        self.host.process.take_stdin().ok_or("Missing private stdin")?.write_all(&challenge)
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
        if self.host.try_wait()?.is_none() || self.host.reader.is_some() || self.host.diagnostic.is_some() {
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
    /// Only the test owner can request direct Node death after Running.
    HostDeathOnRequest(Arc<AtomicBool>),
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

fn observed_host_death(control: &Path, status: ExitStatus, requested: bool) -> bool {
    #[cfg(target_os = "linux")]
    let exact_exit = {
        use std::os::unix::process::ExitStatusExt;
        status.signal() == Some(9) && status.code().is_none()
    };
    #[cfg(windows)]
    let exact_exit = status.code() == Some(super::game_windows_job::HOST_DEATH_EXIT as i32);
    #[cfg(not(any(target_os = "linux", windows)))]
    let exact_exit = { let _ = status; false };

    requested && exact_exit
        && ["stop", "crash-observed", "shutdown-confirmed.json", "scope-cleanup-confirmed.json"]
            .iter().all(|name| matches!(fs::symlink_metadata(control.join(name)),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound))
}

pub(super) fn run_worker_host(node: &Path, engine: &Path, artifacts: &VerifiedGameArtifacts,
    context: &mut GameWorkerContext, before_challenge: impl FnOnce(&GameWorkerContext),
    mode: CameraQualification, lease_policy: LeasePolicy) -> Result<GameShutdownOutcome, GameFailure>
{
    if !(mode == CameraQualification::CancellableAuthored || mode.persistent())
        || mode.crash_probe() != matches!(&lease_policy, LeasePolicy::CrashOnRequest(_))
        || mode.host_death_probe() != matches!(&lease_policy, LeasePolicy::HostDeathOnRequest(_))
        || (matches!(mode, CameraQualification::EditorCamera | CameraQualification::MaterialPreview | CameraQualification::SceneCamera | CameraQualification::GameDebug | CameraQualification::WindowsJobPersistent | CameraQualification::OuterScopePersistent)
            && !matches!(&lease_policy, LeasePolicy::Maintain))
    {
        return Err(GameFailure::Protocol);
    }
    let Some(mut host) = QualificationHost::launch(node, engine, artifacts,
        mode, || context.cancelled()).map_err(|error| {
            eprintln!("Managed game qualification launch failed: {:?}", error.failure);
            error.failure
        })?
    else { return Ok(GameShutdownOutcome::CancelledBeforeLaunch); };
    // Keep ownership outside the operation so failures can be published
    // before Drop starts best-effort cleanup.
    let mut scope_binding = None;
    let result = (|| {
        let evidence = host.await_ready(context.session(), artifacts.identity(), || context.cancelled(), || before_challenge(context))
            .map_err(|error| {
                // await_ready returns fixed stage messages, not OS errors,
                // frame content, or the private path. Keep that boundary.
                let reason = match error.as_str() {
                    "Qualification host exited before completion" => "host-exited",
                    "Boot-qualified marker deadline" => "boot-deadline",
                    "Invalid private qualification marker" | "Cannot inspect private qualification marker" => "boot-marker",
                    "Unexpected pre-challenge private response" => "pre-challenge-response",
                    "Cannot create private challenge" | "Cannot encode private challenge" => "challenge-encode",
                    "Missing private stdin" | "Cannot send private challenge" => "challenge-write",
                    "Private readiness response deadline" => "response-deadline",
                    "Cannot read private readiness response" | "Private readiness reader disconnected" => "response-read",
                    "Private readiness rejected" => "response-admission",
                    _ => "unknown",
                };
                eprintln!("Managed game readiness failed: {reason}");
                GameFailure::Protocol
            })?;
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
            if mode.outer_scope() || mode.windows_job() {
                host.host.process.check_outer_membership().map_err(|_| {
                    eprintln!("Managed game runtime membership unconfirmed");
                    GameFailure::Protocol
                })?;
            }
            if mode.editor_stream() && !context.cancelled() {
                let frame = super::game_camera_frame::read(&host.control, context.session())?;
                let mut frame=frame;if mode==CameraQualification::SceneCamera{frame.scene_pose_revision=Some(0);}
                context.publish_frame(frame)?;
            }
            if context.runtime_ready(evidence)? {
                let mut input = super::game_camera_input::InputWriter::default();
                let mut stream = if mode.editor_stream() {
                    Some(if mode==CameraQualification::SceneCamera{
                        super::game_camera_frame::LiveFrames::subscribe_scene(&host.control,context.session())?
                    }else{super::game_camera_frame::LiveFrames::subscribe(&host.control,context.session())?})
                } else { None };
                let mut debug=(mode==CameraQualification::GameDebug).then(super::game_debug_io::DebugIo::new);
                shutdown = binding;
                scope_binding = scoped;
                let mut crash_requested: Option<Instant> = None;
                while !context.cancelled() {
                    match host.host.try_wait() {
                        Ok(None) => {}
                        Ok(Some(status)) if mode.host_death_probe() => {
                            return Err(if observed_host_death(&host.control, status, crash_requested.is_some()) {
                                GameFailure::UnexpectedExit
                            } else { GameFailure::Protocol });
                        }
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
                        Err(_) if mode.crash_probe() || mode.host_death_probe() => return Err(GameFailure::Protocol),
                        _ => return Err(GameFailure::UnexpectedExit),
                    }
                    if !matches!(&lease_policy, LeasePolicy::AbandonAfterFirstPulse) {
                        if let Some(lease) = &mut lease {
                            lease.pulse_if_due(Instant::now()).map_err(|_| GameFailure::Protocol)?;
                        }
                    }
                    if let Some(stream) = &mut stream {
                        if let Some(debug)=&mut debug{debug.pump(&host.control,context)?;}
                        if mode != CameraQualification::MaterialPreview {
                            input.flush(&host.control, context)?;
                        }
                        let paused=debug.is_some()&&context.debug.report().is_some_and(|r|r.paused);
                        if let Some(frame) = stream.poll_idle(&host.control,paused)? {
                            context.publish_frame(frame)?;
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
                    if let LeasePolicy::HostDeathOnRequest(request) = &lease_policy {
                        if crash_requested.is_none() && request.load(Ordering::Acquire) {
                            host.host.process.check_outer_membership().map_err(|_| GameFailure::Protocol)?;
                            host.host.process.inject_host_death().map_err(|_| GameFailure::Protocol)?;
                            crash_requested = Some(Instant::now());
                        }
                        if crash_requested.is_some_and(|start| start.elapsed() >= Duration::from_secs(18)) {
                            return Err(GameFailure::Protocol);
                        }
                    }
                    if stream.is_some() {
                        // UI submissions wake this worker even if they race the park.
                        thread::park_timeout(Duration::from_millis(8));
                    } else {
                        thread::sleep(TICK);
                    }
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
            let final_failure = if mode.host_death_probe() && failure == GameFailure::UnexpectedExit {
                // Only an independently observed requested host death reaches
                // this branch. finish verifies the kernel scope and reader.
                match host.host.finish() {
                    Ok(status) if observed_host_death(&host.control, status, true) => failure,
                    _ => GameFailure::Cleanup,
                }
            } else if mode == CameraQualification::ScopedCrashProbeAuthored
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
            eprintln!("Managed game qualification failure: initial={failure:?} final={final_failure:?}");
            report_host_failure(&host.control);
            if final_failure == GameFailure::Cleanup { return Err(final_failure); }
            notification?;
            Err(final_failure)
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(windows)]
    #[test]
    fn windows_host_death_requires_request_exact_exit_and_absent_shutdown_markers() {
        use std::os::windows::process::ExitStatusExt;
        let run = super::RunDirectory::create().unwrap();
        let status = super::ExitStatus::from_raw(crate::infrastructure::game_windows_job::HOST_DEATH_EXIT);
        assert!(super::observed_host_death(&run.0, status, true));
        assert!(!super::observed_host_death(&run.0, status, false));
        assert!(!super::observed_host_death(&run.0, super::ExitStatus::from_raw(1), true));
        for name in ["stop", "crash-observed", "shutdown-confirmed.json", "scope-cleanup-confirmed.json"] {
            let path = run.0.join(name);
            std::fs::write(&path, []).unwrap();
            assert!(!super::observed_host_death(&run.0, status, true));
            std::fs::remove_file(path).unwrap();
        }
    }

    #[test]
    fn qualification_failure_diagnostics_accept_only_bounded_fixed_tokens() {
        assert_eq!(super::failure_tokens(b"v1 create-target output-eof exit-nonzero cleanup-failed\n"),
            Some(["create-target", "output-eof", "exit-nonzero", "cleanup-failed"]));
        assert_eq!(super::failure_tokens(b"v1 stop-paused-frame none live cleanup-not-failed\n"),
            Some(["stop-paused-frame", "none", "live", "cleanup-not-failed"]));
        for bad in [
            &b"v1 /private/path output-eof live cleanup-failed\n"[..],
            &b"v1 create-target output-eof live cleanup-failed extra\n"[..],
            &b"v1 create-target output-eof live cleanup-failed"[..],
            &b"v1 create-target output-eof live cleanup-failed\nsecret"[..],
            &b"v1 create-target invalid-raw live cleanup-failed\n"[..],
            &[b'x'; 257][..],
        ] { assert!(super::failure_tokens(bad).is_none()); }
    }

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
        Host { process: HostProcess::Direct(child), stop: run.0.join("stop"), reader: Some(reader), diagnostic: None,
            reader_cancel: Arc::new(AtomicBool::new(false)) }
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
            assert!(host.try_wait().unwrap().is_some());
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
    #[cfg(any(windows, target_os = "linux"))]
    fn editor_camera_requires_platform_owner_and_persistent_mode() {
        let mode = CameraQualification::EditorCamera;
        assert_eq!(mode.outer_scope(), cfg!(target_os = "linux"));
        assert_eq!(mode.windows_job(), cfg!(windows));
        assert!(mode.persistent() && !mode.crash_probe() && !mode.host_death_probe());
        let mut command = Command::new("node");
        mode.configure(&mut command);
        assert!(command.get_args().eq(["--generic-camera", "--cancellable", "--persistent",
            "--editor-input-ci"].map(std::ffi::OsStr::new)));
        let scene=CameraQualification::SceneCamera;
        assert!(scene.editor_stream()&&scene.persistent());
        assert_eq!(scene.windows_job(),cfg!(windows));
        assert_eq!(scene.outer_scope(),cfg!(target_os="linux"));
        let mut command=Command::new("node");scene.configure(&mut command);
        assert!(command.get_args().eq(["--generic-camera","--cancellable","--persistent","--scene-camera-ci"].map(std::ffi::OsStr::new)));

    }

    #[test]
    #[cfg(any(windows, target_os = "linux"))]
    fn material_preview_uses_render_oracle_without_input_oracle() {
        let mode = CameraQualification::MaterialPreview;
        assert!(mode.editor_stream() && mode.persistent());
        assert_eq!(mode.windows_job(), cfg!(windows));
        assert_eq!(mode.outer_scope(), cfg!(target_os = "linux"));
        let mut command = Command::new("node");
        mode.configure(&mut command);
        assert!(command.get_args().eq(["--generic-camera", "--cancellable", "--persistent",
            "--editor-camera-ci"].map(std::ffi::OsStr::new)));

        let mut interactive = Command::new("node");
        CameraQualification::EditorCamera.configure(&mut interactive);
        assert!(interactive.get_args().eq(["--generic-camera", "--cancellable", "--persistent",
            "--editor-input-ci"].map(std::ffi::OsStr::new)));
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
        assert!(CameraQualification::OuterScopePersistent.check_extension(engine).is_err());
        assert!(CameraQualification::OuterScopeHostDeath.check_extension(engine).is_err());
        fs::write(engine.join("docs/contracts/managed-game-linux-outer-scope-v1.md"),
            include_str!("../../docs/contracts/managed-game-linux-outer-scope-v1.md")).unwrap();
        assert_eq!(CameraQualification::OuterScopeHostDeath.check_extension(engine).is_ok(), cfg!(target_os = "linux"));
        let mut outer = Command::new("node");
        CameraQualification::OuterScopeHostDeath.configure(&mut outer);
        assert_eq!(outer.get_args().collect::<Vec<_>>(), vec![
            std::ffi::OsStr::new("--generic-camera"), std::ffi::OsStr::new("--cancellable"),
            std::ffi::OsStr::new("--persistent")]);
        let persistent_scope = CameraQualification::OuterScopePersistent;
        assert_eq!(persistent_scope.check_extension(engine).is_ok(), cfg!(target_os = "linux"));
        assert!(persistent_scope.outer_scope() && !persistent_scope.host_death_probe());
        let mut scoped_restart = Command::new("node");
        persistent_scope.configure(&mut scoped_restart);
        assert_eq!(scoped_restart.get_args().collect::<Vec<_>>(), outer.get_args().collect::<Vec<_>>());
        assert!(CameraQualification::WindowsJobPersistent.check_extension(engine).is_err());
        fs::write(engine.join("docs/contracts/managed-game-windows-job-v1.md"),
            include_str!("../../docs/contracts/managed-game-windows-job-v1.md")).unwrap();
        fs::write(engine.join("docs/contracts/managed-game-windows-job-pipes-v1.md"),
            include_str!("../../docs/contracts/managed-game-windows-job-pipes-v1.md")).unwrap();
        assert!(CameraQualification::WindowsJobPersistent.check_extension(engine).is_err());
        fs::write(engine.join("docs/contracts/managed-game-windows-job-readiness-v1.md"),
            include_str!("../../docs/contracts/managed-game-windows-job-readiness-v1.md")).unwrap();
        assert_eq!(CameraQualification::WindowsJobPersistent.check_extension(engine).is_ok(), cfg!(windows));
        let mut windows = Command::new("node");
        CameraQualification::WindowsJobPersistent.configure(&mut windows);
        assert_eq!(windows.get_args().collect::<Vec<_>>(), outer.get_args().collect::<Vec<_>>());
        assert!(CameraQualification::WindowsJobHostDeath.check_extension(engine).is_err());
        fs::write(engine.join("docs/contracts/managed-game-windows-job-host-death-v1.md"),
            include_str!("../../docs/contracts/managed-game-windows-job-host-death-v1.md")).unwrap();
        assert_eq!(CameraQualification::WindowsJobHostDeath.check_extension(engine).is_ok(), cfg!(windows));
        let mut death = Command::new("node");
        CameraQualification::WindowsJobHostDeath.configure(&mut death);
        assert_eq!(death.get_args().collect::<Vec<_>>(), windows.get_args().collect::<Vec<_>>());
    }
}
