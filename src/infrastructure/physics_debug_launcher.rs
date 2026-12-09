//! Opt-in launcher for an already trusted native/Node debug host.
//! Secrets use OS randomness and travel only through the child's private
//! stdin pipe. No settings, command-line argument, URL or environment token.
use std::{
    io::Write,
    process::{Child, Command, Stdio},
};

use super::physics_debug_transport::{DebugTransportError, LocalDebugListener};

const BOOTSTRAP_MAGIC: &[u8; 4] = b"CDB1";
pub(super) const BOOTSTRAP_BYTES: usize = 54;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DebugLaunchError {
    EntropyUnavailable,
    Transport(DebugTransportError),
    Spawn(std::io::ErrorKind),
    MissingStdin,
    Bootstrap(std::io::ErrorKind),
}

impl From<DebugTransportError> for DebugLaunchError {
    fn from(value: DebugTransportError) -> Self { Self::Transport(value) }
}

/// Single-use launch material. Deliberately no Clone, Debug, serialization,
/// or public secret accessor. Only the trusted host receives the bootstrap.
pub struct PreparedDebugLaunch {
    listener: LocalDebugListener,
    bootstrap: [u8; BOOTSTRAP_BYTES],
}

impl PreparedDebugLaunch {
    pub fn prepare() -> Result<Self, DebugLaunchError> {
        let credentials = DebugLaunchCredentials::generate()?;
        let listener = LocalDebugListener::bind(&credentials.session, credentials.token())?;
        let bootstrap = credentials.bootstrap(listener.address()?.port());
        Ok(Self { listener, bootstrap })
    }

    /// Caller chooses an already trusted executable and arguments. Never
    /// accept a command from debug messages. stdin is reserved for bootstrap;
    /// stdout/stderr are not used for secrets or captured by this adapter.
    /// Blocking launch/teardown belong off the UI thread.
    pub fn launch(self, command: &mut Command) -> Result<LaunchedDebugPeer, DebugLaunchError> {
        let child = PrivateDebugChild::launch(command, &self.bootstrap)?;
        Ok(LaunchedDebugPeer { child, listener: Some(self.listener) })
    }
}

/// Owns the launched direct child and unclaimed listener. A worker may
/// take the listener exactly once; it must own and close any resulting
/// connection separately. Does not manage grandchildren/process groups.
pub struct LaunchedDebugPeer {
    child: PrivateDebugChild,
    listener: Option<LocalDebugListener>,
}

impl LaunchedDebugPeer {
    pub fn take_listener(&mut self) -> Option<LocalDebugListener> {
        self.listener.take()
    }
}

/// Shared fresh OS-random material for either local debug transport.
/// No public secret accessor, Debug, Clone or persistence.
pub(super) struct DebugLaunchCredentials {
    pub(super) session: String,
    random: [u8; 48],
}

impl DebugLaunchCredentials {
    pub(super) fn generate() -> Result<Self, DebugLaunchError> {
        let mut random = [0u8; 48];
        getrandom::fill(&mut random).map_err(|_| DebugLaunchError::EntropyUnavailable)?;
        let mut session = String::with_capacity(32);
        const HEX: &[u8; 16] = b"0123456789abcdef";
        for &byte in &random[..16] {
            session.push(HEX[(byte >> 4) as usize] as char);
            session.push(HEX[(byte & 15) as usize] as char);
        }
        Ok(Self { session, random })
    }

    pub(super) fn token(&self) -> [u8; 32] {
        self.random[16..].try_into().expect("fixed token length")
    }

    pub(super) fn bootstrap(&self, port: u16) -> [u8; BOOTSTRAP_BYTES] {
        let mut bytes = [0; BOOTSTRAP_BYTES];
        bytes[..4].copy_from_slice(BOOTSTRAP_MAGIC);
        bytes[4..6].copy_from_slice(&port.to_be_bytes());
        bytes[6..].copy_from_slice(&self.random);
        bytes
    }
}

/// Owns one direct child, also on bootstrap write failure. Shared by the
/// native TCP launcher and browser-host launcher; no process-tree guarantee.
pub(super) struct PrivateDebugChild {
    process: Child,
}

impl PrivateDebugChild {
    pub(super) fn launch(command: &mut Command, bootstrap: &[u8; BOOTSTRAP_BYTES])
        -> Result<Self, DebugLaunchError>
    {
        let process = command.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null())
            .spawn().map_err(|e| DebugLaunchError::Spawn(e.kind()))?;
        let mut child = Self { process };
        let mut stdin = child.process.stdin.take().ok_or(DebugLaunchError::MissingStdin)?;
        stdin.write_all(bootstrap).map_err(|e| DebugLaunchError::Bootstrap(e.kind()))?;
        drop(stdin);
        Ok(child)
    }

    pub(super) fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        self.process.try_wait()
    }
}

impl Drop for PrivateDebugChild {
    fn drop(&mut self) {
        if matches!(self.process.try_wait(), Ok(Some(_))) { return; }
        if self.process.kill().is_ok() {
            let _ = self.process.wait();
        } else {
            let _ = self.process.try_wait();
        }
    }
}

impl Drop for LaunchedDebugPeer {
    fn drop(&mut self) { drop(self.listener.take()); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::{Read, Write}, net::{Ipv4Addr, TcpStream}, time::Duration};

    #[test]
    fn prepared_credentials_are_distinct_and_listener_is_loopback() {
        let a = PreparedDebugLaunch::prepare().unwrap();
        let b = PreparedDebugLaunch::prepare().unwrap();
        assert_eq!(&a.bootstrap[..4], BOOTSTRAP_MAGIC);
        assert_ne!(&a.bootstrap[6..22], &b.bootstrap[6..22]);
        assert_ne!(&a.bootstrap[22..], &b.bootstrap[22..]);
        assert_eq!(a.listener.address().unwrap().ip(), std::net::IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert_eq!(u16::from_be_bytes(a.bootstrap[4..6].try_into().unwrap()), a.listener.address().unwrap().port());
        assert!(a.bootstrap[22..].iter().any(|&b| b != 0));
    }

    // Invoked only by the explicit subprocess test below. No fixed
    // credential, shell, environment secret or disk fixture for bootstrap.
    #[test]
    #[ignore = "child process probe; launched by private_pipe_bootstrap_reaches_real_receiver"]
    fn child_probe() {
        if std::env::var_os("COCOS_DEBUG_LAUNCH_PROBE").is_none() { return; }
        let mut bootstrap = [0u8; BOOTSTRAP_BYTES];
        let mut stdin = std::io::stdin().lock();
        stdin.read_exact(&mut bootstrap).unwrap();
        let mut extra = [0u8; 1];
        assert_eq!(stdin.read(&mut extra).unwrap(), 0);
        assert_eq!(&bootstrap[..4], BOOTSTRAP_MAGIC);
        let port = u16::from_be_bytes(bootstrap[4..6].try_into().unwrap());
        let session = bootstrap[6..22].iter().map(|b| format!("{b:02x}")).collect::<String>();
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        stream.write_all(b"CPD1").unwrap();
        stream.write_all(&bootstrap[22..]).unwrap();
        let mut packet: serde_json::Value = serde_json::from_str(
            include_str!("../../docs/contracts/physics-debug-2d-v1.json")).unwrap();
        packet["session"] = serde_json::Value::String(session);
        let bytes = serde_json::to_vec(&packet).unwrap();
        stream.write_all(&(bytes.len() as u32).to_be_bytes()).unwrap();
        stream.write_all(&bytes).unwrap();
    }

    #[test]
    fn private_pipe_bootstrap_reaches_real_receiver() {
        let prepared = PreparedDebugLaunch::prepare().unwrap();
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.args(["--exact", "infrastructure::physics_debug_launcher::tests::child_probe", "--ignored"])
            .env("COCOS_DEBUG_LAUNCH_PROBE", "1");
        let mut peer = prepared.launch(&mut command).unwrap();
        let listener = peer.take_listener().unwrap();
        assert!(peer.take_listener().is_none());
        let mut connection = listener.accept(Duration::from_secs(10)).unwrap();
        assert_eq!(connection.receive(), Ok(true));
        assert_eq!(connection.session().sequence(), Some(1));
        assert_eq!(connection.session().lines().len(), 3);
        assert_eq!(connection.receive(), Ok(false));
        assert!(connection.session().lines().is_empty());
        assert!(peer.child.process.wait().unwrap().success());
    }

    /// The workflow must supply a pinned Engine checkout and Node executable.
    /// No fallback fixture, mock subprocess or silently skipped acceptance.
    #[test]
    #[ignore = "requires pinned Engine checkout and Node host; explicitly run by Verify"]
    fn actual_engine_node_peer_roundtrip() {
        use crate::application::physics_debug_session::{DebugLineRole, DebugPoint};
        use std::{fs, path::PathBuf, thread, time::Instant};

        let root = PathBuf::from(std::env::var_os("COCOS_PHYSICS_DEBUG_ENGINE_ROOT")
            .expect("COCOS_PHYSICS_DEBUG_ENGINE_ROOT is required"));
        let node = PathBuf::from(std::env::var_os("COCOS_PHYSICS_DEBUG_NODE")
            .expect("COCOS_PHYSICS_DEBUG_NODE is required"));
        assert!(root.is_absolute() && root.is_dir());
        assert!(node.is_absolute() && node.is_file());
        let probe = root.join("scripts/physics/physics-debug-node-probe.cjs");
        assert!(probe.is_file(), "Pinned Engine Node probe is required");

        // Detect drift in mirrored contracts before starting any subprocess.
        // Normalize checkout line endings on Windows, not JSON semantics.
        for (relative, editor) in [
            ("docs/contracts/physics-debug-2d-v1.json",
                include_str!("../../docs/contracts/physics-debug-2d-v1.json")),
            ("docs/contracts/physics-debug-stream-v1.md",
                include_str!("../../docs/contracts/physics-debug-stream-v1.md")),
            ("docs/contracts/physics-debug-bootstrap-v1.md",
                include_str!("../../docs/contracts/physics-debug-bootstrap-v1.md")),
        ] {
            let engine = fs::read_to_string(root.join(relative)).expect("Missing Engine contract");
            assert_eq!(engine.replace("\r\n", "\n"), editor.replace("\r\n", "\n"),
                "Cross-repository contract drift: {relative}");
        }

        let prepared = PreparedDebugLaunch::prepare().expect("Prepare real debug launch");
        let mut command = Command::new(node);
        command.arg(probe).current_dir(&root);
        let mut peer = prepared.launch(&mut command).expect("Launch real Engine Node adapter");
        let mut connection = peer.take_listener().expect("Unclaimed listener")
            .accept(Duration::from_secs(10)).expect("Admit actual Node peer");
        assert!(peer.take_listener().is_none());

        // The actual Engine probe invokes the TS wire/framing codecs with
        // its golden frame and the session ID read from private stdin.
        assert_eq!(connection.receive(), Ok(true));
        let session = connection.session();
        assert_eq!(session.sequence(), Some(1));
        let lines = session.lines();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].role, DebugLineRole::DynamicOrigin);
        assert_eq!(lines[0].from, DebugPoint { x: -2., y: 3. });
        assert_eq!(lines[0].to, DebugPoint { x: 4., y: 3. });
        assert_eq!(lines[1].role, DebugLineRole::SensorOutline);
        assert_eq!(lines[1].from, DebugPoint { x: 4., y: 3. });
        assert_eq!(lines[1].to, DebugPoint { x: 4., y: 9. });
        assert_eq!(lines[2].role, DebugLineRole::JointLink);
        assert_eq!(lines[2].from, DebugPoint { x: 0., y: 0. });
        assert_eq!(lines[2].to, DebugPoint { x: 4., y: 3. });

        // Probe must close cleanly and exit successfully; EOF alone could
        // otherwise hide a failing child. Drop owns cleanup on assertion.
        assert_eq!(connection.receive(), Ok(false));
        assert_eq!(connection.session().sequence(), None);
        assert!(connection.session().lines().is_empty());
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(status) = peer.child.try_wait().expect("Poll Node exit") {
                assert!(status.success(), "Engine Node probe failed");
                break;
            }
            assert!(Instant::now() < deadline, "Engine Node probe did not exit");
            thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn launch_failure_returns_only_error_kind() {
        let prepared = PreparedDebugLaunch::prepare().unwrap();
        let mut command = Command::new("");
        assert!(matches!(prepared.launch(&mut command), Err(DebugLaunchError::Spawn(_))));
    }
}
