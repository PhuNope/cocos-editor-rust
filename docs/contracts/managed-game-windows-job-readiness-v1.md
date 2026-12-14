# Managed game Windows Job named readiness response — v1

Qualification extension of managed-game-windows-job-v1.md and
managed-game-windows-job-pipes-v1.md. Node 22.16.0/libuv on Windows
does not close standard CRT descriptors through fs.closeSync, so live
stdout EOF cannot be used. Rust creates a unique non-inheritable local
duplex byte-mode named pipe before launch, one instance, first-instance
only, remote clients rejected. The name is \\.\pipe\cocos-game-ready-
followed immediately by exactly 32 lowercase hexadecimal digits.
Append --windows-readiness-pipe and that name after --generic-camera
--cancellable --persistent. Windows only; no other flag combinations.
No stdout readiness fallback.

The host reads the original private stdin challenge to EOF and validates
all original live and artifact checks. It then connects once to the
named pipe and waits for exactly the single ASCII admission byte R.
Rust independently verifies the named pipe client PID against the
direct Node process handle before writing R. The host writes the original
172-byte GRR1 and closes the dedicated connection; it remains alive
and continues the existing lease/Stop protocol. No additional response
bytes, reconnect or output on stdout. Rust reads to actual pipe EOF
within bounded deadlines; 173 or more bytes, truncated frame, wrong
peer, wrong magic/identity, timeout or cancellation cannot be admitted.
Readiness and shutdown digests are unchanged. Node and all descendants
remain in the original Job. Require explicit Job cleanup, private
temporary cleanup and reader Join before lifecycle release.

The random name, direct peer identity and private challenge bind the
trusted local connection; default Windows DACL is not a hostile-local
security boundary. No guarantee against privileged actors, global
concurrent broad handle inheritance or production routing.
