//! Narrow HTTP/1.1 debug-only listener. Not a general HTTP/static-file server.
//! One request per connection, no keep-alive/pipelining/upgrade/chunked input.
//! The caller owns a dedicated worker and trusted credential provisioning.
//! Never run poll_once on the UI thread.
use std::{
    collections::VecDeque,
    io::{self, Read, Write},
    net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream},
    time::{Duration, Instant},
};

use crate::application::physics_debug_session::PhysicsDebugSession;
use crate::application::physics_debug_playback::{PlaybackCommand, PlaybackError, PlaybackSnapshot};
use super::physics_debug_preview_assets::PreviewAssets;
use super::{
    physics_debug_http::{BrowserDebugBodyError, BrowserDebugError, BrowserDebugReceiver,
        BrowserDebugRequest, BrowserDebugStatus, BROWSER_PLAYBACK_PATH, MAX_HEADERS, MAX_HEADER_BYTES, REQUEST_TIMEOUT},
    physics_debug_transport::{DebugTransportError, read_complete_controlled},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserDebugServerError {
    Io(io::ErrorKind),
    Receiver(BrowserDebugError),
    Cancelled,
}

impl From<io::Error> for BrowserDebugServerError {
    fn from(error: io::Error) -> Self { Self::Io(error.kind()) }
}

/// The returned status is local handling outcome, not proof the browser
/// received the response. An unsuccessful 204 write closes the session.
#[derive(Debug, PartialEq, Eq)]
pub enum BrowserDebugPoll {
    Idle,
    Responded(u16),
    /// Control responses are not geometry acknowledgements.
    PlaybackResponded(u16),
    ResponseLost,
    Finished(BrowserDebugStatus),
}

pub const MAX_PENDING_HEADS: usize = 16;

/// Aggregate connection diagnostics only; no peer addresses, headers,
/// payloads or credentials. Counters saturate and survive session closure.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BrowserDebugConnectionStats {
    pub accepted: u64,
    pub completed_heads: u64,
    pub rejected_heads: u64,
    pub abandoned_heads: u64,
    pub expired_heads: u64,
    pub pending_heads: usize,
}

pub struct BrowserDebugHttpServer {
    listener: Option<TcpListener>,
    receiver: BrowserDebugReceiver,
    address: SocketAddr,
    assets: Option<PreviewAssets>,
    pending: VecDeque<PendingHead>,
    stats: BrowserDebugConnectionStats,
}

impl BrowserDebugHttpServer {
    /// Isolated debug-only listener. The future same-origin preview host
    /// must serve trusted page assets on this same address (or reuse the
    /// connection handler on its own bounded listener). No page is served here.
    pub fn bind(session: &str, token: [u8; 32]) -> Result<Self, BrowserDebugServerError> {
        Self::bind_inner(session, token, None, false)
    }

    pub(super) fn bind_with_assets(session: &str, token: [u8; 32], assets: PreviewAssets)
        -> Result<Self, BrowserDebugServerError>
    {
        Self::bind_inner(session, token, Some(assets), false)
    }

    /// Explicit trusted capability entry, not used by existing runtime
    /// launchers until control-capable artifact admission is implemented.
    pub(super) fn bind_with_playback(session: &str, token: [u8; 32], assets: PreviewAssets)
        -> Result<Self, BrowserDebugServerError>
    {
        Self::bind_inner(session, token, Some(assets), true)
    }

    pub(super) fn enqueue_playback(&mut self, command: PlaybackCommand) -> Result<u32, PlaybackError> {
        self.receiver.enqueue_playback(command)
    }

    pub(super) fn enqueue_playback_at(&mut self, command: PlaybackCommand, submitted: Instant) -> Result<u32, PlaybackError> {
        self.receiver.enqueue_playback_at(command, submitted)
    }

    pub(super) fn playback_snapshot(&mut self) -> Option<PlaybackSnapshot> {
        self.receiver.playback_snapshot()
    }

    fn bind_inner(session: &str, token: [u8; 32], assets: Option<PreviewAssets>, playback: bool)
        -> Result<Self, BrowserDebugServerError>
    {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let address = listener.local_addr()?;
        listener.set_nonblocking(true)?;
        let receiver = if playback {
            BrowserDebugReceiver::new_with_playback(address, session, token)
        } else { BrowserDebugReceiver::new(address, session, token) }
            .map_err(BrowserDebugServerError::Receiver)?;
        Ok(Self { listener: Some(listener), receiver, address, assets, pending: VecDeque::new(), stats: BrowserDebugConnectionStats::default() })
    }

    pub fn address(&self) -> SocketAddr { self.address }

    pub fn connection_stats(&self) -> BrowserDebugConnectionStats {
        BrowserDebugConnectionStats { pending_heads: self.pending.len(), ..self.stats }
    }

    pub fn session(&mut self) -> &PhysicsDebugSession { self.receiver.session() }

    pub fn status(&mut self) -> BrowserDebugStatus { self.receiver.status() }

    #[cfg(test)]
    pub(super) fn has_open_resources(&self) -> bool {
        self.listener.is_some() || self.assets.is_some() || !self.pending.is_empty()
    }

    pub fn close(&mut self) {
        self.listener.take();
        self.assets.take();
        self.pending.clear();
        self.receiver.close();
    }

    /// Poll up to 16 incomplete request heads without blocking on them,
    /// then process at most one completed head/body/response. Body and
    /// response use the original absolute accept deadline. Caller polls
    /// even when idle; no parallel body reader or decoded-frame queue.
    pub fn poll_once(&mut self, cancelled: &impl Fn() -> bool)
        -> Result<BrowserDebugPoll, BrowserDebugServerError>
    {
        if cancelled() {
            self.close();
            return Err(BrowserDebugServerError::Cancelled);
        }
        let status = self.receiver.status();
        if matches!(status, BrowserDebugStatus::Closed | BrowserDebugStatus::Expired) {
            self.listener.take();
            self.assets.take();
            self.pending.clear();
            return Ok(BrowserDebugPoll::Finished(status));
        }
        let Some(listener) = &self.listener else {
            return Ok(BrowserDebugPoll::Finished(BrowserDebugStatus::Closed));
        };
        // Accept a bounded batch. Chromium can preconnect unused sockets
        // before the socket carrying a module or fetch request. Never let
        // an incomplete head occupy the body-processing worker.
        let before = self.pending.len();
        self.pending.retain(|head| Instant::now() < head.deadline);
        self.stats.expired_heads = self.stats.expired_heads.saturating_add((before - self.pending.len()) as u64);
        while self.pending.len() < MAX_PENDING_HEADS {
            match listener.accept() {
                Ok((stream, peer)) => {
                    self.stats.accepted = self.stats.accepted.saturating_add(1);
                    if let Err(error) = stream.set_nonblocking(true) {
                        self.close();
                        return Err(error.into());
                    }
                    self.pending.push_back(PendingHead {
                        stream, peer, deadline: Instant::now() + REQUEST_TIMEOUT,
                        bytes: Vec::with_capacity(1024),
                    });
                }
                Err(error) if matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::Interrupted) => break,
                Err(error) => { self.close(); return Err(error.into()); }
            }
        }

        // Rotate incomplete heads; at most one body/response per poll.
        // No payload bytes are read during this readiness scan.
        for _ in 0..self.pending.len() {
            if cancelled() {
                self.close();
                return Err(BrowserDebugServerError::Cancelled);
            }
            let mut head = self.pending.pop_front().expect("pending head count");
            let state = head.advance(cancelled);
            if matches!(state, HeadState::Pending) {
                self.pending.push_back(head);
                continue;
            }
            match state {
                HeadState::Abandoned => {
                    self.stats.abandoned_heads = self.stats.abandoned_heads.saturating_add(1);
                    continue;
                }
                HeadState::Expired => {
                    self.stats.expired_heads = self.stats.expired_heads.saturating_add(1);
                    continue;
                }
                HeadState::Complete => self.stats.completed_heads = self.stats.completed_heads.saturating_add(1),
                HeadState::Rejected(_) => self.stats.rejected_heads = self.stats.rejected_heads.saturating_add(1),
                HeadState::Pending => unreachable!("handled pending head"),
            }
            if let Err(error) = head.stream.set_nonblocking(false) {
                self.close();
                return Err(error.into());
            }
            let result = match state {
                HeadState::Complete => handle_connection(&mut self.receiver, self.assets.as_ref(),
                    self.address, &mut head.stream, head.peer, &head.bytes, head.deadline, cancelled),
                HeadState::Rejected(status) => {
                    if write_response(&mut head.stream, status, head.deadline, cancelled).is_ok() {
                        BrowserDebugPoll::Responded(status)
                    } else { BrowserDebugPoll::ResponseLost }
                }
                _ => unreachable!("handled incomplete head"),
            };
            let _ = head.stream.shutdown(Shutdown::Both);
            drop(head);
            if cancelled() {
                self.close();
                return Err(BrowserDebugServerError::Cancelled);
            }
            if matches!(self.receiver.status(), BrowserDebugStatus::Closed | BrowserDebugStatus::Expired) {
                self.listener.take();
                self.assets.take();
                self.pending.clear();
            }
            return Ok(result);
        }
        if cancelled() {
            self.close();
            return Err(BrowserDebugServerError::Cancelled);
        }
        Ok(BrowserDebugPoll::Idle)
    }
}

impl Drop for BrowserDebugHttpServer {
    fn drop(&mut self) { self.close(); }
}

fn body_error(error: DebugTransportError) -> BrowserDebugBodyError {
    match error {
        DebugTransportError::Timeout => BrowserDebugBodyError::Timeout,
        DebugTransportError::Cancelled => BrowserDebugBodyError::Cancelled,
        DebugTransportError::Truncated => BrowserDebugBodyError::Truncated,
        _ => BrowserDebugBodyError::Io,
    }
}

fn handle_connection(receiver: &mut BrowserDebugReceiver, assets: Option<&PreviewAssets>, address: SocketAddr,
    stream: &mut TcpStream, peer: SocketAddr, bytes: &[u8], deadline: Instant, cancelled: &impl Fn() -> bool) -> BrowserDebugPoll
{
    let status = match parse_head(bytes, peer) {
            Ok(parsed) if parsed.method == "GET" && assets.is_some() => {
                match assets.expect("guarded assets").get(&parsed.request(), address) {
                    Ok(asset) => {
                        let header = format!("HTTP/1.1 200 OK\r\nConnection: close\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nContent-Type: {}\r\nContent-Length: {}\r\n\r\n", asset.kind.mime(), asset.bytes.len());
                        return if write_bounded(stream, header.as_bytes(), deadline, cancelled).is_ok()
                            && write_bounded(stream, &asset.bytes, deadline, cancelled).is_ok() {
                            BrowserDebugPoll::Responded(200)
                        } else {
                            BrowserDebugPoll::ResponseLost
                        };
                    }
                    Err(status) => status,
                }
            }
            Ok(parsed) if parsed.target == BROWSER_PLAYBACK_PATH => {
                return handle_playback(receiver, &parsed.request(), stream, deadline, cancelled);
            }
            Ok(parsed) => match receiver.receive(&parsed.request(), deadline, |body, limit| {
                match read_complete_controlled(stream, body, limit, cancelled) {
                    Ok(true) => Ok(()),
                    Ok(false) => Err(BrowserDebugBodyError::Truncated),
                    Err(error) => Err(body_error(error)),
                }
            }) {
                Ok(()) => 204,
                Err(error) => error.http_status(),
            },
            Err(status) => status,
    };
    // A timed-out request may have no time left for an HTTP error. Close
    // rather than extending its deadline or blocking on a slow reader.
    if write_response(stream, status, deadline, cancelled).is_ok() {
        BrowserDebugPoll::Responded(status)
    } else {
        if status == 204 { receiver.close(); }
        BrowserDebugPoll::ResponseLost
    }
}

fn handle_playback(receiver: &mut BrowserDebugReceiver, request: &BrowserDebugRequest<'_>,
    stream: &mut TcpStream, deadline: Instant, cancelled: &impl Fn() -> bool) -> BrowserDebugPoll
{
    let reply = receiver.receive_playback(request, deadline, |body, limit| {
        match read_complete_controlled(stream, body, limit, cancelled) {
            Ok(true) => Ok(()),
            Ok(false) => Err(BrowserDebugBodyError::Truncated),
            Err(error) => Err(body_error(error)),
        }
    });
    let reply = match reply {
        Ok(reply) => reply,
        Err(error) => {
            let status = error.http_status();
            return if write_response(stream, status, deadline, cancelled).is_ok() {
                BrowserDebugPoll::PlaybackResponded(status)
            } else { BrowserDebugPoll::ResponseLost };
        }
    };
    let (status, written) = match reply.body {
        Some(bytes) => {
            let header = format!("HTTP/1.1 200 OK\r\nConnection: close\r\nCache-Control: no-store\r\nContent-Type: application/json\r\nX-Content-Type-Options: nosniff\r\nContent-Length: {}\r\n\r\n", bytes.len());
            (200, write_bounded(stream, header.as_bytes(), reply.deadline, cancelled)
                .and_then(|_| write_bounded(stream, &bytes, reply.deadline, cancelled)))
        }
        None => (204, write_response(stream, 204, reply.deadline, cancelled)),
    };
    // Serialized worker: no observer sees a provisional ledger result
    // until this write succeeds and poll_once returns. Ambiguity revokes it.
    if written.is_err() {
        receiver.close();
        BrowserDebugPoll::ResponseLost
    } else { BrowserDebugPoll::PlaybackResponded(status) }
}

/// Only incomplete request heads are retained. Dropping a head closes
/// its socket without draining or allocating a body.
struct PendingHead {
    stream: TcpStream,
    peer: SocketAddr,
    deadline: Instant,
    bytes: Vec<u8>,
}

enum HeadState { Pending, Complete, Rejected(u16), Abandoned, Expired }

impl PendingHead {
    fn advance(&mut self, cancelled: &impl Fn() -> bool) -> HeadState {
        while self.bytes.len() < MAX_HEADER_BYTES {
            if cancelled() { return HeadState::Abandoned; }
            if Instant::now() >= self.deadline { return HeadState::Expired; }
            let mut byte = [0u8; 1];
            match self.stream.read(&mut byte) {
                Ok(0) => return HeadState::Abandoned,
                Ok(_) => self.bytes.push(byte[0]),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return HeadState::Pending,
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(_) => return HeadState::Abandoned,
            }
            if self.bytes.ends_with(b"\r\n\r\n") { return HeadState::Complete; }
        }
        HeadState::Rejected(431)
    }
}

#[cfg(test)]
fn read_head(stream: &mut TcpStream, deadline: Instant, cancelled: &impl Fn() -> bool)
    -> Result<Vec<u8>, u16>
{
    // Deliberately read exactly through CRLFCRLF; never prefetch the body
    // before authentication/rate admission. Bounded by raw bytes and time.
    let mut head = Vec::with_capacity(1024);
    while head.len() < MAX_HEADER_BYTES {
        let mut byte = [0u8; 1];
        match read_complete_controlled(stream, &mut byte, deadline, cancelled) {
            Ok(true) => head.push(byte[0]),
            Ok(false) | Err(DebugTransportError::Truncated) => return Err(400),
            Err(DebugTransportError::Timeout) => return Err(408),
            Err(_) => return Err(400),
        }
        if head.ends_with(b"\r\n\r\n") { return Ok(head); }
    }
    Err(431)
}

/// Strict narrow subset only. Preserve header duplicates; do not unfold,
/// merge, normalize request targets, decode escapes or accept bare LF.
fn parse_head(bytes: &[u8], peer: SocketAddr) -> Result<ParsedHead<'_>, u16> {
    let text = std::str::from_utf8(bytes).map_err(|_| 400u16)?;
    let text = text.strip_suffix("\r\n\r\n").ok_or(400u16)?;
    let mut lines = text.split("\r\n");
    let first = lines.next().ok_or(400u16)?;
    let mut parts = first.split(' ');
    let method = parts.next().ok_or(400u16)?;
    let target = parts.next().ok_or(400u16)?;
    let version = parts.next().ok_or(400u16)?;
    if parts.next().is_some() || [method, target, version].iter()
        .any(|part| part.is_empty() || !part.bytes().all(|b| (0x21..=0x7e).contains(&b))) {
        return Err(400);
    }
    let mut headers = Vec::new();
    for line in lines {
        if headers.len() == MAX_HEADERS { return Err(431); }
        let (name, value) = line.split_once(':').ok_or(400u16)?;
        // Reject whitespace before colon, obs-fold, and embedded controls.
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
            || !value.bytes().all(|b| b == b'\t' || (0x20..=0x7e).contains(&b)) {
            return Err(400);
        }
        headers.push((name, value.trim_matches([' ', '\t'])));
    }
    // Keep borrowed header values without allocating or leaking a slice:
    // the caller needs the owned vector to outlive BrowserDebugRequest.
    Ok(ParsedHead { peer, method, target, version, headers })
}

struct ParsedHead<'a> {
    peer: SocketAddr,
    method: &'a str,
    target: &'a str,
    version: &'a str,
    headers: Vec<(&'a str, &'a str)>,
}

impl ParsedHead<'_> {
    fn request(&self) -> BrowserDebugRequest<'_> {
        BrowserDebugRequest { peer: self.peer, method: self.method, target: self.target,
            version: self.version, headers: &self.headers }
    }
}

fn write_response(stream: &mut TcpStream, status: u16, deadline: Instant,
    cancelled: &impl Fn() -> bool) -> io::Result<()>
{
    let reason = match status {
        204 => "No Content", 400 => "Bad Request", 403 => "Forbidden",
        404 => "Not Found", 408 => "Request Timeout", 410 => "Gone",
        413 => "Content Too Large", 429 => "Too Many Requests",
        431 => "Request Header Fields Too Large", _ => "Bad Request",
    };
    // HTTP 204 must not contain Content-Length. Other responses have zero
    // body. No reflected request data, CORS, cookies or cacheable response.
    let length = if status == 204 { "" } else { "Content-Length: 0\r\n" };
    let response = format!("HTTP/1.1 {status} {reason}\r\nConnection: close\r\nCache-Control: no-store\r\n{length}\r\n");
    write_bounded(stream, response.as_bytes(), deadline, cancelled)
}

fn write_bounded(stream: &mut TcpStream, bytes: &[u8], deadline: Instant,
    cancelled: &impl Fn() -> bool) -> io::Result<()>
{
    let mut offset = 0;
    while offset < bytes.len() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() || cancelled() { return Err(io::ErrorKind::TimedOut.into()); }
        stream.set_write_timeout(Some(remaining.min(Duration::from_millis(25)).max(Duration::from_millis(1))))?;
        match stream.write(&bytes[offset..]) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(n) => offset += n,
            Err(error) if matches!(error.kind(), io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => continue,
            Err(error) => return Err(error),
        }
    }
    if Instant::now() >= deadline || cancelled() { return Err(io::ErrorKind::TimedOut.into()); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{thread, sync::{Arc, atomic::{AtomicBool, Ordering}}};
    use serde_json::{Value, json};

    const ID: &str = "0123456789abcdef0123456789abcdef";
    const TOKEN: [u8; 32] = [0xab; 32];
    const FIXTURE: &[u8] = include_bytes!("../../docs/contracts/physics-debug-2d-v1.json");

    fn server() -> BrowserDebugHttpServer { BrowserDebugHttpServer::bind(ID, TOKEN).unwrap() }

    fn head(address: SocketAddr, length: usize, token: &str) -> String {
        format!("POST /__cocos_debug/physics-2d/v1/frame HTTP/1.1\r\nHost: {address}\r\nOrigin: http://{address}\r\nAuthorization: Bearer {token}\r\nContent-Type: application/json\r\nContent-Length: {length}\r\n\r\n")
    }

    fn exchange(server: &mut BrowserDebugHttpServer, head: &str, body: &[u8], expected: u16) -> String {
        let mut client = TcpStream::connect(server.address()).unwrap();
        client.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        client.write_all(head.as_bytes()).unwrap();
        client.write_all(body).unwrap();
        assert_eq!(server.poll_once(&|| false).unwrap(), BrowserDebugPoll::Responded(expected));
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        assert!(response.starts_with(&format!("HTTP/1.1 {expected} ")));
        assert!(response.ends_with("\r\n\r\n"));
        assert!(response.contains("Connection: close\r\n"));
        assert!(!response.contains("Access-Control"));
        response
    }

    fn playback_server() -> BrowserDebugHttpServer {
        use crate::infrastructure::physics_debug_preview_assets::PreviewAssetKind;
        let mut assets = PreviewAssets::default();
        assets.insert("/", PreviewAssetKind::Html, b"playback fixture".to_vec()).unwrap();
        BrowserDebugHttpServer::bind_with_playback(ID, TOKEN, assets).unwrap()
    }

    fn control(server: &mut BrowserDebugHttpServer, packet: &Value, token: &str, status: u16) -> String {
        let bytes = serde_json::to_vec(packet).unwrap();
        let request = head(server.address(), bytes.len(), token).replace("/v1/frame", "/v1/playback");
        let mut client = TcpStream::connect(server.address()).unwrap();
        client.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        client.write_all(request.as_bytes()).unwrap();
        // Header-admission rejections must not consume a body. On Windows,
        // closing a socket with unread bytes can reset the connection before
        // the client observes EOF. Prove header-only rejection without
        // supplying a body; admitted protocol failures still send it.
        if !matches!(status, 403 | 404) {
            client.write_all(&bytes).unwrap();
        }
        assert_eq!(server.poll_once(&|| false).unwrap(), BrowserDebugPoll::PlaybackResponded(status));
        let mut response = String::new();
        client.read_to_string(&mut response).unwrap();
        assert!(response.starts_with(&format!("HTTP/1.1 {status} ")));
        assert!(response.contains("Cache-Control: no-store"));
        assert!(!response.contains("Access-Control"));
        response
    }

    #[test]
    fn actual_loopback_playback_is_opt_in_and_acknowledged_separately() {
        use crate::application::physics_debug_playback::PlaybackState;
        let token = "ab".repeat(32);
        let poll = json!({"version":1,"kind":"physics-playback-poll","session":ID});
        let mut disabled = server();
        let request = head(disabled.address(), FIXTURE.len(), &token);
        exchange(&mut disabled, &request, FIXTURE, 204);
        control(&mut disabled, &poll, &token, 404);
        assert!(disabled.playback_snapshot().is_none());
        assert_eq!(disabled.session().sequence(), Some(1));
        let mut server = playback_server();
        control(&mut server, &poll, &token, 404);
        assert!(server.playback_snapshot().is_none());
        let request = head(server.address(), FIXTURE.len(), &token);
        exchange(&mut server, &request, FIXTURE, 204);
        assert_eq!(server.enqueue_playback(PlaybackCommand::Pause), Ok(1));
        control(&mut server, &poll, &"cd".repeat(32), 403);
        assert_eq!(server.playback_snapshot().unwrap().state, PlaybackState::Running);
        let response = control(&mut server, &poll, &token, 200);
        let (headers, body) = response.split_once("\r\n\r\n").unwrap();
        assert!(headers.contains("Content-Type: application/json"));
        assert!(headers.contains(&format!("Content-Length: {}", body.len())));
        assert_eq!(serde_json::from_str::<Value>(body).unwrap(), json!({
            "version":1,"kind":"physics-playback-command","session":ID,"sequence":1,"command":"pause"
        }));
        assert_eq!(server.playback_snapshot().unwrap().state, PlaybackState::Running);
        let ack = json!({"version":1,"kind":"physics-playback-ack","session":ID,"sequence":1,"state":"paused","completedSteps":42});
        let response = control(&mut server, &ack, &token, 204);
        assert!(!response.contains("Content-Length"));
        assert_eq!(server.playback_snapshot().unwrap().state, PlaybackState::Paused);
        assert_eq!(server.session().sequence(), Some(1));
        assert_eq!(server.enqueue_playback(PlaybackCommand::Step), Ok(2));
        control(&mut server, &poll, &token, 200);
        let bad = json!({"version":1,"kind":"physics-playback-ack","session":ID,"sequence":2,"state":"paused","completedSteps":44});
        control(&mut server, &bad, &token, 400);
        assert_eq!(server.status(), BrowserDebugStatus::Closed);
        assert!(server.playback_snapshot().is_none());
        assert!(server.session().lines().is_empty());
        assert!(!server.has_open_resources());
    }

    #[test]
    fn actual_loopback_admits_multiple_requests_and_empty_frame() {
        let mut server = server();
        assert_eq!(server.address().ip(), std::net::IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert_eq!(server.poll_once(&|| false).unwrap(), BrowserDebugPoll::Idle);
        let token = "ab".repeat(32);
        let request = head(server.address(), FIXTURE.len(), &token);
        let response = exchange(&mut server, &request, FIXTURE, 204);
        assert!(!response.contains("Content-Length"));
        assert_eq!(server.session().sequence(), Some(1));
        assert_eq!(server.session().lines().len(), 3);
        let mut packet: Value = serde_json::from_slice(FIXTURE).unwrap();
        packet["sequence"] = json!(2);
        packet["frame"]["lines"] = json!([]);
        let bytes = serde_json::to_vec(&packet).unwrap();
        let request = head(server.address(), bytes.len(), &token);
        exchange(&mut server, &request, &bytes, 204);
        assert_eq!(server.session().sequence(), Some(2));
        assert!(server.session().lines().is_empty());
        server.close();
        assert_eq!(server.poll_once(&|| false).unwrap(), BrowserDebugPoll::Finished(BrowserDebugStatus::Closed));
    }

    #[test]
    fn denied_headers_do_not_read_body_or_revoke_session() {
        let mut server = server();
        let token = "ab".repeat(32);
        let request = head(server.address(), FIXTURE.len(), &token);
        exchange(&mut server, &request, FIXTURE, 204);
        let request = head(server.address(), 100, &"cd".repeat(32));
        exchange(&mut server, &request, &[], 403);
        let request = head(server.address(), 100, &token)
            .replace("Content-Length: 100", "Content-Length: 100\r\ncontent-length: 100");
        exchange(&mut server, &request, &[], 400);
        let request = head(server.address(), 100, &token)
            .replace("Content-Length: 100", "Content-Length: 100\r\nTransfer-Encoding: chunked");
        exchange(&mut server, &request, &[], 400);
        assert_eq!(server.session().sequence(), Some(1));
        assert_eq!(server.session().lines().len(), 3);
    }

    #[test]
    fn strict_parser_preserves_duplicates_and_rejects_ambiguous_syntax() {
        let peer = "127.0.0.1:12345".parse().unwrap();
        let valid = b"POST /path HTTP/1.1\r\nHost: a\r\nhOST:\tb \t\r\n\r\n";
        let parsed = parse_head(valid, peer).ok().unwrap();
        assert_eq!(parsed.request().headers, &[("Host", "a"), ("hOST", "b")]);
        for input in [
            "POST  /path HTTP/1.1\r\nHost: a\r\n\r\n",
            "POST /path HTTP/1.1\r\nHost : a\r\n\r\n",
            "POST /path HTTP/1.1\r\nHost: a\r\n folded\r\n\r\n",
            "POST /path HTTP/1.1\r\nHost: a\nX: b\r\n\r\n",
        ] {
            assert_eq!(parse_head(input.as_bytes(), peer).err(), Some(400));
        }
        let excessive = format!("POST /path HTTP/1.1\r\n{}\r\n", "X: a\r\n".repeat(MAX_HEADERS + 1));
        assert_eq!(parse_head(excessive.as_bytes(), peer).err(), Some(431));
    }

    #[test]
    fn actual_loopback_truncated_body_closes_session() {
        let mut server = server();
        let token = "ab".repeat(32);
        let request = head(server.address(), FIXTURE.len(), &token);
        exchange(&mut server, &request, FIXTURE, 204);
        let mut client = TcpStream::connect(server.address()).unwrap();
        client.write_all(head(server.address(), 100, &token).as_bytes()).unwrap();
        client.write_all(b"{").unwrap();
        client.shutdown(Shutdown::Write).unwrap();
        assert_eq!(server.poll_once(&|| false).unwrap(), BrowserDebugPoll::Responded(400));
        assert_eq!(server.status(), BrowserDebugStatus::Closed);
        assert!(server.session().lines().is_empty());
    }

    #[test]
    fn idle_and_partial_preconnections_do_not_block_ready_request() {
        let mut server = server();
        let silent = TcpStream::connect(server.address()).unwrap();
        let mut partial = TcpStream::connect(server.address()).unwrap();
        partial.write_all(b"POST /").unwrap();
        assert_eq!(server.poll_once(&|| false).unwrap(), BrowserDebugPoll::Idle);
        assert_eq!(server.pending.len(), 2);
        let token = "ab".repeat(32);
        let request = head(server.address(), FIXTURE.len(), &token);
        exchange(&mut server, &request, FIXTURE, 204);
        assert_eq!(server.pending.len(), 2);
        assert_eq!(server.session().sequence(), Some(1));
        // Deterministic expiry without sleep; pending heads are discarded
        // independently of the active authenticated session.
        for head in &mut server.pending { head.deadline = Instant::now(); }
        assert_eq!(server.poll_once(&|| false).unwrap(), BrowserDebugPoll::Idle);
        assert!(server.pending.is_empty());
        assert_eq!(server.session().sequence(), Some(1));
        drop(silent);
        drop(partial);
    }

    #[test]
    fn connection_diagnostics_distinguish_silent_expired_and_complete_heads() {
        let mut server = server();
        let silent = TcpStream::connect(server.address()).unwrap();
        assert_eq!(server.poll_once(&|| false).unwrap(), BrowserDebugPoll::Idle);
        assert_eq!(server.connection_stats(), BrowserDebugConnectionStats {
            accepted: 1, pending_heads: 1, ..Default::default()
        });
        server.pending[0].deadline = Instant::now();
        assert_eq!(server.poll_once(&|| false).unwrap(), BrowserDebugPoll::Idle);
        drop(silent);
        let eof = TcpStream::connect(server.address()).unwrap();
        eof.shutdown(Shutdown::Write).unwrap();
        let until = Instant::now() + Duration::from_secs(1);
        while server.connection_stats().abandoned_heads == 0 {
            assert_eq!(server.poll_once(&|| false).unwrap(), BrowserDebugPoll::Idle);
            assert!(Instant::now() < until);
            thread::sleep(Duration::from_millis(1));
        }
        let request = head(server.address(), FIXTURE.len(), &"ab".repeat(32));
        exchange(&mut server, &request, FIXTURE, 204);
        exchange(&mut server, &"X".repeat(MAX_HEADER_BYTES), &[], 431);
        server.close();
        assert_eq!(server.connection_stats(), BrowserDebugConnectionStats {
            accepted: 4, completed_heads: 1, rejected_heads: 1,
            abandoned_heads: 1, expired_heads: 1, pending_heads: 0,
        });
    }

    #[test]
    fn pending_header_pool_is_bounded_and_cancel_clears_it() {
        let mut server = server();
        let clients: Vec<_> = (0..MAX_PENDING_HEADS + 1)
            .map(|_| TcpStream::connect(server.address()).unwrap()).collect();
        assert_eq!(server.poll_once(&|| false).unwrap(), BrowserDebugPoll::Idle);
        assert_eq!(server.pending.len(), MAX_PENDING_HEADS);
        assert_eq!(server.poll_once(&|| true), Err(BrowserDebugServerError::Cancelled));
        assert!(server.pending.is_empty());
        assert_eq!(server.status(), BrowserDebugStatus::Closed);
        drop(clients);
    }

    #[test]
    fn raw_header_limit_rejects_before_body_and_preserves_session() {
        let mut server = server();
        let token = "ab".repeat(32);
        let request = head(server.address(), FIXTURE.len(), &token);
        exchange(&mut server, &request, FIXTURE, 204);
        let oversized = "X".repeat(MAX_HEADER_BYTES);
        exchange(&mut server, &oversized, &[], 431);
        assert_eq!(server.session().sequence(), Some(1));
    }

    #[test]
    fn incomplete_header_and_body_share_deadline_and_can_cancel() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (mut stream, _) = listener.accept().unwrap();
        client.write_all(b"POST /").unwrap();
        assert_eq!(read_head(&mut stream, Instant::now() + Duration::from_millis(100), &|| false), Err(408));

        let mut server = server();
        let mut client = TcpStream::connect(server.address()).unwrap();
        client.write_all(head(server.address(), 100, &"ab".repeat(32)).as_bytes()).unwrap();
        client.write_all(b"{").unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let worker = thread::spawn(move || {
            let result = server.poll_once(&|| flag.load(Ordering::Acquire));
            assert!(server.session().lines().is_empty());
            result
        });
        thread::sleep(Duration::from_millis(50));
        cancel.store(true, Ordering::Release);
        assert_eq!(worker.join().unwrap(), Err(BrowserDebugServerError::Cancelled));
    }
}
