# Managed game Windows Job Object foundation — v1

Qualification-only Windows 10 / Server 2016 or newer. Create an unnamed
non-inheritable Job with JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE and no
breakaway limits. Launch a trusted absolute executable with
CreateProcessW, STARTUPINFOEXW, PROC_THREAD_ATTRIBUTE_JOB_LIST and
CREATE_SUSPENDED; no post-creation assignment fallback, no inherited
handles or breakaway creation flags. Verify membership using the
owned handles before resuming the primary thread. No shell, numeric
PID, external Job handle or external Job name.

Explicit cleanup terminates the owned Job, observes ActiveProcesses=0
and a signaled direct process handle, then closes the Job handle.
Handle Drop is fallback only, not explicit cleanup evidence. Separate
real Windows fixtures test parent death with surviving descendant,
sibling Job isolation and kill-on-last-handle-close. No guarantee for
incompatible nested Job policies, privileged actors, arbitrary external
process creation, or owner death before the creation API returns.
No stdio/readiness pipe transport, Chromium, Rust worker integration,
production Play or quarantine reset in this foundation.
