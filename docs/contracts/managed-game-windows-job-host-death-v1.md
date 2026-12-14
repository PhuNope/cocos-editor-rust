# Managed game Windows Job host-death qualification — v1

Qualification-only extension of the Windows Job, pipes and named readiness
contracts. No additional Engine flag; use the same persistent Windows host.
After actual admitted readiness, first lease pulse, Running and membership
of the direct Node host plus additional Job processes, the test owner may
request direct host death. Recheck membership before injection. Only call
TerminateProcess on the retained direct Node handle with fixed exit code
0x43574844; never terminate the Job as the fault injection or accept a PID.
Require independently observed signaled direct handle and exact exit code,
a recorded successful injection, and absence of Stop, crash-observed,
shutdown-confirmed.json and scope-cleanup-confirmed.json.

Report UnexpectedExit before cleanup and revoke readiness. Preserve Busy
until worker Join. Independently terminate the owned Job, verify
ActiveProcesses=0 and signaled direct handle, close Job, remove private host
temporary root and join readiness/diagnostic readers. Recheck the exact
exit and absent markers after cleanup. Only then preserve UnexpectedExit
without quarantine and permit a new session identity. Failed/uncertain
cleanup remains Cleanup quarantine. Generic exit 1, unsolicited exit,
normal Stop and any missing observation are not accepted as recovery.
No successful shutdown ACK, external cleanup receipt or quarantine reset.

Actual authored Camera/Chromium regression verifies lifecycle and replacement
admission (replacement intentionally fails Build; not a second browser boot).
A separate actual kernel fixture proves the orphan survives direct death
before explicit Job cleanup. No production routing or Rust owner-death proof.
