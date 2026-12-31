//! Same-origin preview foundation. Credentials are transferred only to an
//! explicitly trusted direct browser-host child via private stdin (CDB1).
//! No credential-bearing HTTP route, build asset, URL, argv or environment.
//! The trusted child must inject into its intended isolated page context;
//! no generic browser launch or page injection implementation here.
use std::{fs, net::SocketAddr, process::Command, thread, time::{Duration, Instant}};
use super::host_process::RunDirectory;

use super::{
    physics_debug_http_server::{BrowserDebugHttpServer, BrowserDebugServerError, BrowserDebugPoll},
    physics_debug_launcher::{DebugLaunchCredentials, DebugLaunchError, PrivateDebugChild, BOOTSTRAP_BYTES},
    physics_debug_preview_assets::{PreviewAssetError, PreviewAssets, VerifiedPlaybackAssets},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserDebugLaunchError {
    Assets(PreviewAssetError),
    Launch(DebugLaunchError),
    Server(BrowserDebugServerError),
    StopDirectory,
    CooperativeRequiresPlayback,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserDebugStopError {
    Signal(std::io::ErrorKind),
    Wait(std::io::ErrorKind),
    UnsuccessfulExit,
    UnconfirmedCooperativeExit,
    CooperativeNotEnabled,
    Drain(BrowserDebugServerError),
    Deadline,
}

/// Exit proof describes the trusted direct host only; it is not evidence
/// that every native module or descendant process was disposed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserDebugShutdownOutcome {
    Unmanaged,
    HostExited,
    ImmediateStopped,
    CooperativeConfirmed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StopIntent { None, Immediate, Cooperative }

const CONFIRMED_SHUTDOWN_EXIT: i32 = 10;

fn classify_exit(code: Option<i32>, success: bool, intent: StopIntent)
    -> Result<BrowserDebugShutdownOutcome, BrowserDebugStopError>
{
    use BrowserDebugShutdownOutcome::*;
    match intent {
        StopIntent::Cooperative if code == Some(CONFIRMED_SHUTDOWN_EXIT) => Ok(CooperativeConfirmed),
        StopIntent::Cooperative => Err(BrowserDebugStopError::UnconfirmedCooperativeExit),
        StopIntent::Immediate if success => Ok(ImmediateStopped),
        StopIntent::None if success => Ok(HostExited),
        _ => Err(BrowserDebugStopError::UnsuccessfulExit),
    }
}

const GRACEFUL_STOP_TIMEOUT: Duration = Duration::from_secs(6);

pub struct PreparedBrowserDebugLaunch {
    server: BrowserDebugHttpServer,
    bootstrap: [u8; BOOTSTRAP_BYTES],
    verified_playback: bool,
}

impl PreparedBrowserDebugLaunch {
    pub fn prepare(assets: PreviewAssets) -> Result<Self, BrowserDebugLaunchError> {
        Self::prepare_inner(assets, false)
    }

    pub(super) fn prepare_verified_playback(verified: VerifiedPlaybackAssets) -> Result<Self, BrowserDebugLaunchError> {
        Self::prepare_inner(verified.into_assets(), true)
    }

    fn prepare_inner(assets: PreviewAssets, playback: bool) -> Result<Self, BrowserDebugLaunchError> {
        assets.require_page().map_err(BrowserDebugLaunchError::Assets)?;
        let credentials = DebugLaunchCredentials::generate().map_err(BrowserDebugLaunchError::Launch)?;
        let server = if playback {
            BrowserDebugHttpServer::bind_with_playback(&credentials.session, credentials.token(), assets)
        } else {
            BrowserDebugHttpServer::bind_with_assets(&credentials.session, credentials.token(), assets)
        }.map_err(BrowserDebugLaunchError::Server)?;
        let bootstrap = credentials.bootstrap(server.address().port());
        Ok(Self { server, bootstrap, verified_playback: playback })
    }

    /// Call promptly and off the UI thread; initial receiver expiry starts
    /// at prepare. Executable/arguments must be trusted, never peer supplied.
    pub fn launch(mut self, command: &mut Command) -> Result<LaunchedBrowserDebugHost, BrowserDebugLaunchError> {
        let child = self.launch_child(command)?;
        Ok(LaunchedBrowserDebugHost { server: self.server, child, stop_directory: None,
            cooperative: false, stop_attempted: false })
    }

    /// Opt-in contract for a trusted host that accepts a final stop-marker
    /// path argument. The path contains no secret; the child watches for
    /// creation and performs its own graceful shutdown. This is not an
    /// authentication boundary against another local process.
    pub fn launch_with_stop_marker(self, command: &mut Command)
        -> Result<LaunchedBrowserDebugHost, BrowserDebugLaunchError>
    {
        self.launch_managed(command, false)
    }

    /// Explicit cooperative transport; only the independently verified
    /// controlled preview can opt in. No promotion from raw assets.
    pub(super) fn launch_with_shutdown_marker(self, command: &mut Command)
        -> Result<LaunchedBrowserDebugHost, BrowserDebugLaunchError>
    {
        if !self.verified_playback {
            return Err(BrowserDebugLaunchError::CooperativeRequiresPlayback);
        }
        self.launch_managed(command, true)
    }

    fn launch_managed(mut self, command: &mut Command, cooperative: bool)
        -> Result<LaunchedBrowserDebugHost, BrowserDebugLaunchError>
    {
        let directory = RunDirectory::create().map_err(|_| BrowserDebugLaunchError::StopDirectory)?;
        let directory_path = directory.0.canonicalize().map_err(|_| BrowserDebugLaunchError::StopDirectory)?;
        command.arg(directory_path.join(if cooperative { "shutdown" } else { "stop" }));
        let child = self.launch_child(command)?;
        Ok(LaunchedBrowserDebugHost { server: self.server, child, stop_directory: Some(directory),
            cooperative, stop_attempted: false })
    }

    // Keep failure cleanup explicit and testable while the server is still
    // owned. Public launch consumes self; a failed session cannot be reused.
    fn launch_child(&mut self, command: &mut Command) -> Result<PrivateDebugChild, BrowserDebugLaunchError> {
        PrivateDebugChild::launch(command, &self.bootstrap).map_err(|error| {
            self.server.close();
            BrowserDebugLaunchError::Launch(error)
        })
    }
}

/// Owns both listener/session and direct trusted host. Stop closes the
/// server before terminating/reaping the child. Caller polls on a worker.
pub struct LaunchedBrowserDebugHost {
    server: BrowserDebugHttpServer,
    child: PrivateDebugChild,
    // Drop after the child, so the marker survives fallback direct-child reap.
    stop_directory: Option<RunDirectory>,
    cooperative: bool,
    stop_attempted: bool,
}

impl LaunchedBrowserDebugHost {
    pub fn address(&self) -> SocketAddr { self.server.address() }

    pub fn server(&mut self) -> &mut BrowserDebugHttpServer { &mut self.server }

    pub fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        self.child.try_wait()
    }

    /// Consume on the worker thread. Close admission first, signal a
    /// cooperating host, then wait for its exit. RAII reaps the direct
    /// child on any failure; a successful exit is not process-tree proof.
    pub fn shutdown(mut self) -> Result<BrowserDebugShutdownOutcome, BrowserDebugStopError> {
        self.server.close();
        self.immediate_stop()
    }

    /// Cooperative stop: caller must revoke command submission and frame
    /// publication before consuming the host, and must not have a queued
    /// new command. Keep HTTP alive briefly for an already-started exchange.
    /// On failure Drop sends only the sibling immediate marker, never a
    /// second cooperative request; direct-child RAII remains the last resort.
    pub(super) fn shutdown_cooperatively(mut self)
        -> Result<BrowserDebugShutdownOutcome, BrowserDebugStopError>
    {
        let result = self.wait_for_cooperative_shutdown();
        self.server.close();
        if result == Ok(BrowserDebugShutdownOutcome::CooperativeConfirmed) {
            self.stop_attempted = true;
        }
        result
    }

    fn wait_for_cooperative_shutdown(&mut self)
        -> Result<BrowserDebugShutdownOutcome, BrowserDebugStopError>
    {
        if !self.cooperative { return Err(BrowserDebugStopError::CooperativeNotEnabled); }
        let marker = self.stop_directory.as_ref()
            .ok_or(BrowserDebugStopError::CooperativeNotEnabled)?.0.join("shutdown");
        // Even an exit 10 observed before our request is not confirmation.
        if self.child.try_wait().map_err(|e| BrowserDebugStopError::Wait(e.kind()))?.is_some() {
            return Err(BrowserDebugStopError::UnconfirmedCooperativeExit);
        }
        fs::write(marker, []).map_err(|e| BrowserDebugStopError::Signal(e.kind()))?;
        let deadline = Instant::now() + GRACEFUL_STOP_TIMEOUT;
        let mut receiver_finished = false;
        loop {
            if Instant::now() >= deadline { return Err(BrowserDebugStopError::Deadline); }
            if let Some(status) = self.child.try_wait().map_err(|e| BrowserDebugStopError::Wait(e.kind()))? {
                return classify_exit(status.code(), status.success(), StopIntent::Cooperative);
            }
            if !receiver_finished {
                let poll = self.server.poll_once(&|| Instant::now() >= deadline);
                match poll {
                    Ok(BrowserDebugPoll::Finished(_)) => receiver_finished = true,
                    Ok(_) => {}
                    Err(_) if Instant::now() >= deadline => return Err(BrowserDebugStopError::Deadline),
                    Err(error) => return Err(BrowserDebugStopError::Drain(error)),
                }
            }
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn immediate_stop(&mut self) -> Result<BrowserDebugShutdownOutcome, BrowserDebugStopError> {
        let Some(directory) = &self.stop_directory else { return Ok(BrowserDebugShutdownOutcome::Unmanaged); };
        // Mark before signaling, so unwinding cannot send the same intent
        // twice. Retain the directory until direct-child fallback completes.
        let marker = directory.0.join("stop");
        self.stop_attempted = true;
        self.wait_for_stop(&marker)
    }

    fn wait_for_stop(&mut self, marker: &std::path::Path)
        -> Result<BrowserDebugShutdownOutcome, BrowserDebugStopError>
    {
        if let Some(status) = self.child.try_wait().map_err(|e| BrowserDebugStopError::Wait(e.kind()))? {
            return classify_exit(status.code(), status.success(), StopIntent::None);
        }
        fs::write(marker, []).map_err(|e| BrowserDebugStopError::Signal(e.kind()))?;
        let deadline = Instant::now() + GRACEFUL_STOP_TIMEOUT;
        loop {
            if let Some(status) = self.child.try_wait().map_err(|e| BrowserDebugStopError::Wait(e.kind()))? {
                return classify_exit(status.code(), status.success(), StopIntent::Immediate);
            }
            if Instant::now() >= deadline { return Err(BrowserDebugStopError::Deadline); }
            thread::sleep(Duration::from_millis(25));
        }
    }
}

impl Drop for LaunchedBrowserDebugHost {
    fn drop(&mut self) {
        self.server.close();
        if !self.stop_attempted { let _ = self.immediate_stop(); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::{
        physics_debug_http::BrowserDebugStatus,
        physics_debug_http_server::BrowserDebugPoll,
        physics_debug_preview_assets::PreviewAssetKind,
    };
    use std::{io::{Read, Write}, net::TcpStream, thread, time::{Duration, Instant}};
    use serde_json::Value;

    // Test-only graceful stop, including assertion failures. The marker
    // contains no credential and is never served as an HTTP asset.
    struct StopGuard<'a> {
        host: &'a mut LaunchedBrowserDebugHost,
        marker: &'a std::path::Path,
    }
    impl Drop for StopGuard<'_> {
        fn drop(&mut self) {
            self.host.server().close();
            let _ = std::fs::write(self.marker, []);
            let deadline = Instant::now() + Duration::from_secs(6);
            while Instant::now() < deadline {
                match self.host.try_wait() {
                    Ok(Some(_)) | Err(_) => return,
                    Ok(None) => thread::sleep(Duration::from_millis(25)),
                }
            }
            // Outer RAII still owns the direct child on timeout.
        }
    }

    mod authored_fixture {
        use crate::domain::{Scene, Component, ComponentId, NodeId, Value, Vec2, Vec3};
        include!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/physics/authored_scene.rs"));
    }

    /// Direct Rust adapter + actual Engine/Chromium solver. This test does
    /// not expose a command mailbox or bypass the disabled production mode.
    #[test]
    #[ignore = "requires receipted controlled preview, real solver and Chromium"]
    fn actual_verified_playback_chromium_roundtrip() {
        qualify_verified_playback(false);
    }

    #[test]
    #[ignore = "requires pinned cooperative Engine CLI, controlled preview, real solver and Chromium"]
    fn actual_verified_playback_cooperative_shutdown() {
        qualify_verified_playback(true);
    }

    fn qualify_verified_playback(cooperative: bool) {
        use crate::application::{build::{BuildControl, BuildSnapshot}, physics_debug_playback::{PlaybackCommand, PlaybackState},
            physics_debug_session::DebugLineRole};
        use crate::infrastructure::{build::stage_authored_preview_solver,
            physics_debug_authored_binding::AuthoredPreviewBinding,
            physics_debug_preview_launch::{PreviewBrowserMode, TrustedCompiledPreview}};
        let path = |key: &str| {
            let path = std::path::PathBuf::from(std::env::var_os(key).expect("Missing playback qualification input"));
            assert!(path.is_absolute());
            path
        };
        let snapshot = BuildSnapshot { audio_mixer:Default::default(), runtime_systems:Default::default(),
            project_name: "PhysicsPlayerExport".into(), scene: authored_fixture::authored_scene().unwrap(),
            scene_url: None, design: (640.,480.), interfaces: Default::default(), implementations: Default::default(),
        };
        let binding = AuthoredPreviewBinding::from_snapshot(&snapshot).unwrap();
        let output = path("COCOS_PLAYBACK_DEBUG_PREVIEW");
        let project = path("COCOS_PLAYBACK_PROJECT");
        let stage = RunDirectory::create().unwrap();
        let (digest, expected) = stage_authored_preview_solver(&project, &stage.0, &BuildControl::default()).unwrap();
        assert_eq!(digest, std::env::var("COCOS_BOX2D_WASM_MANIFEST_SHA256").unwrap());
        let verified = PreviewAssets::from_verified_playback(&output, &binding, &expected, &digest).unwrap();
        let root = path("COCOS_PHYSICS_DEBUG_ENGINE_ROOT");
        if cooperative {
            let contract = fs::read_to_string(root.join("docs/contracts/physics-debug-preview-shutdown-v1.md")).unwrap();
            assert_eq!(contract.replace("\r\n", "\n"),
                include_str!("../../docs/contracts/physics-debug-preview-shutdown-v1.md").replace("\r\n", "\n"),
                "Cross-repository cooperative shutdown contract drift");
        }
        let request = TrustedCompiledPreview::new(path("COCOS_PHYSICS_DEBUG_NODE"), root,
            path("COCOS_TEST_CHROME"), output, PreviewBrowserMode::Headless).unwrap();
        let request = if std::env::var("COCOS_CHROMIUM_NO_SANDBOX").as_deref() == Ok("1") {
            request.with_ci_no_sandbox()
        } else { request };
        let (mut command, _) = request.into_command().unwrap();
        let prepared = PreparedBrowserDebugLaunch::prepare_verified_playback(verified).unwrap();
        let mut host = if cooperative { prepared.launch_with_shutdown_marker(&mut command) }
            else { prepared.launch_with_stop_marker(&mut command) }.unwrap();
        let deadline = Instant::now() + Duration::from_secs(15);
        let mut phase = 0;
        let mut pause_steps = 0;
        let mut paused = Vec::new();
        let mut stepped = Vec::new();
        let mut resumed = Vec::new();
        let mut last_sequence = 0;
        loop {
            assert!(Instant::now() < deadline, "Playback phase {phase} deadline; frame {last_sequence}");
            assert!(host.try_wait().unwrap().is_none(), "Playback host exited at phase {phase}");
            match host.server().poll_once(&|| false).unwrap() {
                BrowserDebugPoll::Finished(status) => panic!("Playback session ended: {status:?}, phase {phase}"),
                BrowserDebugPoll::PlaybackResponded(code) => assert!([200,204].contains(&code), "Control response {code}"),
                BrowserDebugPoll::ResponseLost => panic!("Playback response lost"),
                BrowserDebugPoll::Responded(204) => {
                    let session = host.server().session();
                    let sequence = session.sequence().unwrap();
                    assert_eq!(sequence, last_sequence + 1);
                    last_sequence = sequence;
                    let lines = session.lines();
                    assert!(lines.len() > 22 && lines.len() <= 8192);
                    assert_eq!(lines.iter().filter(|line| line.role == DebugLineRole::JointLink).count(), 1);
                    let origins: Vec<_> = lines.iter().filter(|line| line.role == DebugLineRole::DynamicOrigin).collect();
                    assert_eq!(origins.len(), 2);
                    let x = (origins[0].from.x + origins[0].to.x) / 2.;
                    assert!(x.is_finite());
                    match phase {
                        0 if sequence >= 2 => {
                            assert_eq!(host.server().enqueue_playback(PlaybackCommand::Pause), Ok(1));
                            phase = 1;
                        }
                        2 => paused.push(x),
                        4 => stepped.push(x),
                        6 => resumed.push(x),
                        _ => {}
                    }
                }
                _ => {}
            }
            if let Some(confirmed) = host.server().playback_snapshot() {
                match phase {
                    1 if confirmed.acknowledged_sequence == 1 => {
                        assert_eq!(confirmed.state, PlaybackState::Paused);
                        pause_steps = confirmed.completed_steps;
                        phase = 2;
                    }
                    2 if paused.len() >= 3 => {
                        assert!(paused.iter().all(|x| (x-paused[0]).abs() < 1e-6));
                        assert_eq!(host.server().enqueue_playback(PlaybackCommand::Step), Ok(2));
                        phase = 3;
                    }
                    3 if confirmed.acknowledged_sequence == 2 => {
                        assert_eq!(confirmed.state, PlaybackState::Paused);
                        assert_eq!(confirmed.completed_steps, pause_steps + 1);
                        phase = 4;
                    }
                    4 if stepped.len() >= 3 => {
                        assert!(stepped.iter().all(|x| (x-stepped[0]).abs() < 1e-6));
                        assert!((stepped[0]-paused[0]).abs() > 1e-6);
                        assert_eq!(host.server().enqueue_playback(PlaybackCommand::Resume), Ok(3));
                        phase = 5;
                    }
                    5 if confirmed.acknowledged_sequence == 3 => {
                        assert_eq!(confirmed.state, PlaybackState::Running);
                        assert_eq!(confirmed.completed_steps, pause_steps + 1);
                        phase = 6;
                    }
                    6 if resumed.len() >= 3 => {
                        assert!(resumed.iter().any(|x| (x-stepped[0]).abs() > 1e-5));
                        break;
                    }
                    _ => {}
                }
            }
            thread::sleep(Duration::from_millis(5));
        }
        if cooperative {
            // All three commands are confirmed; no new commands or frames
            // escape the consumed host during the bounded drain.
            assert_eq!(host.shutdown_cooperatively(), Ok(BrowserDebugShutdownOutcome::CooperativeConfirmed));
        } else {
            host.server().close();
            assert!(host.server().playback_snapshot().is_none());
            assert!(host.server().session().lines().is_empty());
            host.shutdown().unwrap();
        }
    }

    const PAGE: &[u8] = b"<!doctype html><title>Trusted debug probe</title><script type=\"module\" src=\"/runtime.mjs\"></script>";
    const SCRIPT: &[u8] = b"export const probe = true;";

    fn assets() -> PreviewAssets {
        let mut assets = PreviewAssets::default();
        assets.insert("/", PreviewAssetKind::Html, PAGE.to_vec()).unwrap();
        assets.insert("/runtime.mjs", PreviewAssetKind::JavaScript, SCRIPT.to_vec()).unwrap();
        assets
    }

    fn get(server: &mut BrowserDebugHttpServer, target: &str, extra: &str, status: u16) -> String {
        let address = server.address();
        let mut stream = TcpStream::connect(address).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        write!(stream, "GET {target} HTTP/1.1\r\nHost: {address}\r\n{extra}\r\n").unwrap();
        assert_eq!(server.poll_once(&|| false).unwrap(), BrowserDebugPoll::Responded(status));
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(response.starts_with(&format!("HTTP/1.1 {status} ")));
        response
    }

    #[test]
    fn assets_and_credentials_are_separate_and_exact_origin_is_required() {
        let mut prepared = PreparedBrowserDebugLaunch::prepare(assets()).unwrap();
        let second = PreparedBrowserDebugLaunch::prepare(assets()).unwrap();
        assert_ne!(&prepared.bootstrap[6..22], &second.bootstrap[6..22]);
        assert_ne!(&prepared.bootstrap[22..], &second.bootstrap[22..]);
        let secret = prepared.bootstrap[22..].iter().map(|byte| format!("{byte:02x}")).collect::<String>();
        let response = get(&mut prepared.server, "/", "Sec-Fetch-Site: none\r\n", 200);
        assert!(response.ends_with(std::str::from_utf8(PAGE).unwrap()));
        assert!(response.contains("Referrer-Policy: no-referrer\r\n"));
        assert!(!response.contains(&secret));
        let response = get(&mut prepared.server, "/runtime.mjs", "Sec-Fetch-Site: same-origin\r\n", 200);
        assert!(response.ends_with(std::str::from_utf8(SCRIPT).unwrap()));
        assert!(!response.contains(&secret));
        for target in ["/__cocos_debug/bootstrap", "/runtime.mjs?x=1", "/../runtime.mjs"] {
            get(&mut prepared.server, target, "", 404);
        }
        get(&mut prepared.server, "/", "Sec-Fetch-Site: cross-site\r\n", 403);
        get(&mut prepared.server, "/", "Origin: http://example.invalid\r\n", 403);
        assert_eq!(prepared.server.status(), BrowserDebugStatus::AwaitingFrame);
    }

    #[test]
    #[ignore = "private stdin subprocess used only by actual_browser_host_launch"]
    fn browser_host_probe() {
        if std::env::var_os("COCOS_BROWSER_DEBUG_TEST").is_none() { return; }
        let mut bootstrap = [0u8; BOOTSTRAP_BYTES];
        let mut stdin = std::io::stdin().lock();
        stdin.read_exact(&mut bootstrap).unwrap();
        assert_eq!(stdin.read(&mut [0; 1]).unwrap(), 0);
        assert_eq!(&bootstrap[..4], b"CDB1");
        let port = u16::from_be_bytes(bootstrap[4..6].try_into().unwrap());
        let address = format!("127.0.0.1:{port}");
        let session = bootstrap[6..22].iter().map(|b| format!("{b:02x}")).collect::<String>();
        let token = bootstrap[22..].iter().map(|b| format!("{b:02x}")).collect::<String>();
        let mut stream = TcpStream::connect(&address).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        write!(stream, "GET / HTTP/1.1\r\nHost: {address}\r\n\r\n").unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 200 "));
        assert!(response.ends_with(std::str::from_utf8(PAGE).unwrap()));
        assert!(!response.contains(&token) && !response.contains(&session));

        let mut packet: Value = serde_json::from_str(include_str!("../../docs/contracts/physics-debug-2d-v1.json")).unwrap();
        packet["session"] = Value::String(session);
        let bytes = serde_json::to_vec(&packet).unwrap();
        let mut stream = TcpStream::connect(&address).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        write!(stream, "POST /__cocos_debug/physics-2d/v1/frame HTTP/1.1\r\nHost: {address}\r\nOrigin: http://{address}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n", bytes.len()).unwrap();
        stream.write_all(&bytes).unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 204 "));
    }

    #[test]
    fn actual_browser_host_launch_uses_private_pipe_and_same_origin_server() {
        let prepared = PreparedBrowserDebugLaunch::prepare(assets()).unwrap();
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.args(["--exact", "infrastructure::physics_debug_browser_launcher::tests::browser_host_probe", "--ignored"])
            .env("COCOS_BROWSER_DEBUG_TEST", "1");
        let mut host = prepared.launch(&mut command).unwrap();
        let deadline = Instant::now() + Duration::from_secs(8);
        let mut accepted = false;
        loop {
            let outcome = host.server().poll_once(&|| false).unwrap();
            if outcome == BrowserDebugPoll::Responded(204) {
                assert_eq!(host.server().session().sequence(), Some(1));
                assert_eq!(host.server().session().lines().len(), 3);
                accepted = true;
            }
            if let Some(status) = host.try_wait().unwrap() {
                assert!(status.success());
                break;
            }
            assert!(Instant::now() < deadline, "Trusted host probe deadline");
            thread::sleep(Duration::from_millis(5));
        }
        assert!(accepted);
        host.server().close();
        assert!(host.server().session().lines().is_empty());
    }

    /// Independent, credential-free browser asset smoke test. Distinguish
    /// HTTP/module delivery from private-pipe injection and physics transport.
    #[test]
    #[ignore = "requires explicit Chromium executable; run by Linux Verify"]
    fn actual_chromium_preview_assets() {
        use crate::infrastructure::host_process::RunDirectory;
        use std::{fs::{self, File}, path::PathBuf, process::{Child, Stdio}};
        let chrome = PathBuf::from(std::env::var_os("COCOS_TEST_CHROME")
            .expect("Missing explicit Chromium executable"));
        assert!(chrome.is_absolute() && chrome.is_file());
        let node = PathBuf::from(std::env::var_os("COCOS_PHYSICS_DEBUG_NODE").expect("Missing explicit Node executable"));
        let engine = PathBuf::from(std::env::var_os("COCOS_PHYSICS_DEBUG_ENGINE_ROOT").expect("Missing pinned Engine root"));
        let probe = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/physics/chromium-asset-probe.cjs");
        assert!(node.is_absolute() && node.is_file() && engine.is_absolute() && engine.is_dir() && probe.is_file());

        let directory = RunDirectory::create().expect("Create isolated asset probe directory");
        let staged = directory.0.join("staged");
        fs::create_dir(&staged).unwrap();
        fs::write(staged.join("index.html"),
            b"<!doctype html><meta name=\"referrer\" content=\"no-referrer\"><script type=\"module\" src=\"/runtime.mjs\"></script><body>pending</body>").unwrap();
        fs::write(staged.join("runtime.mjs"),
            b"import {marker} from '/dependency.mjs'; document.body.textContent = marker;").unwrap();
        fs::write(staged.join("dependency.mjs"),
            b"export const marker = 'COCOS_PREVIEW_MODULE_READY';").unwrap();
        let assets = PreviewAssets::from_staged_directory(&staged, &["index.html", "runtime.mjs", "dependency.mjs"]).unwrap();
        // Delivery must use the immutable snapshot, not live filesystem reads.
        fs::remove_dir_all(staged).unwrap();
        let mut server = BrowserDebugHttpServer::bind_with_assets(
            "0123456789abcdef0123456789abcdef", [0x5a; 32], assets).unwrap();
        let output_path = directory.0.join("dom.html");
        let output = File::create(&output_path).unwrap();
        let stderr_path = directory.0.join("chrome.stderr");
        let stderr = File::create(&stderr_path).unwrap();
        // Only the credential-free asset probe records Chromium diagnostics.
        // Never enable this on credential-bearing private-pipe sessions.
        let diagnostics = || crate::infrastructure::host_process::diagnostics(&stderr_path);
        let profile = directory.0.join("profile");
        let mut command = Command::new(node);
        command.arg(probe).arg(engine).arg(chrome).arg(profile)
            .arg(format!("http://{}/", server.address()))
            .stdin(Stdio::null()).stdout(Stdio::from(output)).stderr(Stdio::from(stderr));
        // Credential-free fixture owns an actual Chromium child through CDP.
        // No debug bootstrap or physics frame is sent.
        struct ChildGuard(Child);
        impl Drop for ChildGuard {
            fn drop(&mut self) {
                if !matches!(self.0.try_wait(), Ok(Some(_))) {
                    let _ = self.0.kill();
                    let _ = self.0.wait();
                }
            }
        }
        let mut child = ChildGuard(command.spawn().expect("Launch Chromium asset probe"));
        let deadline = Instant::now() + Duration::from_secs(8);
        // Allow cleanup after the existing readiness deadline, not more
        // time to accept a late marker. Node also enforces its CDP deadline.
        let cleanup_deadline = deadline + Duration::from_secs(3);
        let mut ready_in_time = false;
        let mut served = 0u32;
        let mut lost = 0u32;
        loop {
            match server.poll_once(&|| false).expect("Poll asset server") {
                BrowserDebugPoll::Responded(200) => served += 1,
                BrowserDebugPoll::Responded(204) => panic!("Credential-free asset probe accepted a debug frame"),
                BrowserDebugPoll::ResponseLost => lost += 1,
                _ => {}
            }
            let stats = server.connection_stats();
            // Check throughout the probe, not only after expiry could have
            // cleared a previously admitted frame.
            assert!(server.session().sequence().is_none());
            assert!(server.session().lines().is_empty());
            assert!(matches!(server.status(), BrowserDebugStatus::AwaitingFrame | BrowserDebugStatus::Expired));
            assert!(fs::metadata(&output_path).unwrap().len() <= 64 * 1024, "Asset probe output budget");
            assert!(fs::metadata(&stderr_path).unwrap().len() <= 1024 * 1024, "Asset probe stderr budget");
            if !ready_in_time && Instant::now() <= deadline && served == 3 {
                let dom = fs::read(&output_path).unwrap();
                if dom.windows(b"<body>COCOS_PREVIEW_MODULE_READY</body>".len())
                    .any(|bytes| bytes == b"<body>COCOS_PREVIEW_MODULE_READY</body>") {
                    assert_eq!(server.status(), BrowserDebugStatus::AwaitingFrame,
                        "Module readiness must precede receiver expiry");
                    ready_in_time = true;
                }
            }
            if let Some(status) = child.0.try_wait().unwrap() {
                assert!(status.success(), "Asset browser exited unsuccessfully; served={served}; lost={lost}; {stats:?}; Chromium stderr (bounded): {}", diagnostics());
                break;
            }
            assert!(Instant::now() < cleanup_deadline, "Asset browser cleanup deadline; served={served}; lost={lost}; {stats:?}; Chromium stderr (bounded): {}", diagnostics());
            thread::sleep(Duration::from_millis(5));
        }
        let mut dom = String::new();
        File::open(output_path).unwrap().take(64 * 1024 + 1).read_to_string(&mut dom).unwrap();
        assert!(dom.len() <= 64 * 1024);
        assert!(dom.contains("<body>COCOS_PREVIEW_MODULE_READY</body>"),
            "Browser did not execute staged ES module chain; served={served}; lost={lost}; {:?}; Chromium stderr (bounded): {}", server.connection_stats(), diagnostics());
        assert!(ready_in_time, "Asset module readiness exceeded 8s; served={served}; lost={lost}; {:?}; Chromium stderr (bounded): {}", server.connection_stats(), diagnostics());
        assert_eq!(served, 3, "Expected exact root and two module responses");
        assert_eq!(lost, 0);
        // Readiness was proved within 8s while AwaitingFrame. The separate
        // cleanup allowance may cross the unchanged 10s idle deadline.
        // Expired is valid only here, after successful readiness and exit.
        assert!(matches!(server.status(), BrowserDebugStatus::AwaitingFrame | BrowserDebugStatus::Expired));
        assert_eq!(server.session().sequence(), None);
        assert!(server.session().lines().is_empty());
    }

    /// Required Linux CI gate: actual Chromium and Engine TS browser peer
    /// through the production Rust private launcher and same-origin server.
    #[test]
    #[ignore = "requires pinned Engine checkout, Node and Chromium; explicitly run by Linux Verify"]
    fn actual_engine_chromium_roundtrip() {
        use crate::application::physics_debug_session::{DebugLineRole, DebugPoint};
        use crate::infrastructure::host_process::RunDirectory;
        use std::{collections::BTreeMap, fs, path::{Path, PathBuf}};

        let required = |name: &str| {
            let value = PathBuf::from(std::env::var_os(name).expect("Missing explicit integration prerequisite"));
            assert!(value.is_absolute(), "{name} must be absolute");
            value
        };
        let root = required("COCOS_PHYSICS_DEBUG_ENGINE_ROOT");
        let node = required("COCOS_PHYSICS_DEBUG_NODE");
        let chrome = required("COCOS_TEST_CHROME");
        assert!(root.is_dir() && node.is_file() && chrome.is_file());
        let probe = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/physics/chromium-debug-probe.cjs");
        assert!(probe.is_file());
        for (relative, editor) in [
            ("docs/contracts/physics-debug-2d-v1.json", include_str!("../../docs/contracts/physics-debug-2d-v1.json")),
            ("docs/contracts/physics-debug-bootstrap-v1.md", include_str!("../../docs/contracts/physics-debug-bootstrap-v1.md")),
            ("docs/contracts/physics-debug-browser-v1.md", include_str!("../../docs/contracts/physics-debug-browser-v1.md")),
        ] {
            let engine = fs::read_to_string(root.join(relative)).expect("Missing pinned Engine contract");
            assert_eq!(engine.replace("\r\n", "\n"), editor.replace("\r\n", "\n"),
                "Cross-repository contract drift: {relative}");
        }

        // Strip types in the actual Engine source, adapting only the module
        // specifier for the exact-path in-memory HTTP asset table.
        let output = Command::new(&node).arg(&probe).arg("--assets").arg(&root)
            .output().expect("Stage actual Engine browser test modules");
        assert!(output.status.success(), "Browser module staging failed");
        assert!(output.stdout.len() <= 1024 * 1024);
        let mut staged: BTreeMap<String, String> = serde_json::from_slice(&output.stdout)
            .expect("Parse bounded trusted module fixture");
        let mut assets = PreviewAssets::default();
        for (path, kind) in [
            ("/", PreviewAssetKind::Html),
            ("/runtime.mjs", PreviewAssetKind::JavaScript),
            ("/wire.mjs", PreviewAssetKind::JavaScript),
            ("/peer.mjs", PreviewAssetKind::JavaScript),
        ] {
            let bytes = staged.remove(path).expect("Missing browser module").into_bytes();
            assets.insert(path, kind, bytes).unwrap();
        }
        assert!(staged.is_empty());

        let directory = RunDirectory::create().expect("Create isolated test stop directory");
        let marker = directory.0.join("stop");
        let prepared = PreparedBrowserDebugLaunch::prepare(assets).expect("Prepare actual browser session");
        let mut command = Command::new(&node);
        command.arg(&probe).arg("--host").arg(&root).arg(&chrome).arg(&marker);
        let mut host = prepared.launch(&mut command).expect("Launch trusted Engine Chromium host");

        let guard = StopGuard { host: &mut host, marker: &marker };
        let deadline = Instant::now() + Duration::from_secs(15);
        let mut accepted = 0;
        let mut response_counts = BTreeMap::<u16, usize>::new();
        let mut lost = 0usize;
        while accepted < 2 {
            let result = guard.host.server().poll_once(&|| false).expect("Poll actual HTTP receiver");
            if let BrowserDebugPoll::Responded(status) = &result {
                *response_counts.entry(*status).or_default() += 1;
            }
            let connections = guard.host.server().connection_stats();
            match result {
                BrowserDebugPoll::Responded(204) => {
                    accepted += 1;
                    assert_eq!(guard.host.server().status(), BrowserDebugStatus::Active);
                    let session = guard.host.server().session();
                    assert_eq!(session.sequence(), Some(accepted));
                    let lines = session.lines();
                    if accepted == 1 {
                        assert_eq!(lines.len(), 3);
                        for (line, role, from, to) in [
                            (&lines[0], DebugLineRole::DynamicOrigin, (-2., 3.), (4., 3.)),
                            (&lines[1], DebugLineRole::SensorOutline, (4., 3.), (4., 9.)),
                            (&lines[2], DebugLineRole::JointLink, (0., 0.), (4., 3.)),
                        ] {
                            assert_eq!(line.role, role);
                            assert_eq!(line.from, DebugPoint { x: from.0, y: from.1 });
                            assert_eq!(line.to, DebugPoint { x: to.0, y: to.1 });
                        }
                    } else { assert!(lines.is_empty()); }
                }
                BrowserDebugPoll::Finished(status) => panic!("Browser receiver ended before both frames: {status:?}; accepted={accepted}; HTTP status counts={response_counts:?}; response losses={lost}; connections={connections:?}"),
                BrowserDebugPoll::ResponseLost => lost += 1,
                _ => {}
            }
            assert!(guard.host.try_wait().unwrap().is_none(), "Chromium host exited before acceptance; accepted={accepted}; HTTP status counts={response_counts:?}; response losses={lost}; connections={connections:?}");
            assert!(Instant::now() < deadline, "Actual Chromium frame deadline; accepted={accepted}; HTTP status counts={response_counts:?}; response losses={lost}; connections={connections:?}");
            thread::sleep(Duration::from_millis(5));
        }
        // Observe expiry after the browser peer closes without a new frame.
        loop {
            let outcome = guard.host.server().poll_once(&|| false).unwrap();
            if outcome == BrowserDebugPoll::Finished(BrowserDebugStatus::Expired) { break; }
            assert!(guard.host.try_wait().unwrap().is_none(), "Chromium host exited before expiry");
            assert!(Instant::now() < deadline, "Browser idle expiry deadline");
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(guard.host.server().session().sequence(), None);
        assert!(guard.host.server().session().lines().is_empty());
        fs::write(&marker, []).expect("Request graceful Chromium host stop");
        let shutdown = Instant::now() + Duration::from_secs(6);
        loop {
            if let Some(status) = guard.host.try_wait().unwrap() {
                assert!(status.success(), "Actual Chromium host cleanup failed");
                break;
            }
            assert!(Instant::now() < shutdown, "Chromium host stop deadline");
            thread::sleep(Duration::from_millis(25));
        }
    }

    /// Invoked by the Engine's WASM CI after its actual compiled producer
    /// and Node oracle pass. No source stripping or synthetic frame input.
    #[test]
    #[ignore = "requires trusted compiled Engine preview, Node and Chromium"]
    fn actual_compiled_wasm_chromium_roundtrip() {
        use crate::application::physics_debug_session::DebugLineRole;
        use crate::infrastructure::host_process::RunDirectory;
        use std::{collections::BTreeMap, fs, path::{Path, PathBuf}};
        let required = |name: &str| {
            let value = PathBuf::from(std::env::var_os(name).expect("Missing compiled preview prerequisite"));
            assert!(value.is_absolute(), "{name} must be absolute");
            value
        };
        let root = required("COCOS_PHYSICS_DEBUG_ENGINE_ROOT");
        let output = required("COCOS_COMPILED_DEBUG_PREVIEW");
        let node = required("COCOS_PHYSICS_DEBUG_NODE");
        let chrome = required("COCOS_TEST_CHROME");
        assert!(root.is_dir() && output.is_dir() && node.is_file() && chrome.is_file());
        let probe = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/physics/chromium-debug-probe.cjs");
        assert!(probe.is_file());
        let assets = PreviewAssets::from_compiled_preview(&output).expect("Snapshot trusted compiled preview");
        let directory = RunDirectory::create().expect("Create isolated test stop directory");
        let marker = directory.0.join("stop");
        let prepared = PreparedBrowserDebugLaunch::prepare(assets).expect("Prepare compiled preview session");
        let mut command = Command::new(&node);
        command.arg(&probe).arg("--host").arg(&root).arg(&chrome).arg(&marker);
        let mut host = prepared.launch(&mut command).expect("Launch trusted Engine Chromium host");
        let guard = StopGuard { host: &mut host, marker: &marker };
        let deadline = Instant::now() + Duration::from_secs(15);
        let mut accepted = 0u32;
        let mut initial_y = None;
        let mut counts = BTreeMap::<u16, usize>::new();
        let mut lost = 0usize;
        while accepted < 3 {
            let result = guard.host.server().poll_once(&|| false).expect("Poll compiled preview receiver");
            if let BrowserDebugPoll::Responded(status) = &result {
                *counts.entry(*status).or_default() += 1;
            }
            let connections = guard.host.server().connection_stats();
            match result {
                BrowserDebugPoll::Responded(204) => {
                    accepted += 1;
                    assert_eq!(guard.host.server().status(), BrowserDebugStatus::Active);
                    let session = guard.host.server().session();
                    assert_eq!(session.sequence(), Some(accepted));
                    let lines = session.lines();
                    if accepted == 3 {
                        assert!(lines.is_empty(), "Destroyed scene must clear debug lines");
                    } else {
                        assert_eq!(lines.len(), 22);
                        assert_eq!(lines.iter().filter(|line| line.role == DebugLineRole::ColliderOutline).count(), 16);
                        assert_eq!(lines.iter().filter(|line| line.role == DebugLineRole::GeometryAabb).count(), 4);
                        let origins: Vec<_> = lines.iter().filter(|line| line.role == DebugLineRole::DynamicOrigin).collect();
                        assert_eq!(origins.len(), 2);
                        let y = (origins[0].from.y + origins[0].to.y) / 2.0;
                        assert!(y.is_finite());
                        if accepted == 1 { initial_y = Some(y); }
                        else { assert!(y < initial_y.unwrap() - 1.0, "Native solver must move body"); }
                    }
                }
                BrowserDebugPoll::Finished(status) => panic!("Compiled receiver ended: {status:?}; accepted={accepted}; statuses={counts:?}; lost={lost}; {connections:?}"),
                BrowserDebugPoll::ResponseLost => lost += 1,
                _ => {}
            }
            assert!(guard.host.try_wait().unwrap().is_none(), "Compiled host exited; accepted={accepted}; statuses={counts:?}; lost={lost}; {connections:?}");
            assert!(Instant::now() < deadline, "Compiled frame deadline; accepted={accepted}; statuses={counts:?}; lost={lost}; {connections:?}");
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(lost, 0);
        assert_eq!(counts.get(&204), Some(&3));
        // No further frame is expected. Admission expiry must clear the
        // session, and the host must remain alive until explicit stop.
        loop {
            let result = guard.host.server().poll_once(&|| false).unwrap();
            if result == BrowserDebugPoll::Finished(BrowserDebugStatus::Expired) { break; }
            assert_ne!(result, BrowserDebugPoll::Responded(204), "Unexpected extra frame");
            assert!(guard.host.try_wait().unwrap().is_none());
            assert!(Instant::now() < deadline, "Compiled preview idle expiry deadline");
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(guard.host.server().session().sequence(), None);
        assert!(guard.host.server().session().lines().is_empty());
        fs::write(&marker, []).expect("Request graceful Chromium host stop");
        let shutdown = Instant::now() + Duration::from_secs(6);
        loop {
            if let Some(status) = guard.host.try_wait().unwrap() {
                assert!(status.success(), "Compiled host cleanup failed");
                break;
            }
            assert!(Instant::now() < shutdown, "Compiled host stop deadline");
            thread::sleep(Duration::from_millis(25));
        }
    }

    #[test]
    fn typed_shutdown_requires_requested_cooperative_exit() {
        use BrowserDebugShutdownOutcome::*;
        use BrowserDebugStopError::*;
        assert_eq!(classify_exit(Some(10), false, StopIntent::Cooperative), Ok(CooperativeConfirmed));
        for code in [Some(0), Some(1), None] {
            assert_eq!(classify_exit(code, code == Some(0), StopIntent::Cooperative), Err(UnconfirmedCooperativeExit));
        }
        for intent in [StopIntent::None, StopIntent::Immediate] {
            assert_eq!(classify_exit(Some(10), false, intent), Err(UnsuccessfulExit));
        }
        assert_eq!(classify_exit(Some(0), true, StopIntent::None), Ok(HostExited));
        assert_eq!(classify_exit(Some(0), true, StopIntent::Immediate), Ok(ImmediateStopped));
    }

    #[test]
    fn raw_preview_cannot_launch_cooperative_host() {
        let prepared = PreparedBrowserDebugLaunch::prepare(assets()).unwrap();
        let mut command = Command::new("not-a-trusted-host");
        assert!(matches!(prepared.launch_with_shutdown_marker(&mut command),
            Err(BrowserDebugLaunchError::CooperativeRequiresPlayback)));
        assert_eq!(command.get_args().count(), 0);
    }

    #[test]
    fn missing_page_and_spawn_failure_fail_closed() {
        assert!(matches!(PreparedBrowserDebugLaunch::prepare(PreviewAssets::default()),
            Err(BrowserDebugLaunchError::Assets(PreviewAssetError::MissingPage))));
        let prepared = PreparedBrowserDebugLaunch::prepare(assets()).unwrap();
        assert!(matches!(prepared.launch(&mut Command::new("")),
            Err(BrowserDebugLaunchError::Launch(DebugLaunchError::Spawn(_)))));
    }

    #[test]
    fn spawn_failure_releases_owned_server_resources_before_returning() {
        let mut prepared = PreparedBrowserDebugLaunch::prepare(assets()).unwrap();
        let _silent = TcpStream::connect(prepared.server.address()).unwrap();
        assert_eq!(prepared.server.poll_once(&|| false).unwrap(), BrowserDebugPoll::Idle);
        assert_eq!(prepared.server.connection_stats().pending_heads, 1);
        assert!(prepared.server.has_open_resources());
        assert!(matches!(prepared.launch_child(&mut Command::new("")),
            Err(BrowserDebugLaunchError::Launch(DebugLaunchError::Spawn(_)))));
        // Inspect the original server before poll_once (which can perform
        // cleanup itself). Connecting to the old numeric port is racy:
        // unrelated listeners can reuse it after our listener is dropped.
        assert!(!prepared.server.has_open_resources());
        assert_eq!(prepared.server.status(), BrowserDebugStatus::Closed);
        assert_eq!(prepared.server.session().sequence(), None);
        assert!(prepared.server.session().lines().is_empty());
        assert_eq!(prepared.server.poll_once(&|| false).unwrap(),
            BrowserDebugPoll::Finished(BrowserDebugStatus::Closed));
    }
}
