# Managed game runtime lifecycle — draft v1 (PH2e.2)

Status: application policy implemented; no wire protocol, producer or game worker admitted.
This is not the physics diagnostic browser host contract.

## Ownership
The composition root must admit a single runtime reservation before launching work.
Reject concurrent visual/physics preview, build, package or engine jobs, Prefab Edit,
closing and screenshot modes. Capture an independent authored BuildSnapshot; never
use a mutable open scene as runtime state. Never publish over project build outputs.
The existing diagnostic and visual paths are unchanged until integration.

## State and evidence
- Building: owner reserved; no runtime readiness.
- Starting: adapter verified immutable game-purpose receipt, exact inventory and
  independent scene export; bind receipt and scene SHA-256 to the session ID.
  Digest syntax does not verify a receipt. No physics diagnostic receipt qualifies.
- Running: adapter has authenticated the actual game startup confirmation for this
  exact session and artifact. Future boot evidence must include completed Engine
  game initialization, authored scene activation and rendering readiness. A launched
  process, HTTP response, debug geometry or fake receipt is not sufficient.
- Stopping: revoke readiness/input, cancel stage or request bounded cooperative
  teardown; on ambiguous or failed shutdown use typed fallback/error, never retry
  ambiguous commands. Ignore stale session callbacks. Hold reservation through join.
- Terminal: after actual cleanup and Join, or explicit spawn failure with no owned
  worker/child. Retain outcome until next successful reservation. A prior runtime
  failure remains a failure even if immediate fallback succeeds; cleanup/join
  failure takes precedence. Unexpected exit without Stop is a failure.

The Rust ledger only checks order, session identity and artifact identity equality.
Its caller must establish the verification/authentication and real cleanup boundaries.
No process-tree, runtime attestation, hard real-time shutdown or rendering guarantee.

## Future implementation
1. Independent game receipt/producer and verified staged inputs, including scripts,
   assets, runtime profile and configured solver. No reusing physics-only producer.
2. Actual game init/run, scene activation, authenticated readiness and shutdown oracle.
3. Worker-owned transport and joined cleanup; cross-platform qualification.
4. Game view rendering/input, production Play/Stop routing and explicit Pause/Step
   semantics; no simulation state writeback to authored scene. Keep legacy visual
   mode explicit. No auto-promotion before mandatory real-runtime tests.

## Artifact handoff (PH2e.3a)
See [managed game artifact receipt v1](managed-game-artifact-receipt-v1.md). Rust private-stage consistency adapter implemented; actual compiler and authenticated runtime evidence remain pending.
