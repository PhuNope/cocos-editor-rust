# Managed game persistent host — v1 (opt-in qualification)

Append --persistent after --generic-camera --cancellable. All existing
artifact, startup, readiness and early Stop checks apply. The default modes
keep their original lifetime and post-ready requirements. The persistent
mode has no fixed session lifetime; live Director progress is required at
least once every five seconds. After readiness, the trusted parent must
atomically replace the private control file lease with increasing positive
decimal safe integers (1..9007199254740991, no newline, <=16 bytes). Pulse
at least once per second; initial grace and subsequent freshness are five
seconds of host monotonic observation. Missing after first pulse, malformed,
regressing or expired lease fails and invokes existing cleanup. The stop
marker wins over lease inspection at the next successful live check.

For post-ready explicit Stop, the host invokes actual cc.game.pause() via
the owned CDP session and independently verifies paused state and stable
Director frame count across 250ms. Then the existing cleanup must succeed,
including direct Chromium exit code 0 without forced signals and HTTP
server/profile cleanup. Only then create-new shutdown-confirmed.json in the
private control directory, never served. Exact object fields:
version:1, kind:"managed-game-paused-and-closed", session: decimal u64
string from GRC1, receiptSha256, sceneSha256, readinessSha256 (lowercase
SHA-256 of the full GRR1 response). No raw challenge bytes in file or logs.
The parent must independently validate the evidence, actual process exit
and reader/worker Join before accepting it. Early Stop before ready, owner
lease loss, failed pause, failed cleanup, forced close or bad frame do not
produce this evidence. Do not infer it from exit code alone.

This is bounded pause-and-close evidence, not a full resource-destruction
ACK, arbitrary gameplay shutdown hook, hostile-local attestation or
process-tree guarantee. Rust lease writer, evidence admission, owner
orchestration and UI routing are not implemented by this extension.

Lease expiration exit code 23 is reserved for a monotonic lease expiry
followed by completed host cleanup. No shutdown-confirmed.json is created.
Cleanup failure and other host errors use nonzero failure status other than
23. A trusted owner may classify 23 as OwnerLeaseExpired only after direct
host exit and private reader Join, never as a successful Stop. This is not
proof of descendant containment or full engine resource destruction.
