//! Managed game runtime ownership policy, independent of egui, processes,
//! filesystem and the physics diagnostic protocol.
//! The trusted adapter verifies artifacts, authenticates readiness,
//! owns cleanup and reports join completion. This ledger is not that proof.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameSessionId(u64);

impl GameSessionId {
    pub fn get(self) -> u64 { self.0 }
}

/// One immutable capture of the live Engine canvas. Visibility is controlled
/// by the owning session and its authenticated Running state.
#[derive(Clone)]
pub(crate) struct CameraFrame {
    pub session: GameSessionId,
    /// Zero denotes the initial PNG. Subsequent values are sampled just
    /// before capture from the running Engine's Director.
    pub director_frame: u64,
    /// Scene-only pose acknowledgement; Game Camera frames carry None.
    pub scene_pose_revision:Option<u64>,
    pub size: [usize; 2],
    pub rgba: std::sync::Arc<Vec<u8>>,
    /// Private fixture-only capture measurement; not part of production wire format.
    #[cfg(test)]
    pub projection: Option<serde_json::Value>,
}

/// Identity of a verified game-purpose receipt and independently captured
/// scene export. Hash syntax alone proves neither integrity nor readiness.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameArtifactIdentity {
    receipt_sha256: String,
    scene_sha256: String,
}

impl GameArtifactIdentity {
    pub fn new(receipt_sha256: &str, scene_sha256: &str) -> Result<Self, GameSessionError> {
        fn valid(value: &str) -> bool {
            value.len() == 64 && value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        }
        if !valid(receipt_sha256) || !valid(scene_sha256) {
            return Err(GameSessionError::InvalidDigest);
        }
        Ok(Self { receipt_sha256: receipt_sha256.into(), scene_sha256: scene_sha256.into() })
    }

    pub fn receipt_sha256(&self) -> &str { &self.receipt_sha256 }
    pub fn scene_sha256(&self) -> &str { &self.scene_sha256 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameRuntimePhase { Building, Starting, Running, Stopping }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameFailure {
    Build, Launch, Protocol, ArtifactMismatch, UnexpectedExit, Cleanup, WorkerPanicked,
    OwnerLeaseExpired, RendererAsset,
}

/// Adapter-confirmed shutdown results. Immediate stop is never equivalent
/// to confirmed Engine cleanup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameShutdownOutcome {
    CancelledBeforeLaunch,
    CooperativeConfirmed,
    ImmediateStopped,
    /// Narrow verified game pause, stable frames and clean browser close.
    /// Does not assert Engine resource destruction or gameplay shutdown hooks.
    PauseAndCloseConfirmed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameTerminal {
    Stopped(GameShutdownOutcome),
    Failed(GameFailure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameSessionError {
    Busy, Quarantined, StaleSession, InvalidTransition, InvalidDigest, ArtifactMismatch, IdExhausted,
}

/// A completed worker Join is not proof of resource cleanup. Keep the
/// reservation blocked when explicit cleanup uncertainty is reported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameCleanupQuarantine {
    pub session: GameSessionId,
    pub reason: GameFailure,
    pub initial_failure: Option<GameFailure>,
}

fn cleanup_uncertain(failure: GameFailure) -> bool {
    matches!(failure, GameFailure::Cleanup | GameFailure::WorkerPanicked)
}

struct ActiveSession {
    id: GameSessionId,
    phase: GameRuntimePhase,
    artifact: Option<GameArtifactIdentity>,
    failure: Option<GameFailure>,
    cleanup_uncertainty: Option<GameFailure>,
}

/// One owner, one active reservation. All events carry the session ID;
/// no old worker event can update or release a replacement session.
#[derive(Default)]
pub struct ManagedGameLifecycle {
    last_id: u64,
    active: Option<ActiveSession>,
    quarantine: Option<GameCleanupQuarantine>,
    last_terminal: Option<(GameSessionId, GameTerminal)>,
}

impl ManagedGameLifecycle {
    pub fn busy(&self) -> bool { self.active.is_some() || self.quarantine.is_some() }
    pub fn quarantine(&self) -> Option<GameCleanupQuarantine> { self.quarantine }
    pub fn session(&self) -> Option<GameSessionId> { self.active.as_ref().map(|s| s.id) }
    pub fn phase(&self) -> Option<GameRuntimePhase> { self.active.as_ref().map(|s| s.phase) }
    pub fn last_terminal(&self) -> Option<(GameSessionId, GameTerminal)> { self.last_terminal }

    /// Reserve before starting the adapter, after app-level admission.
    /// If spawning fails, the owner completes the reservation with a
    /// Launch failure only after proving no worker/child was created.
    pub fn begin(&mut self) -> Result<GameSessionId, GameSessionError> {
        if self.quarantine.is_some() { return Err(GameSessionError::Quarantined); }
        if self.busy() { return Err(GameSessionError::Busy); }
        let next = self.last_id.checked_add(1).ok_or(GameSessionError::IdExhausted)?;
        let id = GameSessionId(next);
        self.last_id = next;
        self.last_terminal = None;
        self.active = Some(ActiveSession {
            id, phase: GameRuntimePhase::Building, artifact: None, failure: None,
            cleanup_uncertainty: None,
        });
        Ok(id)
    }

    fn active_mut(&mut self, id: GameSessionId) -> Result<&mut ActiveSession, GameSessionError> {
        self.active.as_mut().filter(|s| s.id == id).ok_or(GameSessionError::StaleSession)
    }

    /// Trusted adapter only: exact immutable game artifacts verified,
    /// including independent scene comparison. No diagnostic receipt.
    pub fn stage_verified(&mut self, id: GameSessionId, artifact: GameArtifactIdentity)
        -> Result<(), GameSessionError>
    {
        let active = self.active_mut(id)?;
        if active.phase != GameRuntimePhase::Building { return Err(GameSessionError::InvalidTransition); }
        active.artifact = Some(artifact);
        active.phase = GameRuntimePhase::Starting;
        Ok(())
    }

    /// Trusted adapter only: authenticated, session-bound game boot
    /// confirmation for this exact artifact (not just process launch or
    /// physics geometry). Mismatch is terminal intent, not a retry.
    pub fn runtime_ready(&mut self, id: GameSessionId, artifact: &GameArtifactIdentity)
        -> Result<(), GameSessionError>
    {
        let active = self.active_mut(id)?;
        if active.phase != GameRuntimePhase::Starting { return Err(GameSessionError::InvalidTransition); }
        if active.artifact.as_ref() != Some(artifact) {
            active.failure = Some(GameFailure::ArtifactMismatch);
            active.phase = GameRuntimePhase::Stopping;
            return Err(GameSessionError::ArtifactMismatch);
        }
        active.phase = GameRuntimePhase::Running;
        Ok(())
    }

    /// A confirmed artifact is eligible only while the owner is Running.
    /// The real adapter must independently revoke transport/input on Stop.
    pub fn ready_artifact(&self) -> Option<&GameArtifactIdentity> {
        self.active.as_ref().filter(|s| s.phase == GameRuntimePhase::Running)?.artifact.as_ref()
    }

    /// Idempotent Stop intent. true means first request; no join, cleanup
    /// confirmation or reservation release follows from this call alone.
    pub fn request_stop(&mut self, id: GameSessionId) -> Result<bool, GameSessionError> {
        let active = self.active_mut(id)?;
        if active.phase == GameRuntimePhase::Stopping { return Ok(false); }
        active.phase = GameRuntimePhase::Stopping;
        Ok(true)
    }

    /// Failure revokes readiness and preserves the first failure through
    /// cleanup. Even if fallback succeeds, the session remains failed.
    pub fn report_failure(&mut self, id: GameSessionId, failure: GameFailure)
        -> Result<(), GameSessionError>
    {
        let active = self.active_mut(id)?;
        active.failure.get_or_insert(failure);
        if cleanup_uncertain(failure) { active.cleanup_uncertainty.get_or_insert(failure); }
        active.phase = GameRuntimePhase::Stopping;
        Ok(())
    }

    /// Owner-only completion boundary: call after worker cleanup and Join
    /// have finished, or after a spawn failure with no worker/child.
    /// A join panic is a completed join, not successful cleanup. This
    /// method must never be used to force-release a still-running worker.
    pub fn worker_joined(&mut self, id: GameSessionId,
        result: Result<GameShutdownOutcome, GameFailure>) -> Result<GameTerminal, GameSessionError>
    {
        let active = self.active_mut(id)?;
        let uncertainty = match result {
            Err(error) if cleanup_uncertain(error) => Some(error),
            _ => active.cleanup_uncertainty,
        };
        let quarantine = uncertainty.map(|reason| GameCleanupQuarantine {
            session: id, reason, initial_failure: active.failure,
        });
        let terminal = match result {
            _ if uncertainty.is_some() => GameTerminal::Failed(uncertainty.expect("cleanup uncertainty")),
            Err(error) => GameTerminal::Failed(error),
            Ok(_) if active.failure.is_some() => GameTerminal::Failed(active.failure.expect("recorded failure")),
            Ok(outcome) if active.phase == GameRuntimePhase::Stopping => GameTerminal::Stopped(outcome),
            Ok(_) => GameTerminal::Failed(GameFailure::UnexpectedExit),
        };
        self.active = None;
        // No reset API: only a future owner with independently verified
        // cleanup may lift this quarantine. Stop or stale events cannot.
        self.quarantine = quarantine;
        self.last_terminal = Some((id, terminal));
        Ok(terminal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn artifact() -> GameArtifactIdentity {
        GameArtifactIdentity::new(&"a".repeat(64), &"b".repeat(64)).unwrap()
    }

    #[test]
    fn ready_requires_verified_stage_and_exact_boot_identity() {
        let mut owner = ManagedGameLifecycle::default();
        let id = owner.begin().unwrap();
        let proof = artifact();
        assert_eq!(owner.phase(), Some(GameRuntimePhase::Building));
        assert_eq!(owner.runtime_ready(id, &proof), Err(GameSessionError::InvalidTransition));
        assert!(owner.ready_artifact().is_none());
        owner.stage_verified(id, proof.clone()).unwrap();
        assert_eq!(owner.phase(), Some(GameRuntimePhase::Starting));
        assert!(owner.ready_artifact().is_none());
        owner.runtime_ready(id, &proof).unwrap();
        assert_eq!(owner.phase(), Some(GameRuntimePhase::Running));
        assert_eq!(owner.ready_artifact(), Some(&proof));
        assert_eq!(owner.stage_verified(id, proof), Err(GameSessionError::InvalidTransition));
    }

    #[test]
    fn stop_at_every_phase_revokes_readiness_but_reserves_until_join() {
        for phase in [GameRuntimePhase::Building, GameRuntimePhase::Starting, GameRuntimePhase::Running] {
            let mut owner = ManagedGameLifecycle::default();
            let id = owner.begin().unwrap();
            let proof = artifact();
            if phase != GameRuntimePhase::Building { owner.stage_verified(id, proof.clone()).unwrap(); }
            if phase == GameRuntimePhase::Running { owner.runtime_ready(id, &proof).unwrap(); }
            assert_eq!(owner.phase(), Some(phase));
            assert_eq!(owner.request_stop(id), Ok(true));
            assert_eq!(owner.request_stop(id), Ok(false));
            assert!(owner.ready_artifact().is_none());
            assert!(owner.busy());
            assert_eq!(owner.begin(), Err(GameSessionError::Busy));
            assert_eq!(owner.runtime_ready(id, &proof), Err(GameSessionError::InvalidTransition));
            assert_eq!(owner.stage_verified(id, proof), Err(GameSessionError::InvalidTransition));
            assert_eq!(owner.last_terminal(), None);
            let outcome = if phase == GameRuntimePhase::Building {
                GameShutdownOutcome::CancelledBeforeLaunch
            } else { GameShutdownOutcome::ImmediateStopped };
            assert_eq!(owner.worker_joined(id, Ok(outcome)), Ok(GameTerminal::Stopped(outcome)));
            assert!(!owner.busy());
        }
    }

    #[test]
    fn stale_events_cannot_release_or_change_replacement() {
        let mut owner = ManagedGameLifecycle::default();
        let old = owner.begin().unwrap();
        owner.request_stop(old).unwrap();
        owner.worker_joined(old, Ok(GameShutdownOutcome::CancelledBeforeLaunch)).unwrap();
        let current = owner.begin().unwrap();
        assert_ne!(old, current);
        assert_eq!(owner.last_terminal(), None);
        assert_eq!(owner.stage_verified(old, artifact()), Err(GameSessionError::StaleSession));
        assert_eq!(owner.runtime_ready(old, &artifact()), Err(GameSessionError::StaleSession));
        assert_eq!(owner.request_stop(old), Err(GameSessionError::StaleSession));
        assert_eq!(owner.report_failure(old, GameFailure::Protocol), Err(GameSessionError::StaleSession));
        assert_eq!(owner.worker_joined(old, Err(GameFailure::WorkerPanicked)), Err(GameSessionError::StaleSession));
        assert_eq!(owner.session(), Some(current));
        assert_eq!(owner.phase(), Some(GameRuntimePhase::Building));
    }

    #[test]
    fn mismatched_artifact_and_protocol_failure_are_not_successful_stop() {
        let mut owner = ManagedGameLifecycle::default();
        let id = owner.begin().unwrap();
        owner.stage_verified(id, artifact()).unwrap();
        let wrong = GameArtifactIdentity::new(&"a".repeat(64), &"c".repeat(64)).unwrap();
        assert_eq!(owner.runtime_ready(id, &wrong), Err(GameSessionError::ArtifactMismatch));
        assert_eq!(owner.phase(), Some(GameRuntimePhase::Stopping));
        assert!(owner.busy() && owner.ready_artifact().is_none());
        owner.report_failure(id, GameFailure::Protocol).unwrap();
        let terminal = GameTerminal::Failed(GameFailure::ArtifactMismatch);
        assert_eq!(owner.worker_joined(id, Ok(GameShutdownOutcome::ImmediateStopped)), Ok(terminal));
        assert_eq!(owner.last_terminal(), Some((id, terminal)));
    }

    #[test]
    fn joined_results_distinguish_confirmed_cleanup_and_unexpected_exit() {
        let mut owner = ManagedGameLifecycle::default();
        let id = owner.begin().unwrap();
        owner.stage_verified(id, artifact()).unwrap();
        owner.runtime_ready(id, &artifact()).unwrap();
        owner.request_stop(id).unwrap();
        assert_eq!(owner.worker_joined(id, Ok(GameShutdownOutcome::CooperativeConfirmed)),
            Ok(GameTerminal::Stopped(GameShutdownOutcome::CooperativeConfirmed)));
        let id = owner.begin().unwrap();
        assert_eq!(owner.worker_joined(id, Ok(GameShutdownOutcome::ImmediateStopped)),
            Ok(GameTerminal::Failed(GameFailure::UnexpectedExit)));
        let id = owner.begin().unwrap();
        assert_eq!(owner.worker_joined(id, Err(GameFailure::Launch)), Ok(GameTerminal::Failed(GameFailure::Launch)));
        assert!(!owner.busy());
    }

    #[test]
    fn cleanup_uncertainty_blocks_replacement_even_after_join() {
        for reason in [GameFailure::Cleanup, GameFailure::WorkerPanicked] {
            for early_report in [false, true] {
                let mut owner = ManagedGameLifecycle::default();
                let id = owner.begin().unwrap();
                owner.stage_verified(id, artifact()).unwrap();
                owner.runtime_ready(id, &artifact()).unwrap();
                owner.report_failure(id, GameFailure::Protocol).unwrap();
                if early_report { owner.report_failure(id, reason).unwrap(); }
                assert!(owner.ready_artifact().is_none());
                assert_eq!(owner.begin(), Err(GameSessionError::Busy));
                let result = if early_report { Ok(GameShutdownOutcome::ImmediateStopped) } else { Err(reason) };
                assert_eq!(owner.worker_joined(id, result), Ok(GameTerminal::Failed(reason)));
                assert_eq!(owner.quarantine(), Some(GameCleanupQuarantine {
                    session: id, reason, initial_failure: Some(GameFailure::Protocol),
                }));
                assert!(owner.busy());
                assert_eq!(owner.phase(), None);
                assert_eq!(owner.session(), None);
                assert_eq!(owner.begin(), Err(GameSessionError::Quarantined));
                assert_eq!(owner.request_stop(id), Err(GameSessionError::StaleSession));
                assert_eq!(owner.worker_joined(id, Ok(GameShutdownOutcome::ImmediateStopped)),
                    Err(GameSessionError::StaleSession));
                assert_eq!(owner.begin(), Err(GameSessionError::Quarantined));
                assert_eq!(owner.last_terminal(), Some((id, GameTerminal::Failed(reason))));
            }
        }
    }

    #[test]
    fn digest_syntax_and_session_id_exhaustion_fail_closed() {
        for invalid in ["", &"A".repeat(64), &"g".repeat(64), &"a".repeat(63)] {
            assert_eq!(GameArtifactIdentity::new(invalid, &"b".repeat(64)), Err(GameSessionError::InvalidDigest));
            assert_eq!(GameArtifactIdentity::new(&"a".repeat(64), invalid), Err(GameSessionError::InvalidDigest));
        }
        let mut owner = ManagedGameLifecycle { last_id: u64::MAX, ..Default::default() };
        assert_eq!(owner.begin(), Err(GameSessionError::IdExhausted));
        assert!(!owner.busy());
    }
}
