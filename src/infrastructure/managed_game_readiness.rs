//! Game-purpose one-shot private readiness admission. No I/O or lifecycle
//! promotion here: a future trusted host transport owns both.
use std::time::{Duration, Instant};
use sha2::{Digest, Sha256};
use crate::application::managed_game_lifecycle::{GameArtifactIdentity, GameSessionId};

const FRAME_BYTES: usize = 172;
const WINDOW: Duration = Duration::from_secs(5);
const CHALLENGE_MAGIC: &[u8; 4] = b"GRC1";
const READY_MAGIC: &[u8; 4] = b"GRR1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadinessError {
    EntropyUnavailable, Consumed, Expired, InvalidFrame, ChallengeMismatch,
    SessionMismatch, ArtifactMismatch,
}

/// Non-cloneable, no Debug or secret accessor. The future transport writes
/// the challenge only to its owned private pipe, then admits a single frame.
pub struct GameReadinessAdmission {
    session: GameSessionId,
    artifact: GameArtifactIdentity,
    challenge: [u8; 32],
    issued: Instant,
    consumed: bool,
}

/// Evidence of matching private-channel response, not proof of browser
/// behavior or worker liveness. Only the trusted owner may promote it.
pub struct AdmittedGameReadiness {
    session: GameSessionId,
    artifact: GameArtifactIdentity,
    response_sha256: String,
}

impl AdmittedGameReadiness {
    pub fn session(&self) -> GameSessionId { self.session }
    pub fn artifact(&self) -> &GameArtifactIdentity { &self.artifact }
    pub(crate) fn response_sha256(&self) -> &str { &self.response_sha256 }
}

impl GameReadinessAdmission {
    pub fn new(session: GameSessionId, artifact: GameArtifactIdentity, issued: Instant)
        -> Result<Self, ReadinessError>
    {
        let mut challenge = [0; 32];
        getrandom::fill(&mut challenge).map_err(|_| ReadinessError::EntropyUnavailable)?;
        Ok(Self { session, artifact, challenge, issued, consumed: false })
    }

    /// Private pipe only; caller must not log or persist returned bytes.
    /// Does not extend the admission deadline.
    pub fn challenge_frame(&self) -> Result<[u8; FRAME_BYTES], ReadinessError> {
        if self.consumed { return Err(ReadinessError::Consumed); }
        let mut bytes = [0; FRAME_BYTES];
        bytes[..4].copy_from_slice(CHALLENGE_MAGIC);
        bytes[4..12].copy_from_slice(&self.session.get().to_be_bytes());
        bytes[12..44].copy_from_slice(&self.challenge);
        bytes[44..108].copy_from_slice(self.artifact.receipt_sha256().as_bytes());
        bytes[108..172].copy_from_slice(self.artifact.scene_sha256().as_bytes());
        Ok(bytes)
    }

    pub fn revoke(&mut self) {
        self.consumed = true;
        self.challenge.fill(0);
    }

    pub fn admit(&mut self, frame: &[u8], now: Instant)
        -> Result<AdmittedGameReadiness, ReadinessError>
    {
        if self.consumed { return Err(ReadinessError::Consumed); }
        // Consume even malformed or late frames; no retry oracle.
        let expected = self.challenge_frame()?;
        self.revoke();
        if !now.checked_duration_since(self.issued).is_some_and(|age| age < WINDOW) {
            return Err(ReadinessError::Expired);
        }
        if frame.len() != FRAME_BYTES || &frame[..4] != READY_MAGIC {
            return Err(ReadinessError::InvalidFrame);
        }
        let mismatch = frame[12..44].iter().zip(&expected[12..44])
            .fold(0u8, |diff, (a, b)| diff | (a ^ b));
        if mismatch != 0 { return Err(ReadinessError::ChallengeMismatch); }
        if frame[4..12] != expected[4..12] { return Err(ReadinessError::SessionMismatch); }
        if frame[44..] != expected[44..] { return Err(ReadinessError::ArtifactMismatch); }
        Ok(AdmittedGameReadiness { session: self.session, artifact: self.artifact.clone(),
            response_sha256: format!("{:x}", Sha256::digest(frame)) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::managed_game_lifecycle::{ManagedGameLifecycle, GameRuntimePhase};

    fn fixture(now: Instant) -> (ManagedGameLifecycle, GameReadinessAdmission) {
        let mut lifecycle = ManagedGameLifecycle::default();
        let id = lifecycle.begin().unwrap();
        let artifact = GameArtifactIdentity::new(&"a".repeat(64), &"b".repeat(64)).unwrap();
        lifecycle.stage_verified(id, artifact.clone()).unwrap();
        let admission = GameReadinessAdmission::new(id, artifact, now).unwrap();
        (lifecycle, admission)
    }

    fn response(admission: &GameReadinessAdmission) -> [u8; FRAME_BYTES] {
        let mut bytes = admission.challenge_frame().unwrap();
        bytes[..4].copy_from_slice(READY_MAGIC);
        bytes
    }

    #[test]
    fn exact_frame_is_one_shot_and_does_not_promote_owner() {
        let now = Instant::now();
        let (mut owner, mut admission) = fixture(now);
        let ready = response(&admission);
        let evidence = admission.admit(&ready, now).unwrap();
        assert_eq!(owner.phase(), Some(GameRuntimePhase::Starting));
        assert_eq!(evidence.session(), owner.session().unwrap());
        owner.runtime_ready(evidence.session(), evidence.artifact()).unwrap();
        assert_eq!(owner.phase(), Some(GameRuntimePhase::Running));
        assert_eq!(admission.admit(&ready, now).err(), Some(ReadinessError::Consumed));
        assert_eq!(admission.challenge_frame().err(), Some(ReadinessError::Consumed));
    }

    #[test]
    fn malformed_wrong_session_challenge_and_artifact_consume_admission() {
        let now = Instant::now();
        for (offset, error) in [(0, ReadinessError::InvalidFrame),
            (11, ReadinessError::SessionMismatch), (12, ReadinessError::ChallengeMismatch),
            (44, ReadinessError::ArtifactMismatch), (108, ReadinessError::ArtifactMismatch)] {
            let (owner, mut admission) = fixture(now);
            let mut ready = response(&admission);
            ready[offset] ^= 1;
            assert_eq!(admission.admit(&ready, now).err(), Some(error));
            assert_eq!(admission.admit(&ready, now).err(), Some(ReadinessError::Consumed));
            assert_eq!(owner.phase(), Some(GameRuntimePhase::Starting));
        }
        let (_, mut admission) = fixture(now);
        let ready = response(&admission);
        assert_eq!(admission.admit(&ready[..171], now).err(), Some(ReadinessError::InvalidFrame));
        let (_, mut admission) = fixture(now);
        let mut ready = response(&admission).to_vec();
        ready.push(0);
        assert_eq!(admission.admit(&ready, now).err(), Some(ReadinessError::InvalidFrame));
    }

    // Deliberately codec-only. The peer is a pinned trusted test script,
    // never a production runtime host; no lifecycle readiness is inferred.
    #[test]
    #[ignore = "requires pinned Engine readiness codec and actual Node executable"]
    fn actual_engine_readiness_private_pipe() {
        use std::{io::{Read, Write}, path::PathBuf, process::{Command, Stdio}};
        use crate::infrastructure::{host_process::wait_controlled, web_compilation::read_plain};

        let path = |name: &str| PathBuf::from(std::env::var_os(name).expect(name));
        let engine = path("COCOS_MANAGED_GAME_ENGINE");
        let node = path("COCOS_MANAGED_GAME_NODE");
        assert!(engine.is_absolute() && engine.is_dir());
        assert!(node.is_absolute() && node.is_file());
        let script = engine.join("scripts/managed-game/readiness-wire.probe.mjs");
        assert!(script.is_file(), "Missing actual Engine readiness codec probe");
        let contract = read_plain(&engine.join("docs/contracts/managed-game-private-readiness-v1.md"), 16 * 1024).unwrap();
        let actual = std::str::from_utf8(&contract).unwrap().replace("\r\n", "\n");
        let expected = include_str!("../../docs/contracts/managed-game-private-readiness-v1.md").replace("\r\n", "\n");
        assert!(actual == expected, "Managed game readiness contract drift");

        // Fixed small write into a fresh private stdin; trusted probe has no
        // descendants. Never print, persist or pass candidate bytes in argv/env.
        // Reap before reading the capped response; a flooded pipe times out
        // rather than buffering unbounded data. No production I/O guarantee.
        let exchange = |input: &[u8]| {
            let mut child = Command::new(&node).arg(&script).current_dir(&engine)
                .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null())
                .env_remove("NODE_OPTIONS").env_remove("NODE_PATH")
                .spawn().expect("Start trusted readiness codec probe");
            let write = child.stdin.take().ok_or(std::io::ErrorKind::BrokenPipe)
                .and_then(|mut stdin| stdin.write_all(input).map_err(|e| e.kind()));
            if write.is_err() {
                let _ = child.kill();
                let _ = child.wait();
                panic!("Private challenge write failed");
            }
            let status = wait_controlled(&mut child, None, WINDOW, "Readiness codec probe")
                .expect("Readiness codec probe failed to exit within deadline");
            let mut bytes = Vec::with_capacity(FRAME_BYTES + 1);
            child.stdout.take().expect("Missing private stdout")
                .take((FRAME_BYTES + 1) as u64).read_to_end(&mut bytes)
                .expect("Private readiness response read failed");
            (status.success(), bytes)
        };

        let (owner, mut admission) = fixture(Instant::now());
        let challenge = admission.challenge_frame().unwrap();
        let (ok, reply) = exchange(&challenge);
        assert!(ok && reply.len() == FRAME_BYTES, "Invalid private response framing");
        let evidence = admission.admit(&reply, Instant::now()).expect("Actual Node response rejected");
        assert_eq!(evidence.session(), owner.session().unwrap());
        assert_eq!(owner.phase(), Some(GameRuntimePhase::Starting));
        assert!(owner.ready_artifact().is_none(), "Codec probe cannot authorize Running");
        assert_eq!(admission.admit(&reply, Instant::now()).err(), Some(ReadinessError::Consumed));

        let (_, mut fresh) = fixture(Instant::now());
        assert_eq!(fresh.admit(&reply, Instant::now()).err(), Some(ReadinessError::ChallengeMismatch));

        // Actual Node parser rejects truncated, trailing and wrong-purpose
        // input, with no response bytes, even when the challenge is otherwise valid.
        let mut trailing = challenge.to_vec();
        trailing.push(0);
        let mut wrong = challenge;
        wrong[..4].copy_from_slice(b"CDB1");
        for input in [&challenge[..FRAME_BYTES - 1], trailing.as_slice(), wrong.as_slice()] {
            let (ok, reply) = exchange(input);
            assert!(!ok && reply.is_empty(), "Malformed challenge produced a response");
        }
    }

    #[test]
    fn deadline_revocation_and_cross_launch_replay_fail_closed() {
        let now = Instant::now();
        let (_, mut admission) = fixture(now);
        let ready = response(&admission);
        assert_eq!(admission.admit(&ready, now + WINDOW).err(), Some(ReadinessError::Expired));
        let (_, mut admission) = fixture(now);
        let ready = response(&admission);
        assert_eq!(admission.admit(&ready, now - Duration::from_millis(1)).err(), Some(ReadinessError::Expired));
        let (_, mut admission) = fixture(now);
        let ready = response(&admission);
        admission.revoke();
        assert_eq!(admission.admit(&ready, now).err(), Some(ReadinessError::Consumed));
        let (_, mut fresh) = fixture(now);
        assert_eq!(fresh.admit(&ready, now).err(), Some(ReadinessError::ChallengeMismatch));
        let (_, mut timely) = fixture(now);
        let ready = response(&timely);
        assert!(timely.admit(&ready, now + WINDOW - Duration::from_millis(1)).is_ok());
    }
}
