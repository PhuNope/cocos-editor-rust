# Managed game live qualification host — v1 (test-only)

Explicit Node CLI scripts/managed-game/live-qualification-host.mjs
<absolute detached Camera assets> <absolute empty private control directory>
<receipt SHA-256> <scene SHA-256>. Trusted stable directories, disjoint trees.
Hashes are nonsecret. Uses COCOS_TEST_CHROME and existing explicit CI sandbox
exception. Existing Camera fixture oracle only, not a generic game host.

Reconstruct the exact Rust receipt encoding from the immutable asset map
before binding HTTP. Require both digests, profile/design, existing scene,
Director, Camera and render operation assertions. Write empty create-new
boot-qualified marker outside served assets only after successful boot and
live check. Parent then sends GRC1 frame plus stdin EOF; check exact framing,
five-second read deadline, both hashes and live check again, emit GRR1 and
stdout EOF. No credentials in args/env/assets/markers/logs. Keep browser
alive until empty stop marker or 20-second qualification deadline; poll
actual Director and require at least three post-ready frames before success.
Existing bounded direct Chromium child shutdown and cleanup. Exit success
is test completion, not cooperative game shutdown confirmation.

No generic runtime host, production cancellation, Rust owner/liveness
integration, hostile filesystem boundary, GPU pixel proof, OS window/input
or process-tree guarantee. No change to private readiness-v1 frame contract.
