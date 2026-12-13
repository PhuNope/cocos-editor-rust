# Managed game private readiness — v1

Status: bounded protocol and one-shot Rust admission only. No production
browser host, transport integration, authenticated actual boot or Play routing.

The trusted Rust owner creates a fresh OS-random 32-byte challenge after
stage verification, scoped to a nonzero monotonic game session and exact
verified artifact identity. The future trusted host receives exactly one
172-byte challenge on private stdin and emits exactly one 172-byte response
on private stdout only after independently qualifying the actual boot of
those verified assets. Neither stream is a general-purpose log channel.

Fixed byte layout (offsets, half-open):
- 0..4: ASCII GRC1 (challenge) or GRR1 (ready).
- 4..12: nonzero session ID, unsigned 64-bit big endian.
- 12..44: 32 opaque challenge bytes.
- 44..108: receipt SHA-256, 64 lowercase ASCII hex characters.
- 108..172: independent scene SHA-256, 64 lowercase ASCII hex characters.

All remaining response bytes must exactly match the challenge. Rust checks
the opaque challenge without early exit, exact session and artifact identity,
and a five-second response admission window starting when the future host
has been independently observed to finish boot qualification and is ready
to receive the challenge. The transport must separately bound startup,
write/read, exact framing and EOF, and revoke on cancellation/child exit.
One candidate response consumes the admission even if invalid or expired;
no replay, retry or cross-session use. Explicit revocation is terminal.
Admission does not itself change the application lifecycle. Only the owner,
after a live transport check and correct session association, may invoke
runtime_ready. No secret in argv, environment, URL, asset, receipt or logs.

This is private-channel bearer challenge binding, not a signature, MAC,
remote attestation, proof of untrusted page behavior or hostile-local
security boundary. The trusted host and its executable provenance remain
assumptions. Parser/encoder alone cannot prove boot. Never issue a ready
response based on a page marker, spawn, receipt or challenge parsing alone.
No reuse of the physics debug protocol. No new dependency or release.
