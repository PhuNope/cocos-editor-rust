# Managed game Linux external supervisor Rust owner-death qualification — v1

Extension of managed-game-linux-supervisor-v1.md for an actual Rust
ManagedGameWorkerOwner and Chromium. Qualification only. The external
driver launches exactly the ignored Rust library test
infrastructure::game_runtime_stage::tests::actual_managed_camera_worker_supervisor_owner_death
as the transient service main process, not Cargo or a shell. The service
uses the same kill/delegation policy, with RuntimeMaxSec=450s to allow
real staging and readiness. No restart. The driver supplies distinct
fresh private directories COCOS_TEST_OWNER_DEATH_CONTROL and TMPDIR,
as siblings within its private root, and the existing trusted absolute
Engine, Node and Chromium environment. The control directory is initially
empty. The test requires both exact supervisor contracts.

The Rust fixture stages an independently authored Camera and starts
the worker with outer scope ownership, persistent host flags, and a
never-triggered direct host-death request. Require actual Running,
matching scene identity, active session, no quarantine and Busy on
replacement. Outer scope membership is checked by the runtime worker
before readiness admission. Publish create-new empty owner-ready only
after these checks. Poll the owner and require continuing Running until
the external driver creates an empty regular terminate-owner marker.
The fixture sends SIGKILL to its own process ID only, using fixed
/bin/kill; never takes a PID from a file, argument or environment.
No Drop, Stop, cleanup receipt or successful test return is expected.

The driver requires the same exact active unit and signal-exit/kernel
scope evidence as the base contract. It may delete the private root
(including all staged assets and temporary browser data) only after
observing the empty or absent service cgroup. The external test driver
must treat a normal test exit, missing readiness or fallback cleanup as
failure. The fixture is not a production supervisor or quarantine reset.
No guarantee against external task migration, privileged actors or
systemd manager death; a new Editor process is not a verified recovery
of a previous Editor lifecycle reservation.
