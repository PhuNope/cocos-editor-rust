# Browser debug preview host foundation

Opt-in Rust host owns an ephemeral IPv4 loopback listener and an immutable,
explicitly trusted in-memory asset table. Exact GET paths only; no filesystem
lookup, path normalization, credential endpoint or general static server.
The root page must be a nonempty HTML asset. Bounded table: 4096 assets,
32 MiB per asset, 128 MiB total. Assets must not contain credentials.
No URL queries, percent escapes, path traversal, range or cookie support.
GET requires exact Host, local peer and same-origin/none Fetch Metadata if
present; Origin if present must match. Reject ambiguous headers, body/encoding,
authorization and cross-site metadata. Responses no-store, no-referrer,
nosniff, deny framing; no CORS. This is not an access-controlled asset store:
a local process can fetch trusted non-secret assets. Debug POST retains
the existing strict admission, deadline and receiver limits.

Rust generates separate session (16 bytes) and bearer (32 bytes) from OS
CSPRNG, reusing CDB1 private stdin layout (port now refers to HTTP preview).
The explicitly chosen trusted direct browser-host child receives 54 bytes
and EOF. No secret in URL, argv, environment, files, HTTP GET or logs.
The trusted child must provision only its intended isolated browser context
in memory, before engine capture begins. That injection, actual Chromium
launch, compiled-player asset producer and production UI integration are
NOT implemented here. No browser launch from arbitrary peer commands.
Single-use prepared object; initial 10s receiver admission window starts
at preparation. Launch promptly; host must poll off UI thread. Direct
child cleanup only, no process-tree or secure memory wipe guarantee.
Same-origin scripts are trusted; no TLS/OS attestation or hostile-local
process protection. Existing legacy file preview remains unchanged.

## Pending header admission (2026-12-09)
Up to 16 accepted sockets may hold incomplete nonblocking request heads, each bounded to 16 KiB and the original 2s accept deadline. Poll rotates incomplete heads, processes at most one completed body/response, never prefetches body or queues decoded frames. Terminal state/cancel drops all pending heads. This is bounded head readiness, not concurrent body processing or a guarantee against local denial of service.

## Staged asset snapshot (2026-12-09)
`PreviewAssets::from_staged_directory` reads an explicit trusted relative inventory before listener binding. `index.html` maps only to `/`; regular listed files, no symlinks, canonical containment and bounded reads. Existing table budgets and exact routes remain. No filesystem reads during HTTP serving. Producer must verify provenance/digests, exclude secrets and prevent concurrent changes; this is not a filesystem security sandbox. Actual compiled Engine/WASM producer and simulation remain separate gates.

## Compiled producer inventory (2026-12-09)
`PreviewAssets::from_compiled_preview(output)` consumes strict v1 `inventory.json` (3 MiB limit) and `assets/` before binding. The inventory is not served or a trust root. The existing staged-file snapshot applies all path and byte limits. The explicit compiled WASM Chromium test requires the Engine CI producer output and verifies real moving-body and empty replacement frames at the Rust receiver; it does not substitute synthetic packets. See handoff for environment and gate status.

## Browser worker (2026-12-09)
`PhysicsDebugWorker::start_browser(command, assets)` and `start_compiled_browser(command, output)` reuse the native latest-only immutable mailbox and nonblocking stop/snapshot handle. Compiled inventory loading occurs off-thread. Local 204 writes publish frames, terminal states clear them; no queue. Initial expiry and early child exit are failures; active expiry disconnects. Direct child reaping only, production browser process-tree/graceful cleanup not qualified. Actual compiled receiver gate passed; worker Chromium integration and independent asset smoke stability remain pending.

## Managed shutdown (2026-12-09)
Opt-in `launch_with_stop_marker` appends a caller-owned temporary stop-marker path to an explicitly cooperating trusted host command. On worker shutdown close listener/session first, write empty marker, wait up to six seconds for direct child success; typed error on failure, direct-child RAII fallback. No credentials or control contents in marker. `start_managed_browser` and `start_managed_compiled_browser` opt in. Existing CI host probe supports this contract; production Engine CLI does not yet. No guaranteed grandchild cleanup or hostile local process protection.

## Engine CLI stop contract (2026-12-10)
The pinned Engine CLI now accepts the optional final absolute `stop` path. See `physics-debug-host-stop-v1.md` (mirrored byte-for-byte modulo checkout line endings). The managed worker test uses the actual CLI and is required alongside both earlier Chromium tests; full acceptance pending CI. No process-tree guarantee.

## Managed compiled worker acceptance (2026-12-10)
`actual_compiled_browser_worker_managed_roundtrip` uses the trusted Engine compiled inventory and actual Engine host CLI, with the same stop contract as the source-staged worker gate. Mandatory final connected sequence 3 empty frame, then successful managed stop and join. Earlier samples may be skipped by a latest-only observer; direct receiver qualification still checks every frame and real solver movement. Engine CI invokes this separately after the direct receiver gate. Acceptance pending CI.

## Shared presentation projection (2026-12-10)
`PhysicsDebuggerViewModel` consumes trusted worker snapshots, exposes five display layers and filtered borrowed lines, counts and visible game-unit bounds. Only Connected with a sequence renders; empty Connected remains distinct from no snapshot or terminal state. On unavailable snapshot, stop or switch, clear projection and retain preferences. No UI/process integration or physics backend dependency. Branch acceptance pending.

## Debugger viewport (2026-12-10)
The presentation branch adds a reusable egui window and independent f64 camera with cursor-anchored pan/zoom, fit, reset and segment clipping before f32 rendering. It consumes only ViewModel geometry, does not own worker or start a session. Not registered in the app yet. Branch/compiled worker gate acceptance pending.

## Editor composition root (2026-12-10)
Physics Debugger registers through the panel/menu extension API. App owns one worker and latest model, polls even while the panel is hidden, joins only after completion, and defers normal close during cleanup. Opening the panel never launches runtime; explicit trusted attachment accepts a pre-started worker, Stop requests cancellation. No production Play Mode wiring. Branch CI pending.

## Headless UI acceptance (2026-12-10)
Actual egui pointer events exercise layer controls and camera buttons, and the registered Window menu opens the debugger; routed open/close/reopen checks idle ownership and no duplicate dock. This does not qualify a real OS window or attached runtime UI stop. Credential-free asset probe records bounded stderr diagnostics on failure only, no gate relaxation. Branch CI pending.

## Scene runtime overlay and asset diagnostic (2026-12-10)
Opt-in Scene Gizmos runtime overlay borrows the app-owned ViewModel, projects with the existing scene camera and clips before f32 paint, shares debugger layer filters, labels external geometry, and never mutates scene data. Defaults off; runtime scene identity is not established. Stop suppresses old connected frames until terminal join. Independent credential-free asset gate now uses explicit private CDP navigation (no bootstrap), 8s observed readiness plus separate bounded cleanup; original marker and exact HTTP response requirements preserved. Acceptance pending CI.

## Overlay acceptance (2026-12-10)
Headless egui Gizmos pointer test exercises opt-in Scene overlay, shared layer filtering and clear without scene/history mutation. Separate painter test checks clipping and invalid zoom; session owner regression uses real HTTP subprocess to verify stop clearing. Linux browser gates run with isolated D-Bus sessions as a startup diagnostic/mitigation, no deadline or gate relaxation. Acceptance pending CI.

## Trusted compiled preview launch seam (2026-12-10)
`TrustedCompiledPreview` accepts only explicit absolute paths and a browser mode. Worker validates file kinds and constructs the fixed Engine host CLI, then loads compiled inventory and uses managed stop. No inherited CI sandbox override or Node preload/module path flags. App rejects launch while closing, screenshotting, building or playing; owner rejects an existing worker. These are admission checks, not cross-system mutual exclusion or provenance verification. No default launch/production Play Mode wiring. Caller owns trust and staging stability; external scene identity unverified. CI pending.

## Application runtime reservation (2026-12-10)
The composition root reserves the debug runtime slot on successful attach/start until the worker has finished and joined. Built-in application build, preview, shader, package and engine mutation entry points reject conflicting operations throughout startup/stop. This is cooperative admission, not a process or filesystem lock. Ordinary BuildReport entry/out_dir do not certify compiled debug inventory or scene identity; a separate producer handoff is required. Stacked branch pending CI.

Headless overlay harness now clears texture deltas without weakening assertions (parent 54a5133). Typed trusted launch additionally requires the dedicated fixture receipt described in `physics-debug-preview-receipt-v1.md`; legacy inventory-only APIs remain explicit. No scene identity or automatic production handoff.

Actual receipt-qualified Worker acceptance is separately required by Engine WASM CI. It uses `TrustedCompiledPreview` and shared compiled mailbox assertions, with explicit test-only Chromium no-sandbox opt-in (not present in production builds). Both mirrored contracts must match. New gate pending.

## Scene association policy (2026-12-10)
See `physics-debug-scene-association-v1.md`. External and compiled fixture sessions remain visible in standalone debugger only; Scene View fails closed until a matching authored snapshot association is established. Current authored positive path is test-only; receipt alone is insufficient. No wire change.

## Authored native binding (2026-12-10)
Dedicated worker regenerates exact native SceneAsset from retained BuildSnapshot, verifies authored receipt and compares immutable served bytes. Fixture receipt cannot be used. See `physics-debug-authored-binding-v1.md`. No presentation association yet; raw attach remains External until verified composition-root handoff. New CI pending.

Actual authored worker acceptance is provided by a separate ignored integration test run in Engine WASM CI with the exact authored stage and production Rust export. It requires at least one observed geometry frame, clear and stop/join; the Node oracle verifies both nonempty frames. This does not establish production scene association.

## Explicit authored EditorApp association (2026-12-10)
`start_trusted_authored_physics_preview` retains pending snapshot association and reserves runtime slot, promotes only on a connected sequenced frame from the dedicated independently verified worker. Raw attach/fixture never promote. Stop, terminal status and join revoke association; mismatch and Prefab Edit remain fail-closed. Actual authored App owner/reservation qualification pending. No automatic staging or production Play Mode.

## Owned build-to-preview seam (2026-12-10)
`start_build_authored_physics_preview` uses the open project's verified local solver settings and retained snapshot. One worker owns private staging, fixed Engine compiler invocation, receipt/scene/settings/manifest checks and browser lifecycle; reserve through cleanup. No ordinary Web Build publication or automatic launch. See authored-build contract. Acceptance pending.

## Typed cooperative adapter candidate (PH2d.5.3c.4g.14b.2)
Only independently verified controlled preview may launch with absolute shutdown marker. Exact Engine contract mirrored in physics-debug-preview-shutdown-v1.md. Immediate stop still supported; ordinary exit and direct child stop are not cooperative confirmation. Consuming cooperative adapter polls existing HTTP receiver under the original request bounds and a 6s host deadline, with no new owner command or published frame; on failure it closes the receiver and attempts the sibling immediate marker once, then direct child RAII. Caller must have revoked command submission and not have an outstanding queued command. Production worker not yet using the cooperative adapter; separate ignored actual solver qualification must be pinned and required before worker admission changes.

## Candidate Worker shutdown admission (PH2d.5.3c.4g.14b.3b.1)
Test-only verified Worker entry opts into cooperative CLI. After a received frame the current bounded HTTP poll may settle on local Stop; lifetime expiry still cancels. Atomically revoke control mailbox, require explicit Stop plus confirmed idle playback and active receiver before cooperative drain; ambiguous/lost exchange closes receiver, pending commands and early cancellation use immediate stop. No new owner commands or frame publication after cancellation. Nonblocking typed shutdown outcome is visible only with terminal snapshot, after host cleanup/fallback; failures are not confirmation. Production owned/toolbar paths still use legacy stop until actual direct and Worker gates pass.

## Fallback qualification candidates (PH2d.5.3c.4g.14b.3b.3a)
The explicit actual early-stop test launches the real cooperative CLI without any Rust HTTP poll or initial frame acknowledgement and requires ImmediateStopped. The actual queued-stop test uses a test-only short mailbox lock to submit Pause and cancel before dispatch on a real candidate worker; it requires control revocation, empty terminal frame and ImmediateStopped, not cooperative confirmation. Mailbox unit coverage checks queued, dispatching and awaiting phases. Actual in-flight/awaiting cancellation and UI pointer Stop remain separate gates; production stop policy unchanged.

## Actual awaiting-ACK fallback candidate (PH2d.5.3c.4g.14b.3b.3b)
Test-only bounded rendezvous after the real authenticated HTTP 200 command response write and before the next poll, with no held mailbox lock. Public Stop must revoke pending command view and yield ImmediateStopped; last confirmed state cannot advance without execution ACK. Browser execution/ACK transmission may already have happened; no guarantee of nonexecution or partial HTTP body interruption. Test seam absent from production. Require actual CI before production opt-in.

## Production owned Playback integration (PH2d.5.3c.4g.14c.1)
Supersedes the candidate-only Worker activation statements above. After all direct/Worker/early/queued/awaiting-ACK gates passed on Engine 13a1f36, the owned verified Playback build selects cooperative shutdown. Before staging, require the exact mirrored Engine shutdown contract (bounded 16 KiB, normalize CRLF), reject incompatible trusted checkout instead of silently downgrading. No executable attestation. Finite/Continuous and legacy fixture remain unchanged; admission and immediate fallback remain unchanged. Actual owned Worker test now requires CooperativeConfirmed. Owner/toolbar retention and presentation of typed outcome are next; no claim of new actual toolbar qualification until repinned CI passes.

## Joined outcome presentation (PH2d.5.3c.4g.14c.2)
Owner captures terminal snapshot and typed outcome only for finished worker, retains outcome after successful join, hides while busy and clears on successful new admission. Failed status takes precedence; absent or unmanaged confirmation is not proof. Toolbar and debugger panel share label policy. Reservation releases only after join. Actual pointer gate requires CooperativeConfirmed after Stop and none during cleanup, label retained across mode selection. CRLF test fixture normalizes before conversion; production compatibility unchanged.

## Actual toolbar paint qualification (PH2d.5.3c.4g.14c.3)
Actual pointer gate now inspects real egui FullOutput text shapes for stopping during reservation and confirmed cleanup only after join, with confirmation retained across mode selection. Raw fixture pointer regression requires unconfirmed termination, never cooperative proof. This is paint-output evidence, not desktop screenshot/pixel acceptance. No runtime policy change.

## Owned settings provenance (PH2d.5.3c.4g.14d.1)
After exact receipt, independent authored scene and settings/manifest validation, retain immutable mode, scene/config/manifest SHA-256 and normalized physics settings. Owned Worker publishes a detached read-only Arc only with authenticated Connected geometry; raw/prebuilt/fixture paths do not publish it, cancellation and terminal state revoke view. No file reads on UI thread or claim of live solver attestation. Current settings drift and owner projection are separate follow-up work.

## Read-only staged settings inspector (PH2d.5.3c.4g.14d.2)
Owner only projects verified staged settings when reservation and matching connected authored scene remain active and Stop has not been requested. Inspector uses detached Arc projection; no file reads, cached stale state or live solver attestation. Shows mode, backend, capacity/substeps/timeout and expandable SHA-256 fingerprints/collision matrix. Missing proof or mismatched scene shows unavailable. Actual owned Playback oracle checks fixture values and real widget paint output, revocation before start/after mismatch/Stop/join. Drift against current project configuration is separate follow-up.

## Current project config comparison (PH2d.5.3c.4g.14d.3)
A scoped off-thread monitor compares bounded normalized current config (same parser and authored limits as stage) with verified inputs every second, retaining only latest observation. Freshness limit 3s; unavailable/stale/contended never match. Compare declared manifest digest, not current package bytes. Stop revokes view; monitor joins on Worker before terminal. Filesystem calls not hard real-time bounded. Inspector shows last-check match, changed/restart advice, or unavailable. No runtime mutation, automatic restart, or live solver attestation.

## Actual drift Inspector qualification (PH2d.5.3c.4g.14d.4)
After the monitor and previous Inspector gate passed, extend actual owned Playback oracle to edit current config, observe matching/changed/unavailable/restored and inspect real widget text with immutable staged capacity retained. Normalization tests distinguish equivalent signed/unsigned masks/default timeout/zero rows/formatting from changed settings and invalid inputs. Freshness helper rejects stale and future samples. Existing runtime/owner/Stop gates unchanged; no live solver or package attestation.
