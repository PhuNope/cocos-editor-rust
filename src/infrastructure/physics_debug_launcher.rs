//! Opt-in launcher for an already trusted native/Node debug host.
//! Secrets use OS randomness and travel only through the child's private
//! stdin pipe. No settings, command-line argument, URL or environment token.
use std::{
    io::Write,
    process::{Child, Command, Stdio},
};

use super::physics_debug_transport::{DebugTransportError, LocalDebugListener};

const BOOTSTRAP_MAGIC: &[u8; 4] = b"CDB1";
const BOOTSTRAP_BYTES: usize = 54;

#[derive(Debug, PartialEq, Eq)]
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
        let mut random = [0u8; 48];
        getrandom::fill(&mut random).map_err(|_| DebugLaunchError::EntropyUnavailable)?;
        let mut session = String::with_capacity(32);
        const HEX: &[u8; 16] = b"0123456789abcdef";
        for &byte in &random[..16] {
            session.push(HEX[(byte >> 4) as usize] as char);
            session.push(HEX[(byte & 15) as usize] as char);
        }
        let mut token = [0u8; 32];
        token.copy_from_slice(&random[16..]);
        let listener = LocalDebugListener::bind(&session, token)?;
        let port = listener.address()?.port();
        let mut bootstrap = [0; BOOTSTRAP_BYTES];
        bootstrap[..4].copy_from_slice(BOOTSTRAP_MAGIC);
        bootstrap[4..6].copy_from_slice(&port.to_be_bytes());
        bootstrap[6..].copy_from_slice(&random);
        Ok(Self { listener, bootstrap })
    }

    /// Caller chooses an already trusted executable and arguments. Never
    /// accept a command from debug messages. stdin is reserved for bootstrap;
    /// stdout/stderr are not used for secrets or captured by this adapter.
    /// Blocking launch/teardown belong off the UI thread.
    pub fn launch(self, command: &mut Command) -> Result<LaunchedDebugPeer, DebugLaunchError> {
        let child = command.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null())
            .spawn().map_err(|e| DebugLaunchError::Spawn(e.kind()))?;
        let mut peer = LaunchedDebugPeer { child, listener: Some(self.listener) };
        let mut stdin = peer.child.stdin.take().ok_or(DebugLaunchError::MissingStdin)?;
        stdin.write_all(&self.bootstrap).map_err(|e| DebugLaunchError::Bootstrap(e.kind()))?;
        // Closing the pipe indicates a complete single-use bootstrap.
        drop(stdin);
        Ok(peer)
    }
}

/// Owns the launched direct child and unclaimed listener. A worker may
/// take the listener exactly once; it must own and close any resulting
/// connection separately. Does not manage grandchildren/process groups.
pub struct LaunchedDebugPeer {
    child: Child,
    listener: Option<LocalDebugListener>,
}

impl LaunchedDebugPeer {
    pub fn take_listener(&mut self) -> Option<LocalDebugListener> {
        self.listener.take()
    }
}

impl Drop for LaunchedDebugPeer {
    fn drop(&mut self) {
        // The listener is no longer needed, including on bootstrap errors.
        drop(self.listener.take());
        if matches!(self.child.try_wait(), Ok(Some(_))) { return; }
        if self.child.kill().is_ok() {
            let _ = self.child.wait();
        } else {
            let _ = self.child.try_wait();
        }
    }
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
        assert!(peer.child.wait().unwrap().success());
    }

    #[test]
    fn launch_failure_returns_only_error_kind() {
        let prepared = PreparedDebugLaunch::prepare().unwrap();
        let mut command = Command::new("");
        assert!(matches!(prepared.launch(&mut command), Err(DebugLaunchError::Spawn(_))));
    }
}
