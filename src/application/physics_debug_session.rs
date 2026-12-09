//! Bounded inbound contract for an opt-in runtime debug session.
//! Transport must establish the peer identity separately. A session ID
//! correlates packets; it is not an authentication credential.
use serde::Deserialize;

pub const MAX_LINES: usize = 8192;
pub const MAX_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_COORDINATE: f64 = 1e9;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DebugLineRole {
    StaticOrigin, DynamicOrigin, KinematicOrigin, ColliderOutline,
    SensorOutline, GeometryAabb, JointLink,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DebugPoint {
    pub x: f64,
    pub y: f64,
}

impl DebugPoint {
    fn valid(self) -> bool {
        [self.x, self.y].iter().all(|n| n.is_finite() && n.abs() <= MAX_COORDINATE)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DebugLine {
    pub from: DebugPoint,
    pub to: DebugPoint,
    pub role: DebugLineRole,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WireFrame {
    version: u32,
    units: String,
    lines: Vec<DebugLine>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WirePacket {
    version: u32,
    kind: String,
    session: String,
    sequence: u32,
    frame: WireFrame,
}

fn valid_session(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DebugPacketError {
    InvalidSession,
    NoSession,
    ByteBudget,
    Malformed,
    WrongVersionOrKind,
    WrongSession,
    StaleSequence,
    LineBudget,
    InvalidCoordinate,
}

/// Owns only the latest complete validated line frame. No queue, filesystem,
/// rendering dependency or scene edits. Gaps are accepted; duplicates,
/// reordering and sequence wrap are rejected.
#[derive(Default)]
pub struct PhysicsDebugSession {
    session: Option<String>,
    sequence: Option<u32>,
    lines: Vec<DebugLine>,
}

impl PhysicsDebugSession {
    /// Call after the transport has admitted a new runtime connection.
    /// Do not reuse the current ID; reconnect requires a fresh session ID.
    pub fn begin(&mut self, id: &str) -> Result<(), DebugPacketError> {
        if !valid_session(id) || self.session.as_deref() == Some(id) {
            return Err(DebugPacketError::InvalidSession);
        }
        self.session = Some(id.to_owned());
        self.sequence = None;
        self.lines.clear();
        Ok(())
    }

    pub fn disconnect(&mut self) {
        self.session = None;
        self.sequence = None;
        self.lines = Vec::new();
    }

    pub fn sequence(&self) -> Option<u32> { self.sequence }

    pub fn lines(&self) -> &[DebugLine] { &self.lines }

    pub fn ingest(&mut self, bytes: &[u8]) -> Result<(), DebugPacketError> {
        let expected = self.session.as_deref().ok_or(DebugPacketError::NoSession)?;
        if bytes.len() > MAX_BYTES { return Err(DebugPacketError::ByteBudget); }
        let packet: WirePacket = serde_json::from_slice(bytes).map_err(|_| DebugPacketError::Malformed)?;
        if packet.version != 1 || packet.kind != "physics-debug-2d"
            || packet.frame.version != 1 || packet.frame.units != "game-units" {
            return Err(DebugPacketError::WrongVersionOrKind);
        }
        if !valid_session(&packet.session) || packet.session != expected {
            return Err(DebugPacketError::WrongSession);
        }
        if packet.sequence == 0 || self.sequence.is_some_and(|n| packet.sequence <= n) {
            return Err(DebugPacketError::StaleSequence);
        }
        if packet.frame.lines.len() > MAX_LINES { return Err(DebugPacketError::LineBudget); }
        if packet.frame.lines.iter().any(|line| !line.from.valid() || !line.to.valid()) {
            return Err(DebugPacketError::InvalidCoordinate);
        }
        // Only publish after all validation. An empty frame clears old lines.
        self.lines = packet.frame.lines;
        self.sequence = Some(packet.sequence);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const FIXTURE: &[u8] = include_bytes!("../../docs/contracts/physics-debug-2d-v1.json");
    const ID: &str = "0123456789abcdef0123456789abcdef";
    const OTHER: &str = "abcdef0123456789abcdef0123456789";

    fn packet() -> Value { serde_json::from_slice(FIXTURE).unwrap() }
    fn ingest(session: &mut PhysicsDebugSession, value: &Value) -> Result<(), DebugPacketError> {
        session.ingest(&serde_json::to_vec(value).unwrap())
    }

    #[test]
    fn engine_fixture_decodes_and_empty_frame_clears() {
        let mut session = PhysicsDebugSession::default();
        assert_eq!(session.ingest(FIXTURE), Err(DebugPacketError::NoSession));
        session.begin(ID).unwrap();
        session.ingest(FIXTURE).unwrap();
        assert_eq!(session.sequence(), Some(1));
        assert_eq!(session.lines().len(), 3);
        assert_eq!(session.lines()[0].from, DebugPoint { x: -2.0, y: 3.0 });
        assert_eq!(session.lines()[0].role, DebugLineRole::DynamicOrigin);
        assert_eq!(session.lines()[1].role, DebugLineRole::SensorOutline);
        assert_eq!(session.lines()[2].role, DebugLineRole::JointLink);
        let mut next = packet();
        next["sequence"] = json!(4);
        next["frame"]["lines"] = json!([]);
        ingest(&mut session, &next).unwrap();
        assert_eq!(session.sequence(), Some(4));
        assert!(session.lines().is_empty());
    }

    #[test]
    fn rejected_packets_never_replace_last_valid_frame() {
        let mut session = PhysicsDebugSession::default();
        session.begin(ID).unwrap();
        session.ingest(FIXTURE).unwrap();
        let previous = session.lines().to_vec();
        let mut next = packet();
        next["sequence"] = json!(2);
        let mut cases = Vec::new();
        for (key, value, error) in [
            ("version", json!(2), DebugPacketError::WrongVersionOrKind),
            ("kind", json!("unknown"), DebugPacketError::WrongVersionOrKind),
            ("session", json!(OTHER), DebugPacketError::WrongSession),
            ("sequence", json!(0), DebugPacketError::StaleSequence),
            ("sequence", json!(1), DebugPacketError::StaleSequence),
            ("sequence", json!(4294967296u64), DebugPacketError::Malformed),
            ("extra", json!(true), DebugPacketError::Malformed),
        ] {
            let mut bad = next.clone(); bad[key] = value; cases.push((bad, error));
        }
        for (key, value, error) in [
            ("version", json!(2), DebugPacketError::WrongVersionOrKind),
            ("units", json!("meters"), DebugPacketError::WrongVersionOrKind),
            ("extra", json!(true), DebugPacketError::Malformed),
        ] {
            let mut bad = next.clone(); bad["frame"][key] = value; cases.push((bad, error));
        }
        let mut bad = next.clone();
        bad["frame"]["lines"][0]["from"]["x"] = json!(1e9 + 1.0);
        cases.push((bad, DebugPacketError::InvalidCoordinate));
        let mut bad = next.clone();
        bad["frame"]["lines"][0]["role"] = json!("unknown");
        cases.push((bad, DebugPacketError::Malformed));
        let mut bad = next.clone();
        bad["frame"]["lines"][0]["from"]["extra"] = json!(1);
        cases.push((bad, DebugPacketError::Malformed));
        let mut bad = next.clone();
        bad["frame"]["lines"] = json!(vec![next["frame"]["lines"][0].clone(); MAX_LINES + 1]);
        cases.push((bad, DebugPacketError::LineBudget));
        for (bad, error) in cases {
            assert_eq!(ingest(&mut session, &bad), Err(error));
            assert_eq!(session.sequence(), Some(1));
            assert_eq!(session.lines(), previous.as_slice());
        }
        assert_eq!(session.ingest(&vec![b' '; MAX_BYTES + 1]), Err(DebugPacketError::ByteBudget));
        assert_eq!(session.ingest(b"{"), Err(DebugPacketError::Malformed));
        assert_eq!(session.lines(), previous.as_slice());
        ingest(&mut session, &next).unwrap();
        assert_eq!(session.sequence(), Some(2));
    }

    #[test]
    fn session_rotation_and_sequence_exhaustion_fail_closed() {
        let mut session = PhysicsDebugSession::default();
        session.begin(ID).unwrap();
        session.ingest(FIXTURE).unwrap();
        assert_eq!(session.begin(ID), Err(DebugPacketError::InvalidSession));
        assert_eq!(session.begin("invalid"), Err(DebugPacketError::InvalidSession));
        assert_eq!(session.sequence(), Some(1));
        let mut last = packet();
        last["sequence"] = json!(u32::MAX);
        ingest(&mut session, &last).unwrap();
        assert_eq!(session.ingest(FIXTURE), Err(DebugPacketError::StaleSequence));
        session.begin(OTHER).unwrap();
        assert!(session.lines().is_empty());
        assert_eq!(session.sequence(), None);
        assert_eq!(session.ingest(FIXTURE), Err(DebugPacketError::WrongSession));
        last["session"] = json!(OTHER);
        last["sequence"] = json!(1);
        ingest(&mut session, &last).unwrap();
        session.disconnect();
        assert_eq!(session.sequence(), None);
        assert!(session.lines().is_empty());
        assert_eq!(ingest(&mut session, &last), Err(DebugPacketError::NoSession));
    }
}
