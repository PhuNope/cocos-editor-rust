# Managed game Windows Rust owner death — v1

This is a qualification of nested Windows Job Objects. The external Rust
test owns an unnamed observer Job and launches a new instance of the same
test executable with one fixed ignored test selected by exact name. The
child inherits no Job handles. It receives private TEMP, TMP and TMPDIR
under a fresh directory with an empty control sibling.

The kernel fixture holds a second kill-on-close Job with a long-lived
child. The Camera fixture holds a real ManagedGameWorkerOwner using the
persistent Windows Job host, named readiness and lease. It must admit the
expected scene digest, reach Running with the same session, have no
quarantine and reject a second reservation as Busy. Only the Rust child
owns the inner Job. It publishes a create-new empty owner-ready file and
continues polling until forced exit. The Camera fixture never requests
Stop or direct Node death.

The observer requires the live Rust child and at least two Job members
for the kernel fixture or three for Camera. It starts an independent
sibling Job and calls TerminateProcess only on its own retained direct
Rust child handle with exit code 0x43574F44. No PID, external executable,
Job name or command is accepted. Within ten seconds it must observe both
the exact exit on the signaled child handle and zero active processes in
the still-open observer Job. Terminating or closing the observer before
the zero observation invalidates the test. After success the observer
releases its handles, removes the private directory, verifies absence,
checks the sibling is alive and cleans the sibling explicitly.

The kernel test isolates last-handle behavior from cooperative browser
exit. Neither test proves a graceful shutdown, a restart, recovery of a
previous session or production Editor Play support.
