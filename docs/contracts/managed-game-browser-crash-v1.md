# Managed game abrupt browser termination probe — v1 (Linux qualification only)

Explicitly append --crash-probe after --generic-camera --cancellable
--persistent. All existing receipt, generic Camera, readiness, lease and
early Stop checks remain required. Default modes do not inspect crash.

After exact private readiness, the trusted test parent may create an empty
regular file crash in the private control directory. Continue valid owner
lease pulses while waiting. The host checks Stop first, lease validity and
at least three further Director frames before acting. Only the Chromium
direct ChildProcess already owned by the boot oracle is terminated with
SIGKILL; no PID, arbitrary command or external process is accepted. Require
observed direct exit with signal SIGKILL and null code, then create-new
empty crash-observed, then require live check failure. The marker is not
cleanup or readiness evidence. The host exits 1 (not 23); no successful
shutdown-confirmed.json is permitted. Parent verifies exit, marker and no
ACK before test cleanup. A missing marker, unrelated early exit, lease loss
or malformed marker cannot satisfy this probe.

This deliberately injects abrupt termination, not a naturally occurring
Chromium crash or a renderer-only crash. Exit 1 is conservative cleanup
uncertainty; no full process-tree containment, automatic recovery,
production input or Play routing is asserted. Linux test-only; no external
PID or production control interface.
