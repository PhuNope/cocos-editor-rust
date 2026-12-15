# Managed game restart after owned Node host death — v1

This qualification extends the Linux outer scope and Windows Job host
death cases. It runs one additional independent test on each platform.
The Rust process and ManagedGameWorkerOwner survive both sessions.

1. Stage an authored Camera scene and require the first session to reach
   Running with verified identity, lease and kernel membership. Inject a
   direct Node host death only after admission. Require the original
   UnexpectedExit, revoked readiness, explicit containment cleanup and
   reader and worker Join. The owner must have no active session and no
   cleanup quarantine. All existing failure and isolation rules apply.
2. Start a new session on that same owner. Use a fresh stage with a changed
   scene name and Camera position. Select a new Linux outer scope or a
   Windows Job with the normal persistent lease and no injection request.
   Building exposes neither old readiness nor an old terminal result.
3. Require a different session, scene SHA-256 and receipt SHA-256. The
   Engine must qualify the actual replacement scene, Camera, rendering
   and private readiness. While Running, reject a Stop for the first
   session as StaleSession. Verify the new identity stays ready through
   at least one second of polling and the owner still rejects overlap.
4. Stop only the new session. Require immediate revocation, Busy until
   worker Join and PauseAndCloseConfirmed for that session. No session,
   ready artifact or cleanup quarantine may remain.

The existing reservation-only test remains independent. This does not
authorize automatic restart, recovery after Rust owner death, clearing
quarantine or production Play routing.
