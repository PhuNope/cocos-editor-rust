# Managed game Linux outer scope host-death qualification — v1

A surviving trusted qualification owner creates a unique dedicated cgroup
v2 child scope before launching the Node runtime host using the fixed
scope launcher. Node and Chromium inherit the outer scope; this test
does not enable the host-owned --linux-scope option. The owner retains
the scope outside Node, owns the direct Node child handle, and supplies a
private TMPDIR for host temporary assets/profile. No externally supplied
PID or cgroup path is accepted.

After exact private readiness and initial lease pulse, verify the scope
is populated and cgroup.procs contains the owned Node child and at least
one additional process. Terminate only the directly owned Node handle
with SIGKILL and require observed signal exit. No Stop, crash-observed,
shutdown-confirmed.json or scope-cleanup-confirmed.json may exist.
The surviving owner independently performs cgroup.kill, observes
recursive populated 0, removes the scope and only then deletes the
private temporary root. A Chromium process may exit on CDP EOF; the
separate orphan-descendant gate independently tests surviving descendants.

This is a qualification of owner-held containment after Node death,
not an Engine cooperative shutdown ACK, not an externally authenticated
cleanup receipt, and not proof against migrated/privileged processes or
death of the surviving owner. No Rust integration or quarantine reset is
implemented by this contract.
