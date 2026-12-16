//! Managed Camera persistent host control. The lease is a liveness hint in a
//! trusted private directory, not a remote credential or OS containment.
use std::{fs, io::Write, path::{Path, PathBuf}, time::{Duration, Instant}};
use serde::Deserialize;
use crate::application::managed_game_lifecycle::{GameArtifactIdentity, GameSessionId};
use super::{managed_game_readiness::AdmittedGameReadiness, web_compilation::read_plain};

const PERIOD: Duration = Duration::from_millis(400);
const MAX_SEQUENCE: u64 = 9_007_199_254_740_991;
const MAX_EVIDENCE_BYTES: u64 = 1024;

pub(super) struct LeaseWriter {
    control: PathBuf,
    sequence: u64,
    last_pulse: Option<Instant>,
}

impl LeaseWriter {
    pub(super) fn new(control: &Path) -> Self {
        Self { control: control.into(), sequence: 0, last_pulse: None }
    }

    /// Atomic replacement on the same filesystem. Never remove the old
    /// pulse first; failure terminates the worker rather than extending lease.
    pub(super) fn pulse_if_due(&mut self, now: Instant) -> Result<(), String> {
        if let Some(last) = self.last_pulse {
            let elapsed = now.checked_duration_since(last).ok_or("Nonmonotonic lease clock")?;
            if elapsed < PERIOD { return Ok(()); }
        }
        let sequence = self.sequence.checked_add(1).filter(|v| *v <= MAX_SEQUENCE)
            .ok_or("Runtime lease exhausted")?;
        let next = self.control.join("lease-next");
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&next)
            .map_err(|_| "Cannot create runtime lease pulse")?;
        file.write_all(sequence.to_string().as_bytes()).map_err(|_| "Cannot write runtime lease pulse")?;
        drop(file);
        fs::rename(&next, self.control.join("lease")).map_err(|_| "Cannot replace runtime lease pulse")?;
        self.sequence = sequence;
        self.last_pulse = Some(now);
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ShutdownEvidence {
    version: u32,
    kind: String,
    session: String,
    receipt_sha256: String,
    scene_sha256: String,
    readiness_sha256: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct ScopeCleanupEvidence {
    version: u32,
    kind: String,
    session: String,
    receipt_sha256: String,
    scene_sha256: String,
    readiness_sha256: String,
    direct_child_exited: bool,
    subtree_empty: bool,
    scope_removed: bool,
}

/// Retains only the digest of an actually admitted GRR1, not its raw bytes.
/// Caller must independently establish Stop intent, clean child exit and
/// reader Join before consuming this binding. The parser alone is no proof.
pub(super) struct ShutdownBinding {
    session: GameSessionId,
    artifact: GameArtifactIdentity,
    response_sha256: String,
}

impl ShutdownBinding {
    pub(super) fn from_admitted(ready: &AdmittedGameReadiness) -> Self {
        Self { session: ready.session(), artifact: ready.artifact().clone(),
            response_sha256: ready.response_sha256().into() }
    }

    pub(super) fn confirm(self, control: &Path) -> Result<(), String> {
        let bytes = read_plain(&control.join("shutdown-confirmed.json"), MAX_EVIDENCE_BYTES)
            .map_err(|_| "Missing or invalid shutdown evidence file")?;
        let evidence: ShutdownEvidence = serde_json::from_slice(&bytes)
            .map_err(|_| "Invalid shutdown evidence encoding")?;
        if evidence.version != 1 || evidence.kind != "managed-game-paused-and-closed"
            || evidence.session != self.session.get().to_string()
            || evidence.receipt_sha256 != self.artifact.receipt_sha256()
            || evidence.scene_sha256 != self.artifact.scene_sha256()
            || evidence.readiness_sha256 != self.response_sha256 {
            return Err("Shutdown evidence binding mismatch".into());
        }
        Ok(())
    }
}

/// Separate binding for crash cleanup, never a successful shutdown ACK.
/// Caller must first admit actual crash observation, direct Node exit 1,
/// private reader Join and absence of Stop/ACK. No reset capability.
pub(super) struct ScopeCleanupBinding(ShutdownBinding);

impl ScopeCleanupBinding {
    pub(super) fn from_admitted(ready: &AdmittedGameReadiness) -> Self {
        Self(ShutdownBinding::from_admitted(ready))
    }

    pub(super) fn confirm(self, control: &Path) -> Result<(), String> {
        let bytes = read_plain(&control.join("scope-cleanup-confirmed.json"), MAX_EVIDENCE_BYTES)
            .map_err(|_| "Missing or invalid scope cleanup evidence file")?;
        let evidence: ScopeCleanupEvidence = serde_json::from_slice(&bytes)
            .map_err(|_| "Invalid scope cleanup evidence encoding")?;
        let binding = self.0;
        if evidence.version != 1 || evidence.kind != "managed-game-linux-scope-cleaned-after-crash"
            || evidence.session != binding.session.get().to_string()
            || evidence.receipt_sha256 != binding.artifact.receipt_sha256()
            || evidence.scene_sha256 != binding.artifact.scene_sha256()
            || evidence.readiness_sha256 != binding.response_sha256
            || !evidence.direct_child_exited || !evidence.subtree_empty || !evidence.scope_removed {
            return Err("Scope cleanup evidence binding mismatch".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::managed_game_lifecycle::ManagedGameLifecycle;
    use crate::infrastructure::{host_process::RunDirectory, managed_game_readiness::GameReadinessAdmission};
    use sha2::{Digest, Sha256};
    use serde_json::json;

    #[test]
    fn lease_is_atomic_monotonic_and_rate_limited() {
        let run = RunDirectory::create().unwrap();
        let mut lease = LeaseWriter::new(&run.0);
        let now = Instant::now();
        lease.pulse_if_due(now).unwrap();
        assert_eq!(fs::read_to_string(run.0.join("lease")).unwrap(), "1");
        lease.pulse_if_due(now + Duration::from_millis(399)).unwrap();
        assert_eq!(fs::read_to_string(run.0.join("lease")).unwrap(), "1");
        lease.pulse_if_due(now + PERIOD).unwrap();
        assert_eq!(fs::read_to_string(run.0.join("lease")).unwrap(), "2");
        assert!(!run.0.join("lease-next").exists());
        assert!(lease.pulse_if_due(now).is_err());
        fs::write(run.0.join("lease-next"), "occupied").unwrap();
        assert!(lease.pulse_if_due(now + PERIOD * 2).is_err());
        assert_eq!(fs::read_to_string(run.0.join("lease")).unwrap(), "2");
        fs::remove_file(run.0.join("lease-next")).unwrap();
        lease.sequence = MAX_SEQUENCE;
        assert!(lease.pulse_if_due(now + PERIOD * 2).is_err());
    }

    #[test]
    fn scope_cleanup_evidence_requires_exact_identity_and_all_cleanup_facts() {
        let mut owner = ManagedGameLifecycle::default();
        let id = owner.begin().unwrap();
        let artifact = GameArtifactIdentity::new(&"a".repeat(64), &"b".repeat(64)).unwrap();
        let now = Instant::now();
        let mut admission = GameReadinessAdmission::new(id, artifact.clone(), now).unwrap();
        let mut frame = admission.challenge_frame().unwrap();
        frame[..4].copy_from_slice(b"GRR1");
        let ready = admission.admit(&frame, now).unwrap();
        let run = RunDirectory::create().unwrap();
        let path = run.0.join("scope-cleanup-confirmed.json");
        let binding = || ScopeCleanupBinding::from_admitted(&ready);
        assert!(binding().confirm(&run.0).is_err());
        let expected = json!({"version":1,"kind":"managed-game-linux-scope-cleaned-after-crash",
            "session":id.get().to_string(),"receiptSha256":artifact.receipt_sha256(),
            "sceneSha256":artifact.scene_sha256(),"readinessSha256":format!("{:x}", Sha256::digest(frame)),
            "directChildExited":true,"subtreeEmpty":true,"scopeRemoved":true});
        fs::write(&path, serde_json::to_vec(&expected).unwrap()).unwrap();
        binding().confirm(&run.0).unwrap();
        for (field, value) in [("version", json!(2)), ("kind", json!("managed-game-paused-and-closed")),
            ("session", json!("01")), ("receiptSha256", json!("c".repeat(64))),
            ("sceneSha256", json!("c".repeat(64))), ("readinessSha256", json!("c".repeat(64))),
            ("directChildExited", json!(false)), ("subtreeEmpty", json!(false)), ("scopeRemoved", json!(false)),
            ("extra", json!(true))] {
            let mut bad = expected.clone();
            bad[field] = value;
            fs::write(&path, serde_json::to_vec(&bad).unwrap()).unwrap();
            assert!(binding().confirm(&run.0).is_err(), "{field}");
        }
        let mut missing = expected.clone();
        missing.as_object_mut().unwrap().remove("scopeRemoved");
        fs::write(&path, serde_json::to_vec(&missing).unwrap()).unwrap();
        assert!(binding().confirm(&run.0).is_err());
        fs::write(&path, vec![b' '; MAX_EVIDENCE_BYTES as usize + 1]).unwrap();
        assert!(binding().confirm(&run.0).is_err());
        let duplicate = serde_json::to_string(&expected).unwrap().replacen('{', "{\"version\":1,", 1);
        fs::write(&path, duplicate).unwrap();
        assert!(binding().confirm(&run.0).is_err());
        fs::write(&path, serde_json::to_vec(&expected).unwrap()).unwrap();
        let mut fresh = GameReadinessAdmission::new(id, artifact, now).unwrap();
        let mut other = fresh.challenge_frame().unwrap();
        other[..4].copy_from_slice(b"GRR1");
        let different = fresh.admit(&other, now).unwrap();
        assert!(ScopeCleanupBinding::from_admitted(&different).confirm(&run.0).is_err());
        #[cfg(unix)]
        {
            let target = run.0.join("other.json");
            fs::rename(&path, &target).unwrap();
            std::os::unix::fs::symlink(target, &path).unwrap();
            assert!(binding().confirm(&run.0).is_err());
        }
    }

    #[test]
    fn shutdown_evidence_binds_exact_admitted_response_and_rejects_replay() {
        let mut owner = ManagedGameLifecycle::default();
        let id = owner.begin().unwrap();
        let artifact = GameArtifactIdentity::new(&"a".repeat(64), &"b".repeat(64)).unwrap();
        let now = Instant::now();
        let mut admission = GameReadinessAdmission::new(id, artifact.clone(), now).unwrap();
        let mut frame = admission.challenge_frame().unwrap();
        frame[..4].copy_from_slice(b"GRR1");
        let ready = admission.admit(&frame, now).unwrap();
        let run = RunDirectory::create().unwrap();
        let path = run.0.join("shutdown-confirmed.json");
        let binding = || ShutdownBinding::from_admitted(&ready);
        assert!(binding().confirm(&run.0).is_err());
        let expected = json!({"version":1,"kind":"managed-game-paused-and-closed",
            "session":id.get().to_string(),"receiptSha256":artifact.receipt_sha256(),
            "sceneSha256":artifact.scene_sha256(),
            "readinessSha256":format!("{:x}", Sha256::digest(frame))});
        fs::write(&path, serde_json::to_vec(&expected).unwrap()).unwrap();
        binding().confirm(&run.0).unwrap();
        for (field, value) in [("version", json!(2)), ("kind", json!("other")),
            ("session", json!("01")), ("receiptSha256", json!("c".repeat(64))),
            ("sceneSha256", json!("c".repeat(64))), ("readinessSha256", json!("c".repeat(64))),
            ("extra", json!(true))] {
            let mut bad = expected.clone();
            bad[field] = value;
            fs::write(&path, serde_json::to_vec(&bad).unwrap()).unwrap();
            assert!(binding().confirm(&run.0).is_err());
        }
        fs::write(&path, vec![b' '; MAX_EVIDENCE_BYTES as usize + 1]).unwrap();
        assert!(binding().confirm(&run.0).is_err());
        fs::write(&path, serde_json::to_vec(&expected).unwrap()).unwrap();
        let mut fresh = GameReadinessAdmission::new(id, artifact, now).unwrap();
        let mut other = fresh.challenge_frame().unwrap();
        other[..4].copy_from_slice(b"GRR1");
        let different = fresh.admit(&other, now).unwrap();
        assert!(ShutdownBinding::from_admitted(&different).confirm(&run.0).is_err());
    }
}
