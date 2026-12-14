# Managed game Windows Job private pipe transport — v1

Qualification extension of managed-game-windows-job-v1.md. Create private
anonymous stdin, stdout and stderr pipes, retain non-inheritable parent
endpoints, and include only the three child endpoints in
PROC_THREAD_ATTRIBUTE_HANDLE_LIST alongside PROC_THREAD_ATTRIBUTE_JOB_LIST.
Use STARTF_USESTDHANDLES and enable handle inheritance only for this
explicit list. Job handle is never inherited. Close local child endpoint
copies before resuming the already-associated process. stdout exclusively
carries binary readiness; stderr is independent. No broad inheritance,
shell launch or post-creation assignment fallback in this adapter.

Actual Node qualification consumes a 172-byte GRC1 frame through stdin EOF,
returns the same bytes with GRR1 magic, closes fd 1 and remains alive.
Require bounded exact stdout EOF while the direct peer is alive, independent
stderr, explicit Job termination and zero active members before reader Join.
This is transport qualification only, not authored scene admission or
production runtime integration. Other concurrent launchers using broad
inheritance must be excluded before production use; no claim of global
handle-inheritance isolation or arbitrary Node descendant pipe behavior.
