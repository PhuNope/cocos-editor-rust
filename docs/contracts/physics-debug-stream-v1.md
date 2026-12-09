# Physics debug local byte stream v1

This is a native/Node host transport framing contract, not a browser WebSocket protocol.
The Editor binds IPv4 loopback 127.0.0.1 on an OS-assigned ephemeral port. A trusted
launcher must privately provide a fresh 32-byte CSPRNG bearer token (64 lowercase hex
characters on the TypeScript side), port and fresh wire session ID to the runtime.
Never embed the token in build assets, public URLs, logs or source control. The
session ID is not the token. There is no peer OS identity attestation or TLS; do
not use this protocol across a network or against a hostile local process able
to inspect the launcher/runtime. The token authenticates possession to the receiver.

One listener admits at most one connection attempt. Client sends exactly four
ASCII bytes CPD1 followed by 32 raw token bytes, then zero or more frames:
4-byte unsigned big-endian payload length (1..2097152), then exactly that many
UTF-8 bytes of physics-debug-2d v1 JSON. No delimiter, compression, ack, command
channel or multiplexing. The receiver uses a two-second absolute deadline for
the entire handshake and each complete frame; EOF, timeout, framing or packet
error closes the connection and clears displayed state. A fresh listener and
session/token are required for reconnect. A separate bounded admission wait
is supplied by the caller. Frame gaps are valid; sequence wrap is not.

The framing API does not send, schedule or queue messages. Future host integration
must run blocking reads off the UI thread, provision secrets securely, apply
rate limits/latest-frame backpressure, and own cancellation. Browser/WASM requires
a separate browser-compatible transport and origin/admission policy.
