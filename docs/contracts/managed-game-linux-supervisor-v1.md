# Managed game Linux external supervisor owner-death qualification — v1

Qualification only. A trusted external CI driver creates a fresh transient
systemd service in system.slice under the unprivileged runner user, with
Delegate=yes, KillMode=control-group, SendSIGKILL=yes, Restart=no,
TimeoutStopSec=5s and RuntimeMaxSec=45s. No external PID, unit name or
cgroup path is accepted. The service main process owns a nested Linux
qualification scope and launches a Node fixture with detached descendants
that ignore SIGTERM. The fixture observes direct child and additional
member before publishing a private empty owner-ready marker.

The surviving driver verifies the actual active unit, exact service
cgroup, kill policy and populated 1. It creates an empty private
terminate-owner marker once. The owner verifies membership and kills
only itself with SIGKILL, without explicit scope cleanup. The driver
requires failed unit state, Result=signal, ExecMainCode=2 and
ExecMainStatus=9, and kernel recursive populated 0 or absence of the
owned service cgroup, before resetting failed metadata or deleting
private files. Failure-path stop is best effort, not acceptance proof.

This gate qualifies systemd containment of an actual owner and nested
detached Node processes, not Chromium or the Rust Editor owner yet.
A service cgroup may be empty but not removed. No proof for tasks
externally migrated out, privileged actors, supervisor death or general
desktop environments without a compatible systemd service manager.
No production launch, recovery token, successful Stop or reset authority.
