# Managed game Linux scope cleanup evidence — v1 (qualification only)

Append --linux-scope after --generic-camera --cancellable --persistent
--crash-probe. All existing contracts remain mandatory. This mode requires
a writable dedicated delegated Linux cgroup v2 domain and cgroup.kill.
No fallback to uncontained Chromium. The host creates a unique owned child
scope, moves its fixed launcher into that scope before exec, verifies a
populated scope before private readiness, and owns only that scope.

For an observed injected abrupt browser exit, require the normal crash
marker and live-check rejection. Run all original cleanup plus direct
child exit, cgroup.kill, recursive cgroup.events populated 0 and successful
scope removal. Only after ALL cleanup succeeds create-new
scope-cleanup-confirmed.json in the private control directory. Exact
fields: version:1, kind:"managed-game-linux-scope-cleaned-after-crash",
session: decimal u64 string from GRC1, receiptSha256, sceneSha256,
readinessSha256 (lowercase SHA-256 of full GRR1), directChildExited:true,
subtreeEmpty:true, scopeRemoved:true. Never publish raw frame or cgroup
path. Exit remains 1 and shutdown-confirmed.json must remain absent.
Original modes never publish this evidence. No evidence on startup
failure, lease loss, unrelated crash or failed cleanup.

This is proof of cleanup of the owned cgroup subtree, not Engine resource
destruction, hostile-local attestation or a successful Stop. No guarantee
for tasks externally migrated out, privileged actors or host death.
Rust admission, owner-level cleanup recovery and Play routing are deferred;
do not infer recovery from the marker or exit status alone.
