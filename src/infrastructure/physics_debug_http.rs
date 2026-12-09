//! Explicit route handler for a trusted same-origin preview HTTP adapter.
//! This module does not parse raw HTTP, bind a server or provision a browser.
//! The server must preserve duplicate headers, enforce raw header bounds,
//! provide actual socket addresses and an exact, deadline-aware body reader.
//! Only call on a serialized server worker, never on the UI thread.
use std::{
    net::{Ipv4Addr, SocketAddr},
    time::{Duration, Instant},
};

use crate::application::physics_debug_session::{DebugPacketError, PhysicsDebugSession, MAX_BYTES};
use super::physics_debug_transport::{DebugRateAdmission, DebugRateLimit};

pub const BROWSER_DEBUG_PATH: &str = "/__cocos_debug/physics-2d/v1/frame";
pub const MAX_HEADER_BYTES: usize = 16 * 1024;
pub const MAX_HEADERS: usize = 64;
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(2);
const INITIAL_IDLE: Duration = Duration::from_secs(10);
const ACTIVE_IDLE: Duration = Duration::from_secs(2);

/// Parsed, unmerged request metadata. Names are case-insensitive; values
/// must be ASCII with HTTP OWS already trimmed by the trusted parser.
/// Target must be the original origin-form target, not a normalized URL.
pub struct BrowserDebugRequest<'a> {
    pub peer: SocketAddr,
    pub method: &'a str,
    pub target: &'a str,
    pub version: &'a str,
    pub headers: &'a [(&'a str, &'a str)],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserDebugStatus { AwaitingFrame, Active, Expired, Closed }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrowserDebugBodyError { Timeout, Truncated, Cancelled, Io }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserDebugError {
    InvalidBinding,
    InvalidToken,
    Closed,
    Expired,
    AdmissionDenied,
    WrongRoute,
    InvalidHeaders,
    InvalidLength,
    Timeout,
    RateLimited(DebugRateLimit),
    Body(BrowserDebugBodyError),
    Packet(DebugPacketError),
}

impl BrowserDebugError {
    /// No error body, credentials, CORS headers or detailed diagnostics
    /// need be sent to the requesting page.
    pub fn http_status(&self) -> u16 {
        match self {
            Self::AdmissionDenied => 403,
            Self::WrongRoute => 404,
            Self::InvalidLength => 413,
            Self::RateLimited(_) => 429,
            Self::Timeout | Self::Body(BrowserDebugBodyError::Timeout) => 408,
            Self::Closed | Self::Expired => 410,
            _ => 400,
        }
    }
}

/// Owns one session across sequential HTTP requests. Constructor is
/// explicit and single-use; caller provides fresh CSPRNG token/session.
/// No Clone, Debug, serde or credential accessor.
pub struct BrowserDebugReceiver {
    host: String,
    origin: String,
    authorization: [u8; 71],
    session: PhysicsDebugSession,
    admission: DebugRateAdmission,
    status: BrowserDebugStatus,
    expires: Instant,
}

impl BrowserDebugReceiver {
    pub fn new(bound: SocketAddr, session_id: &str, token: [u8; 32]) -> Result<Self, BrowserDebugError> {
        if bound.ip() != std::net::IpAddr::V4(Ipv4Addr::LOCALHOST)
            || matches!(bound.port(), 0 | 80) {
            return Err(BrowserDebugError::InvalidBinding);
        }
        if token.iter().all(|&byte| byte == 0) { return Err(BrowserDebugError::InvalidToken); }
        let mut session = PhysicsDebugSession::default();
        session.begin(session_id).map_err(BrowserDebugError::Packet)?;
        let host = bound.to_string();
        let origin = format!("http://{host}");
        let mut authorization = [0; 71];
        authorization[..7].copy_from_slice(b"Bearer ");
        const HEX: &[u8; 16] = b"0123456789abcdef";
        for (index, byte) in token.into_iter().enumerate() {
            authorization[7 + index * 2] = HEX[(byte >> 4) as usize];
            authorization[8 + index * 2] = HEX[(byte & 15) as usize];
        }
        let now = Instant::now();
        Ok(Self { host, origin, authorization, session,
            admission: DebugRateAdmission::new(now),
            status: BrowserDebugStatus::AwaitingFrame, expires: now + INITIAL_IDLE })
    }

    fn terminate(&mut self, status: BrowserDebugStatus) {
        self.status = status;
        self.authorization.fill(0);
        self.session.disconnect();
    }

    pub fn close(&mut self) { self.terminate(BrowserDebugStatus::Closed); }

    fn expire_at(&mut self, now: Instant) {
        if matches!(self.status, BrowserDebugStatus::AwaitingFrame | BrowserDebugStatus::Active)
            && now >= self.expires {
            self.terminate(BrowserDebugStatus::Expired);
        }
    }

    /// Poll on every server lifecycle tick even without requests. There
    /// is no timer thread in this handler. Never expose stale geometry.
    pub fn status(&mut self) -> BrowserDebugStatus {
        self.expire_at(Instant::now());
        self.status
    }

    pub fn session(&mut self) -> &PhysicsDebugSession {
        self.expire_at(Instant::now());
        &self.session
    }

    /// The parser must enforce the absolute header/request deadline from
    /// first byte; pass that deadline here. read_body must fill exactly the
    /// admitted Content-Length, respect the supplied deadline (including
    /// cancellation) and never read beyond this request. On any rejection
    /// the HTTP adapter MUST close the request connection without draining.
    /// Success returns only after strict decode and latest-frame replacement;
    /// the server may then acknowledge with HTTP 204 and no body.
    pub fn receive(&mut self, request: &BrowserDebugRequest<'_>, request_deadline: Instant,
        read_body: impl FnOnce(&mut [u8], Instant) -> Result<(), BrowserDebugBodyError>)
        -> Result<(), BrowserDebugError>
    {
        let now = Instant::now();
        self.expire_at(now);
        match self.status {
            BrowserDebugStatus::Closed => return Err(BrowserDebugError::Closed),
            BrowserDebugStatus::Expired => return Err(BrowserDebugError::Expired),
            _ => {}
        }
        // Unauthenticated/misrouted requests cannot clear or extend an
        // admitted session; reject before spending its budgets.
        let length = self.validate_head(request)?;
        let deadline = request_deadline.min(now + REQUEST_TIMEOUT).min(self.expires);
        let result = self.receive_admitted(length, deadline, read_body);
        if result.is_err() { self.close(); }
        result
    }

    fn receive_admitted(&mut self, length: usize, deadline: Instant,
        read_body: impl FnOnce(&mut [u8], Instant) -> Result<(), BrowserDebugBodyError>)
        -> Result<(), BrowserDebugError>
    {
        let now = Instant::now();
        if now >= deadline { return Err(BrowserDebugError::Timeout); }
        self.admission.admit_bytes(now, length as u64).map_err(BrowserDebugError::RateLimited)?;
        let mut bytes = vec![0; length];
        read_body(&mut bytes, deadline).map_err(BrowserDebugError::Body)?;
        if Instant::now() >= deadline { return Err(BrowserDebugError::Timeout); }
        self.session.ingest(&bytes).map_err(BrowserDebugError::Packet)?;
        let completed = Instant::now();
        if completed >= deadline { return Err(BrowserDebugError::Timeout); }
        self.status = BrowserDebugStatus::Active;
        self.expires = completed + ACTIVE_IDLE;
        Ok(())
    }

    fn validate_head(&self, request: &BrowserDebugRequest<'_>) -> Result<usize, BrowserDebugError> {
        if request.peer.ip() != std::net::IpAddr::V4(Ipv4Addr::LOCALHOST) {
            return Err(BrowserDebugError::AdmissionDenied);
        }
        if request.method != "POST" || request.target != BROWSER_DEBUG_PATH || request.version != "HTTP/1.1" {
            return Err(BrowserDebugError::WrongRoute);
        }
        let headers = request.headers;
        if headers.len() > MAX_HEADERS { return Err(BrowserDebugError::InvalidHeaders); }
        let mut total = 0usize;
        for (index, &(name, value)) in headers.iter().enumerate() {
            total = total.saturating_add(name.len()).saturating_add(value.len()).saturating_add(4);
            if total > MAX_HEADER_BYTES || name.is_empty() || !name.bytes().all(header_name_byte)
                || !value.bytes().all(|byte| (0x20..=0x7e).contains(&byte))
                || value.trim() != value
                || headers[..index].iter().any(|(previous, _)| previous.eq_ignore_ascii_case(name)) {
                return Err(BrowserDebugError::InvalidHeaders);
            }
        }
        let header = |name: &str| headers.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, value)| *value);
        if header("host") != Some(self.host.as_str()) || header("origin") != Some(self.origin.as_str()) {
            return Err(BrowserDebugError::AdmissionDenied);
        }
        let auth = header("authorization").unwrap_or("").as_bytes();
        if auth.len() != self.authorization.len() || auth.iter().zip(self.authorization.iter())
            .fold(0u8, |diff, (&a, &b)| diff | (a ^ b)) != 0 {
            return Err(BrowserDebugError::AdmissionDenied);
        }
        if header("content-type") != Some("application/json") || [
            "transfer-encoding", "content-encoding", "expect", "trailer", "upgrade",
            "cookie", "referer", "proxy-authorization", "proxy-connection",
        ].iter().any(|name| header(name).is_some()) {
            return Err(BrowserDebugError::InvalidHeaders);
        }
        let value = header("content-length").ok_or(BrowserDebugError::InvalidLength)?;
        if value.is_empty() || value.starts_with('0') || !value.bytes().all(|b| b.is_ascii_digit()) {
            return Err(BrowserDebugError::InvalidLength);
        }
        let length = value.parse::<usize>().map_err(|_| BrowserDebugError::InvalidLength)?;
        if length > MAX_BYTES { return Err(BrowserDebugError::InvalidLength); }
        Ok(length)
    }
}

fn header_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const ID: &str = "0123456789abcdef0123456789abcdef";
    const FIXTURE: &[u8] = include_bytes!("../../docs/contracts/physics-debug-2d-v1.json");
    const HOST: &str = "127.0.0.1:43123";
    const ORIGIN: &str = "http://127.0.0.1:43123";
    const TOKEN: [u8; 32] = [0xab; 32];

    fn receiver() -> BrowserDebugReceiver {
        BrowserDebugReceiver::new(HOST.parse().unwrap(), ID, TOKEN).unwrap()
    }
    fn headers<'a>(authorization: &'a str, length: &'a str) -> Vec<(&'a str, &'a str)> {
        vec![("Host", HOST), ("Origin", ORIGIN), ("Authorization", authorization),
            ("Content-Type", "application/json"), ("Content-Length", length)]
    }
    fn request<'a>(headers: &'a [(&'a str, &'a str)]) -> BrowserDebugRequest<'a> {
        BrowserDebugRequest { peer: "127.0.0.1:54321".parse().unwrap(),
            method: "POST", target: BROWSER_DEBUG_PATH, version: "HTTP/1.1", headers }
    }
    fn auth() -> String { format!("Bearer {}", "ab".repeat(32)) }
    fn deadline() -> Instant { Instant::now() + REQUEST_TIMEOUT }

    fn send(receiver: &mut BrowserDebugReceiver, bytes: &[u8]) -> Result<(), BrowserDebugError> {
        let auth = auth();
        let length = bytes.len().to_string();
        let headers = headers(&auth, &length);
        receiver.receive(&request(&headers), deadline(), |buffer, _| {
            buffer.copy_from_slice(bytes);
            Ok(())
        })
    }

    #[test]
    fn binding_and_authenticated_frames_replace_and_clear() {
        for address in ["0.0.0.0:43123", "127.0.0.2:43123", "[::1]:43123", "127.0.0.1:80", "127.0.0.1:0"] {
            assert_eq!(BrowserDebugReceiver::new(address.parse().unwrap(), ID, TOKEN).err(),
                Some(BrowserDebugError::InvalidBinding));
        }
        assert_eq!(BrowserDebugReceiver::new(HOST.parse().unwrap(), ID, [0; 32]).err(),
            Some(BrowserDebugError::InvalidToken));
        let mut receiver = receiver();
        assert_eq!(receiver.status(), BrowserDebugStatus::AwaitingFrame);
        send(&mut receiver, FIXTURE).unwrap();
        assert_eq!(receiver.status(), BrowserDebugStatus::Active);
        assert_eq!(receiver.session().sequence(), Some(1));
        assert_eq!(receiver.session().lines().len(), 3);
        let mut packet: Value = serde_json::from_slice(FIXTURE).unwrap();
        packet["sequence"] = json!(2);
        packet["frame"]["lines"] = json!([]);
        send(&mut receiver, &serde_json::to_vec(&packet).unwrap()).unwrap();
        assert_eq!(receiver.session().sequence(), Some(2));
        assert!(receiver.session().lines().is_empty());
    }

    #[test]
    fn bad_origins_routes_and_tokens_never_read_or_revoke_valid_session() {
        let mut receiver = receiver();
        send(&mut receiver, FIXTURE).unwrap();
        let auth = auth();
        let length = FIXTURE.len().to_string();
        let expiry = receiver.expires;
        for (field, value) in [(0, "localhost:43123"), (0, "127.0.0.1:43124"),
            (1, "null"), (1, "http://example.invalid"), (1, "http://127.0.0.1:43124"),
            (2, "Bearer wrong")] {
            let mut headers = headers(&auth, &length);
            headers[field].1 = value;
            assert_eq!(receiver.receive(&request(&headers), deadline(), |_, _| panic!("read denied body")),
                Err(BrowserDebugError::AdmissionDenied));
        }
        let headers = headers(&auth, &length);
        for (method, target, version) in [("GET", BROWSER_DEBUG_PATH, "HTTP/1.1"),
            ("POST", "/__cocos_debug/physics-2d/v1/frame?x=1", "HTTP/1.1"),
            ("POST", BROWSER_DEBUG_PATH, "HTTP/1.0")] {
            let mut req = request(&headers);
            req.method = method; req.target = target; req.version = version;
            assert_eq!(receiver.receive(&req, deadline(), |_, _| panic!("read denied body")),
                Err(BrowserDebugError::WrongRoute));
        }
        let mut req = request(&headers);
        req.peer = "192.0.2.1:54321".parse().unwrap();
        assert_eq!(receiver.receive(&req, deadline(), |_, _| panic!("read denied body")),
            Err(BrowserDebugError::AdmissionDenied));
        assert_eq!(receiver.expires, expiry);
        assert_eq!(receiver.session.sequence(), Some(1));
        assert_eq!(receiver.session.lines().len(), 3);
    }

    #[test]
    fn duplicate_ambiguous_headers_and_invalid_lengths_reject_before_body() {
        let mut receiver = receiver();
        let auth = auth();
        let length = FIXTURE.len().to_string();
        for (name, value) in [
            ("hOST", HOST), ("authorization", &auth), ("content-length", &length),
            ("Transfer-Encoding", "chunked"), ("Content-Encoding", "gzip"),
            ("Expect", "100-continue"), ("Cookie", "a=b"), ("Referer", ORIGIN),
            ("bad name", "a"), ("X-Test", "line\r\nsecond"), ("X-Test", " value"),
        ] {
            let mut headers = headers(&auth, &length);
            headers.push((name, value));
            assert_eq!(receiver.receive(&request(&headers), deadline(), |_, _| panic!("read denied body")),
                Err(BrowserDebugError::InvalidHeaders));
        }
        let oversized = "x".repeat(MAX_HEADER_BYTES);
        let mut too_large = headers(&auth, &length);
        too_large.push(("X-Large", &oversized));
        assert_eq!(receiver.receive(&request(&too_large), deadline(), |_, _| panic!("read denied body")),
            Err(BrowserDebugError::InvalidHeaders));
        let excessive = vec![("X-Test", "a"); MAX_HEADERS + 1];
        assert_eq!(receiver.receive(&request(&excessive), deadline(), |_, _| panic!("read denied body")),
            Err(BrowserDebugError::InvalidHeaders));
        let max_plus_one = (MAX_BYTES + 1).to_string();
        for value in ["", "0", "01", "-1", "+1", "1,1", "184467440737095516160", &max_plus_one] {
            let headers = headers(&auth, value);
            assert_eq!(receiver.receive(&request(&headers), deadline(), |_, _| panic!("read denied body")),
                Err(BrowserDebugError::InvalidLength));
        }
        let mut missing = headers(&auth, &length);
        missing.pop();
        assert_eq!(receiver.receive(&request(&missing), deadline(), |_, _| panic!("read denied body")),
            Err(BrowserDebugError::InvalidLength));
        assert_eq!(receiver.status(), BrowserDebugStatus::AwaitingFrame);
    }

    #[test]
    fn admitted_failure_is_terminal_and_rate_checks_precede_body() {
        for (cost, count, expected) in [(1, 8, DebugRateLimit::Frames),
            (2 * 1024 * 1024, 2, DebugRateLimit::Bytes)] {
            let mut receiver = receiver();
            send(&mut receiver, FIXTURE).unwrap();
            // Refill and exhaust at one deterministic instant ahead of the
            // real request clock; no scheduling-sensitive sleeps.
            let at = Instant::now() + Duration::from_secs(1);
            for _ in 0..count { receiver.admission.admit_bytes(at, cost).unwrap(); }
            let auth = auth();
            let headers = headers(&auth, "100");
            assert_eq!(receiver.receive(&request(&headers), deadline(), |_, _| panic!("read rate-denied body")),
                Err(BrowserDebugError::RateLimited(expected)));
            assert_eq!(receiver.status(), BrowserDebugStatus::Closed);
            assert!(receiver.session().lines().is_empty());
            assert_eq!(send(&mut receiver, FIXTURE), Err(BrowserDebugError::Closed));
        }
        let mut receiver = receiver();
        send(&mut receiver, FIXTURE).unwrap();
        assert_eq!(send(&mut receiver, FIXTURE), Err(BrowserDebugError::Packet(DebugPacketError::StaleSequence)));
        assert!(receiver.session().lines().is_empty());
    }

    #[test]
    fn deadline_body_failure_and_idle_expiry_clear_without_reopening() {
        for failure in [BrowserDebugBodyError::Truncated, BrowserDebugBodyError::Cancelled, BrowserDebugBodyError::Io] {
            let mut receiver = receiver();
            send(&mut receiver, FIXTURE).unwrap();
            let auth = auth();
            let headers = headers(&auth, "100");
            assert_eq!(receiver.receive(&request(&headers), deadline(), |_, _| Err(failure)),
                Err(BrowserDebugError::Body(failure)));
            assert_eq!(receiver.status(), BrowserDebugStatus::Closed);
            assert!(receiver.session().lines().is_empty());
        }
        let mut expired_request = receiver();
        let auth = auth();
        let headers = headers(&auth, "100");
        assert_eq!(expired_request.receive(&request(&headers), Instant::now(), |_, _| panic!("read expired body")),
            Err(BrowserDebugError::Timeout));
        assert_eq!(expired_request.status(), BrowserDebugStatus::Closed);
        for active in [false, true] {
            let mut receiver = receiver();
            if active { send(&mut receiver, FIXTURE).unwrap(); }
            let expiry = receiver.expires;
            receiver.expire_at(expiry - Duration::from_nanos(1));
            assert_ne!(receiver.status, BrowserDebugStatus::Expired);
            receiver.expire_at(expiry);
            assert_eq!(receiver.status(), BrowserDebugStatus::Expired);
            assert!(receiver.session().lines().is_empty());
            assert_eq!(send(&mut receiver, FIXTURE), Err(BrowserDebugError::Expired));
        }
    }
}
