# Physics debug browser transport v1 (development preview only)

Reuse physics-debug-2d v1 JSON without the CPD1 TCP length prefix. The
browser peer is opt-in and must use the exact trusted preview page origin
http://127.0.0.1:<explicit non-default port>. The fixed same-origin route is
POST /__cocos_debug/physics-2d/v1/frame. Content-Type is application/json;
Authorization is Bearer followed by the separately provisioned fresh
32-byte CSPRNG token encoded as 64 lowercase hex characters. Body is
1..2 MiB of canonical UTF-8 wire JSON. Sequence starts at 1; one in-flight
request, no retry or queued frame. HTTP 204 with no body means the receiver
accepted and published the complete frame. Any other response, redirect,
network failure or 2s abort deadline closes the peer; delivery may be
ambiguous. A new session is required to resume. No cookies, referrer,
cross-origin fetch, redirect, cache or response body consumption.

The Rust server is NOT implemented in this slice. Before enabling any
preview route it must bind only IPv4 loopback, validate exact Host and
Origin against the bound preview origin, route/method, media type and
bearer possession before body allocation/read, reject duplicate or
ambiguous headers, transfer/content encoding and invalid length, enforce
absolute request deadlines and frame/byte admission, decode via existing
PhysicsDebugSession, publish latest only and return 204 only after
acceptance. No permissive CORS, remote listener or command channel.
Token provisioning is a separate trusted in-memory startup mechanism;
never place secrets in build assets, URLs, persistent storage or logs.
Same-origin untrusted scripts can access runtime credentials: this is
not a sandbox, TLS, OS identity attestation, or protection from hostile
local processes. Close aborts active fetch, not a server-side rollback;
server needs explicit session teardown/idle expiry. No automatic hook,
bootstrap, heartbeat or production preview integration.

The existing Chromium qualification uses an isolated CI Node HTTP
endpoint and fixed test-only credentials to observe actual compiled WASM
capture → sampler → browser peer → server, including empty replacement.
This is not Rust receiver qualification.
