//! Explicit single-use IPv4 loopback admission and bounded byte-stream reads.
//! Blocking operations belong to a worker, never the Inspector/UI thread.
//! The trusted launcher must supply a fresh CSPRNG token and session ID.
use std::{
    io::{self, Read},
    net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream},
    thread,
    time::{Duration, Instant},
};

use crate::application::physics_debug_session::{
    DebugPacketError, PhysicsDebugSession, MAX_BYTES,
};

const MAGIC: &[u8; 4] = b"CPD1";
const MESSAGE_TIMEOUT: Duration = Duration::from_secs(2);
const READ_POLL: Duration = Duration::from_millis(25);
const MAX_ADMISSION_WAIT: Duration = Duration::from_secs(30);

pub const DEBUG_FRAMES_PER_SECOND: u64 = 30;
pub const DEBUG_FRAME_BURST: u64 = 8;
pub const DEBUG_BYTES_PER_SECOND: u64 = 32 * 1024 * 1024;
pub const DEBUG_BYTE_BURST: u64 = 4 * 1024 * 1024;
const CREDIT_SCALE: u128 = 1_000_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DebugRateLimit {
    Frames,
    Bytes,
}

/// Integer token bucket: one unit is represented by one billion credits.
/// Nanosecond refill preserves fractional tokens without float rounding.
struct CreditBucket {
    per_second: u64,
    capacity: u128,
    available: u128,
}

impl CreditBucket {
    fn new(per_second: u64, burst: u64) -> Self {
        let capacity = u128::from(burst) * CREDIT_SCALE;
        Self { per_second, capacity, available: capacity }
    }

    fn refill(&mut self, elapsed: Duration) {
        let credits = elapsed.as_nanos().saturating_mul(u128::from(self.per_second));
        self.available = self.available.saturating_add(credits).min(self.capacity);
    }

    fn can_charge(&self, units: u64) -> bool {
        self.available >= u128::from(units) * CREDIT_SCALE
    }

    fn charge(&mut self, units: u64) {
        self.available -= u128::from(units) * CREDIT_SCALE;
    }
}

/// Independent per-connection frame and framed-byte budgets. Admit at
/// the completed header, before allocating or reading its claimed payload.
/// A denied header is terminal; no payload draining, delay or retry queue.
pub(super) struct DebugRateAdmission {
    last: Instant,
    frames: CreditBucket,
    bytes: CreditBucket,
}

impl DebugRateAdmission {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            last: now,
            frames: CreditBucket::new(DEBUG_FRAMES_PER_SECOND, DEBUG_FRAME_BURST),
            bytes: CreditBucket::new(DEBUG_BYTES_PER_SECOND, DEBUG_BYTE_BURST),
        }
    }

    fn admit(&mut self, now: Instant, payload_length: usize) -> Result<(), DebugRateLimit> {
        // The caller has already validated 1..MAX_BYTES. Charge the four
        // framing bytes as well as the announced payload, not TCP overhead.
        self.admit_bytes(now, payload_length as u64 + 4)
    }

    // HTTP has no CPD1 length prefix. Its separately bounded header
    // accounting belongs to the HTTP adapter.
    pub(super) fn admit_bytes(&mut self, now: Instant, cost: u64) -> Result<(), DebugRateLimit> {
        let elapsed = now.saturating_duration_since(self.last);
        self.last = self.last.max(now);
        self.frames.refill(elapsed);
        self.bytes.refill(elapsed);
        if !self.frames.can_charge(1) { return Err(DebugRateLimit::Frames); }
        if !self.bytes.can_charge(cost) { return Err(DebugRateLimit::Bytes); }
        // Both checks must pass before either budget is consumed.
        self.frames.charge(1);
        self.bytes.charge(cost);
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DebugTransportError {
    Cancelled,
    InvalidToken,
    InvalidWait,
    AdmissionDenied,
    Timeout,
    Truncated,
    InvalidLength,
    RateLimited(DebugRateLimit),
    Closed,
    Io(io::ErrorKind),
    Packet(DebugPacketError),
}

impl From<io::Error> for DebugTransportError {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => Self::Timeout,
            kind => Self::Io(kind),
        }
    }
}

impl From<DebugPacketError> for DebugTransportError {
    fn from(error: DebugPacketError) -> Self { Self::Packet(error) }
}

/// The listener and bearer token are single-use. No public bind address,
/// worker thread, retry loop, secret logging or persisted credentials.
pub struct LocalDebugListener {
    listener: TcpListener,
    token: [u8; 32],
    session: PhysicsDebugSession,
}

impl LocalDebugListener {
    pub fn bind(session_id: &str, token: [u8; 32]) -> Result<Self, DebugTransportError> {
        if token.iter().all(|&byte| byte == 0) {
            return Err(DebugTransportError::InvalidToken);
        }
        let mut session = PhysicsDebugSession::default();
        session.begin(session_id)?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;
        Ok(Self { listener, token, session })
    }

    pub fn address(&self) -> Result<SocketAddr, DebugTransportError> {
        Ok(self.listener.local_addr()?)
    }

    /// Consume this listener on the first admission attempt, successful or
    /// not. A fresh listener/token/session must be created for reconnect.
    pub fn accept(self, wait: Duration) -> Result<LocalDebugConnection, DebugTransportError> {
        self.accept_controlled(wait, &|| false)
    }

    pub(super) fn accept_controlled(self, wait: Duration, cancelled: &impl Fn() -> bool)
        -> Result<LocalDebugConnection, DebugTransportError> {
        if wait.is_zero() || wait > MAX_ADMISSION_WAIT {
            return Err(DebugTransportError::InvalidWait);
        }
        let deadline = Instant::now() + wait;
        let (mut stream, peer) = loop {
            check_cancelled(cancelled)?;
            let remaining = time_left(deadline)?;
            match self.listener.accept() {
                Ok(connection) => break connection,
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(remaining.min(Duration::from_millis(5)));
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                Err(error) => return Err(error.into()),
            }
        };
        // Stop listening immediately; no subsequent admission is possible.
        drop(self.listener);
        if peer.ip() != std::net::IpAddr::V4(Ipv4Addr::LOCALHOST) {
            return Err(DebugTransportError::AdmissionDenied);
        }
        stream.set_nonblocking(false)?;
        let mut preamble = [0u8; 36];
        if !read_complete_controlled(&mut stream, &mut preamble, Instant::now() + MESSAGE_TIMEOUT, cancelled)? {
            return Err(DebugTransportError::Truncated);
        }
        // Compare all token bytes; no early exit on a mismatched byte.
        // This is bearer possession, not OS peer identity or TLS.
        let different = preamble[4..].iter().zip(self.token.iter())
            .fold(0u8, |diff, (&received, &expected)| diff | (received ^ expected));
        if &preamble[..4] != MAGIC || different != 0 {
            return Err(DebugTransportError::AdmissionDenied);
        }
        check_cancelled(cancelled)?;
        Ok(LocalDebugConnection {
            stream: Some(stream), session: self.session,
            admission: DebugRateAdmission::new(Instant::now()),
        })
    }
}

/// A connection owns the latest validated frame and no unbounded queue.
/// EOF or any framing/packet error closes the stream and clears its state.
pub struct LocalDebugConnection {
    stream: Option<TcpStream>,
    session: PhysicsDebugSession,
    admission: DebugRateAdmission,
}

impl LocalDebugConnection {
    pub fn session(&self) -> &PhysicsDebugSession { &self.session }

    /// True: one frame accepted. False: clean EOF at a frame boundary.
    /// An absolute deadline covers both header and payload, not each read.
    pub fn receive(&mut self) -> Result<bool, DebugTransportError> {
        self.receive_controlled(&|| false)
    }

    pub(super) fn receive_controlled(&mut self, cancelled: &impl Fn() -> bool) -> Result<bool, DebugTransportError> {
        let result = self.receive_frame(cancelled);
        if !matches!(&result, Ok(true)) { self.disconnect(); }
        result
    }

    fn receive_frame(&mut self, cancelled: &impl Fn() -> bool) -> Result<bool, DebugTransportError> {
        check_cancelled(cancelled)?;
        let stream = self.stream.as_mut().ok_or(DebugTransportError::Closed)?;
        let deadline = Instant::now() + MESSAGE_TIMEOUT;
        let mut header = [0u8; 4];
        if !read_complete_controlled(stream, &mut header, deadline, cancelled)? { return Ok(false); }
        let length = u32::from_be_bytes(header) as usize;
        if length == 0 || length > MAX_BYTES {
            return Err(DebugTransportError::InvalidLength);
        }
        check_cancelled(cancelled)?;
        self.admission.admit(Instant::now(), length).map_err(DebugTransportError::RateLimited)?;
        let mut payload = vec![0; length];
        if !read_complete_controlled(stream, &mut payload, deadline, cancelled)? {
            return Err(DebugTransportError::Truncated);
        }
        check_cancelled(cancelled)?;
        self.session.ingest(&payload)?;
        check_cancelled(cancelled)?;
        Ok(true)
    }

    pub fn disconnect(&mut self) {
        if let Some(stream) = self.stream.take() {
            let _ = stream.shutdown(Shutdown::Both);
        }
        self.session.disconnect();
    }
}

impl Drop for LocalDebugConnection {
    fn drop(&mut self) { self.disconnect(); }
}

fn time_left(deadline: Instant) -> Result<Duration, DebugTransportError> {
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() { Err(DebugTransportError::Timeout) } else { Ok(remaining) }
}

fn check_cancelled(cancelled: &impl Fn() -> bool) -> Result<(), DebugTransportError> {
    if cancelled() { Err(DebugTransportError::Cancelled) } else { Ok(()) }
}

/// False only if EOF occurred before reading any bytes. Partial messages
/// never publish, and a slow sender cannot reset the absolute deadline.
/// Poll slices allow cancellation without sharing socket ownership.
pub(super) fn read_complete_controlled(stream: &mut TcpStream, buffer: &mut [u8], deadline: Instant,
    cancelled: &impl Fn() -> bool) -> Result<bool, DebugTransportError>
{
    let mut offset = 0;
    while offset < buffer.len() {
        check_cancelled(cancelled)?;
        let remaining = time_left(deadline)?;
        // Round sub-millisecond values up for platforms with coarse timers.
        stream.set_read_timeout(Some(remaining.min(READ_POLL).max(Duration::from_millis(1))))?;
        match stream.read(&mut buffer[offset..]) {
            Ok(0) if offset == 0 => { check_cancelled(cancelled)?; return Ok(false); }
            Ok(0) => return Err(DebugTransportError::Truncated),
            Ok(count) => offset += count,
            Err(error) if matches!(error.kind(), io::ErrorKind::Interrupted |
                io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock) => continue,
            Err(error) => return Err(error.into()),
        }
    }
    check_cancelled(cancelled)?;
    time_left(deadline)?;
    Ok(true)
}

#[cfg(test)]
fn read_complete(stream: &mut TcpStream, buffer: &mut [u8], deadline: Instant)
    -> Result<bool, DebugTransportError>
{
    read_complete_controlled(stream, buffer, deadline, &|| false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use serde_json::{Value, json};

    const ID: &str = "0123456789abcdef0123456789abcdef";
    const TOKEN: [u8; 32] = [0xab; 32];
    const FIXTURE: &[u8] = include_bytes!("../../docs/contracts/physics-debug-2d-v1.json");
    const WAIT: Duration = Duration::from_secs(2);

    fn preamble(token: [u8; 32]) -> Vec<u8> {
        [MAGIC.as_slice(), token.as_slice()].concat()
    }

    fn framed(payload: &[u8]) -> Vec<u8> {
        [(payload.len() as u32).to_be_bytes().as_slice(), payload].concat()
    }

    fn connected() -> (TcpStream, LocalDebugConnection) {
        let listener = LocalDebugListener::bind(ID, TOKEN).unwrap();
        let addr = listener.address().unwrap();
        assert_eq!(addr.ip(), std::net::IpAddr::V4(Ipv4Addr::LOCALHOST));
        assert_ne!(addr.port(), 0);
        let mut client = TcpStream::connect(addr).unwrap();
        client.write_all(&preamble(TOKEN)).unwrap();
        let connection = listener.accept(WAIT).unwrap();
        (client, connection)
    }

    #[test]
    fn loopback_fragmented_and_coalesced_frames_clear_on_empty_and_eof() {
        let (mut client, mut connection) = connected();
        let mut empty: Value = serde_json::from_slice(FIXTURE).unwrap();
        empty["sequence"] = json!(2);
        empty["frame"]["lines"] = json!([]);
        let first = framed(FIXTURE);
        let second = framed(&serde_json::to_vec(&empty).unwrap());
        // Multiple writes and one coalesced tail; TCP boundaries are not
        // message boundaries. No dependence on exact OS packet splitting.
        client.write_all(&first[..2]).unwrap();
        client.write_all(&first[2..11]).unwrap();
        client.write_all(&[&first[11..], second.as_slice()].concat()).unwrap();
        assert_eq!(connection.receive(), Ok(true));
        assert_eq!(connection.session().sequence(), Some(1));
        assert_eq!(connection.session().lines().len(), 3);
        assert_eq!(connection.receive(), Ok(true));
        assert_eq!(connection.session().sequence(), Some(2));
        assert!(connection.session().lines().is_empty());
        client.shutdown(Shutdown::Write).unwrap();
        assert_eq!(connection.receive(), Ok(false));
        assert_eq!(connection.session().sequence(), None);
        assert_eq!(connection.receive(), Err(DebugTransportError::Closed));
    }

    #[test]
    fn wrong_token_magic_and_truncated_handshake_are_denied() {
        for (bytes, expected) in [
            (preamble([0xcd; 32]), DebugTransportError::AdmissionDenied),
            ([b"BAD!".as_slice(), TOKEN.as_slice()].concat(), DebugTransportError::AdmissionDenied),
            (b"CPD1".to_vec(), DebugTransportError::Truncated),
        ] {
            let listener = LocalDebugListener::bind(ID, TOKEN).unwrap();
            let mut client = TcpStream::connect(listener.address().unwrap()).unwrap();
            client.write_all(&bytes).unwrap();
            client.shutdown(Shutdown::Write).unwrap();
            assert_eq!(listener.accept(WAIT).err(), Some(expected));
        }
        assert_eq!(LocalDebugListener::bind(ID, [0; 32]).err(), Some(DebugTransportError::InvalidToken));
        assert_eq!(LocalDebugListener::bind("invalid", TOKEN).err(),
            Some(DebugTransportError::Packet(DebugPacketError::InvalidSession)));
    }

    #[test]
    fn oversized_zero_and_truncated_frames_close_without_publishing() {
        for (bytes, expected) in [
            (0u32.to_be_bytes().to_vec(), DebugTransportError::InvalidLength),
            (((MAX_BYTES + 1) as u32).to_be_bytes().to_vec(), DebugTransportError::InvalidLength),
            (vec![0, 0], DebugTransportError::Truncated),
            (vec![0, 0, 0, 10, b'{'], DebugTransportError::Truncated),
            (vec![0, 0, 0, 10], DebugTransportError::Truncated),
        ] {
            let (mut client, mut connection) = connected();
            client.write_all(&framed(FIXTURE)).unwrap();
            assert_eq!(connection.receive(), Ok(true));
            client.write_all(&bytes).unwrap();
            client.shutdown(Shutdown::Write).unwrap();
            assert_eq!(connection.receive(), Err(expected));
            assert_eq!(connection.session().sequence(), None);
            assert!(connection.session().lines().is_empty());
        }
    }

    #[test]
    fn wrong_session_and_replayed_packet_end_connection() {
        for wrong_session in [false, true] {
            let (mut client, mut connection) = connected();
            client.write_all(&framed(FIXTURE)).unwrap();
            assert_eq!(connection.receive(), Ok(true));
            let mut packet: Value = serde_json::from_slice(FIXTURE).unwrap();
            if wrong_session { packet["session"] = json!("abcdef0123456789abcdef0123456789"); }
            client.write_all(&framed(&serde_json::to_vec(&packet).unwrap())).unwrap();
            let expected = if wrong_session { DebugPacketError::WrongSession } else { DebugPacketError::StaleSequence };
            assert_eq!(connection.receive(), Err(DebugTransportError::Packet(expected)));
            assert!(connection.session().lines().is_empty());
        }
    }

    #[test]
    fn controlled_admission_and_partial_reads_cancel_without_waiting_for_message_deadline() {
        use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
        let cancel = Arc::new(AtomicBool::new(false));
        let listener = LocalDebugListener::bind(ID, TOKEN).unwrap();
        let flag = cancel.clone();
        let waiting = thread::spawn(move || listener.accept_controlled(Duration::from_secs(30),
            &|| flag.load(Ordering::Acquire)).err());
        cancel.store(true, Ordering::Release);
        assert_eq!(waiting.join().unwrap(), Some(DebugTransportError::Cancelled));

        let listener = LocalDebugListener::bind(ID, TOKEN).unwrap();
        let mut client = TcpStream::connect(listener.address().unwrap()).unwrap();
        client.write_all(b"CPD1").unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let waiting = thread::spawn(move || listener.accept_controlled(WAIT,
            &|| flag.load(Ordering::Acquire)).err());
        thread::sleep(Duration::from_millis(60));
        cancel.store(true, Ordering::Release);
        assert_eq!(waiting.join().unwrap(), Some(DebugTransportError::Cancelled));

        for partial in [vec![0, 0], vec![0, 0, 0, 10, b'{']] {
            let (mut client, mut connection) = connected();
            client.write_all(&framed(FIXTURE)).unwrap();
            assert_eq!(connection.receive(), Ok(true));
            client.write_all(&partial).unwrap();
            let cancel = Arc::new(AtomicBool::new(false));
            let flag = cancel.clone();
            let waiting = thread::spawn(move || {
                let result = connection.receive_controlled(&|| flag.load(Ordering::Acquire));
                assert!(connection.session().lines().is_empty());
                assert_eq!(connection.session().sequence(), None);
                result
            });
            thread::sleep(Duration::from_millis(60));
            cancel.store(true, Ordering::Release);
            assert_eq!(waiting.join().unwrap(), Err(DebugTransportError::Cancelled));
        }
    }

    #[test]
    fn rate_admission_frame_burst_fractional_refill_and_no_idle_credit_accumulation() {
        let start = Instant::now();
        let mut admission = DebugRateAdmission::new(start);
        for _ in 0..DEBUG_FRAME_BURST {
            assert_eq!(admission.admit(start, 1), Ok(()));
        }
        assert_eq!(admission.admit(start, 1), Err(DebugRateLimit::Frames));
        // 30 Hz refills a fractional token at 33ms, not a whole one.
        assert_eq!(admission.admit(start + Duration::from_millis(33), 1), Err(DebugRateLimit::Frames));
        assert_eq!(admission.admit(start + Duration::from_millis(34), 1), Ok(()));
        assert_eq!(admission.admit(start + Duration::from_millis(34), 1), Err(DebugRateLimit::Frames));

        let after_idle = start + Duration::from_secs(120);
        for _ in 0..DEBUG_FRAME_BURST {
            assert_eq!(admission.admit(after_idle, 1), Ok(()));
        }
        assert_eq!(admission.admit(after_idle, 1), Err(DebugRateLimit::Frames));
    }

    #[test]
    fn rate_admission_bytes_include_header_and_rejection_does_not_charge_frames() {
        let start = Instant::now();
        let mut admission = DebugRateAdmission::new(start);
        // Exactly two payloads whose framed size sums to the byte burst.
        let payload = DEBUG_BYTE_BURST as usize / 2 - 4;
        assert!(payload <= MAX_BYTES);
        assert_eq!(admission.admit(start, payload), Ok(()));
        assert_eq!(admission.admit(start, payload), Ok(()));
        let frame_credit = admission.frames.available;
        assert_eq!(admission.admit(start, 1), Err(DebugRateLimit::Bytes));
        assert_eq!(admission.frames.available, frame_credit);
        assert_eq!(admission.bytes.available, 0);
        // At 32 MiB/s, 62.5ms refills exactly 2 MiB.
        let later = start + Duration::from_micros(62_500);
        assert_eq!(admission.admit(later, MAX_BYTES - 4), Ok(()));
        assert_eq!(admission.bytes.available, 0);
        assert_eq!(admission.admit(later, 1), Err(DebugRateLimit::Bytes));
        // One full legal wire packet, including header, fits a new bucket.
        assert_eq!(DebugRateAdmission::new(start).admit(start, MAX_BYTES), Ok(()));
    }

    #[test]
    fn rate_rejected_header_closes_real_connection_without_payload_or_decode() {
        for limit in [DebugRateLimit::Frames, DebugRateLimit::Bytes] {
            let (mut client, mut connection) = connected();
            // Deterministic exhaustion with a zero-refill bucket, so this
            // socket test is independent of OS/CI scheduling delays.
            match limit {
                DebugRateLimit::Frames => connection.admission.frames = CreditBucket::new(0, 1),
                DebugRateLimit::Bytes => connection.admission.bytes =
                    CreditBucket::new(0, (FIXTURE.len() + 4) as u64),
            }
            client.write_all(&framed(FIXTURE)).unwrap();
            assert_eq!(connection.receive(), Ok(true));
            assert_eq!(connection.session().sequence(), Some(1));
            // Send only a valid length prefix, withhold all payload bytes.
            // The required rate error (rather than timeout/parse error)
            // proves admission ran before payload read/decoding.
            client.write_all(&100u32.to_be_bytes()).unwrap();
            assert_eq!(connection.receive(), Err(DebugTransportError::RateLimited(limit)));
            assert!(connection.session().lines().is_empty());
            assert_eq!(connection.session().sequence(), None);
            assert_eq!(connection.receive(), Err(DebugTransportError::Closed));
        }
    }

    #[test]
    fn admission_wait_and_absolute_read_deadline_are_bounded() {
        let listener = LocalDebugListener::bind(ID, TOKEN).unwrap();
        assert_eq!(listener.accept(Duration::ZERO).err(), Some(DebugTransportError::InvalidWait));
        let listener = LocalDebugListener::bind(ID, TOKEN).unwrap();
        assert_eq!(listener.accept(Duration::from_millis(20)).err(), Some(DebugTransportError::Timeout));
        let (mut client, mut connection) = connected();
        client.write_all(&[0, 0]).unwrap();
        // A short direct read exercises the same deadline helper without
        // waiting for the production two-second timeout in every CI run.
        let mut header = [0u8; 4];
        let stream = connection.stream.as_mut().unwrap();
        assert_eq!(read_complete(stream, &mut header, Instant::now() + Duration::from_millis(100)),
            Err(DebugTransportError::Timeout));
        connection.disconnect();
        assert_eq!(connection.receive(), Err(DebugTransportError::Closed));
    }
}
