# Managed game Windows Job private pipe transport — v1

Qualification extension of managed-game-windows-job-v1.md. Create private
anonymous stdin, stdout and stderr pipes, retain non-inheritable parent
endpoints, and include only the three child endpoints in
PROC_THREAD_ATTRIBUTE_HANDLE_LIST alongside PROC_THREAD_ATTRIBUTE_JOB_LIST.
Use STARTF_USESTDHANDLES and enable handle inheritance only for this
explicit list. Job handle is never inherited. Close local child endpoint
copies before resuming the already-associated process. stdin carries the
binary challenge; stderr is independent. No broad inheritance, shell launch
or post-creation assignment fallback in this adapter.

Windows Node 22/libuv fs.closeSync does not close standard descriptors.
Therefore stdout is not an admissible live EOF response channel on Windows.
Use the mandatory managed-game-windows-job-readiness-v1.md extension instead;
close the unused parent stdout endpoint. Existing non-Windows modes retain
their exact stdout protocol. This corrects the unqualified original Windows
transport assumption (actual gate timed out, no previous PASS).

Other concurrent launchers using broad inheritance must be excluded before
production use; no claim of global handle-inheritance isolation or arbitrary
Node descendant pipe behavior.
