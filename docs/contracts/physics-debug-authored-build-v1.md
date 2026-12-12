# Owned authored physics preview build v1

Explicit trusted Node, Engine and Chromium absolute paths plus mode; EditorApp supplies its open project root and retained BuildSnapshot. Worker regenerates strict native SceneAsset and uses existing PhysicsWebExport to verify project settings/physics-web.json and settings/physics-package with independently configured manifest digest. Require explicit collision matrix, solver capacity 1–48 and timeout 1–30000 ms. Private fresh RunDirectory contains native export input and compiled output; invoke fixed Engine stage.mjs with staged solver package/digest/output/input, no shell, remove Node preload/path and CI sandbox override. Cancellation cooperatively checked during input preparation and controlled direct-child wait (300s deadline, sampled 4 MiB diagnostic files, bounded stderr). No descendant-tree termination guarantee or hard disk quota. Verify receipt and exact authored scene bytes, normalized config.physics equal to captured settings without baseUrl, solver/manifest.json digest equal to configured digest. Launch from immutable in-memory assets only; private staging removed before browser launch (best-effort RAII). No project build publication, no settings provenance attestation or current-settings identity, no gameplay scripts, menu, automatic production Play Mode. App reservation and pending association retained across compile and runtime until join. Trusted tools/stable project inputs required. Actual integration acceptance pending.


## Actual owned build qualification

The ignored EditorApp test `actual_owned_authored_preview_build_and_association` consumes explicit `COCOS_BOX2D_WASM_PACKAGE` and `COCOS_BOX2D_WASM_MANIFEST_SHA256`, plus trusted Node, Engine and Chromium paths. It creates a fresh project with the shared authored scene, starts the real owned build API, checks association and reservation through Stop/join, and verifies a previous build/web sentinel is unchanged. Required cross-repo CI invocation; no prebuilt preview supplied to this path. No OS GUI or production gameplay acceptance.


## Explicit host-configured toolbar preview

Set all three host environment variables before launching Editor: `COCOS_PHYSICS_PREVIEW_NODE`, `COCOS_PHYSICS_PREVIEW_ENGINE`, `COCOS_PHYSICS_PREVIEW_CHROMIUM` (absolute trusted paths). The toolbar is disabled for incomplete/relative configuration, screenshot mode, Prefab Edit or conflicting runtime operations. Start captures the current authored graph, uses headless mode and opens the debugger; Stop immediately revokes geometry and retains reservation through join. Opening the debugger is not a launch. No project setting, message argument or PATH fallback supplies executables. Build failure is visible in the debugger. Physics-only, finite fixture simulation; not production Play Mode.


## Explicit continuous owned mode

A trusted caller may opt in through `with_continuous_simulation()`. Default and host-configured toolbar remain finite. The owned stage supplies `--continuous`, requires the distinct receipt kind and receipted nonempty clock, verifies exact native scene, normalized settings, config mode and independently trusted solver manifest. Runtime worker limits continuous sessions to 15 minutes cooperatively after launch, returns typed lifetime failure and performs managed cleanup. Stop immediately clears Editor geometry; no acknowledged browser clear frame. See mirrored continuous candidate contract. Required actual owned continuous gate remains pending Engine CI wiring; no automatic mode promotion.


Lifetime regression: local subprocess fixture exercises the same worker deadline with a 100ms cap before first frame; requires typed lifetime expiry, empty terminal snapshot and join. Production cap remains 15 minutes; actual long-session and in-page teardown qualification pending.


Toolbar opt-in: the non-persisted Continuous checkbox starts unchecked per app launch; it controls the next explicitly clicked Physics Preview, not an active runtime. It is disabled during admission conflicts and until Stop/join completes. Start applies the selected typed mode to trusted host tools and captures the current authored graph; opens the debugger through the existing panel message. No project-provided executable/mode or automatic launch. Continuous actual qualification now drives these controls using egui pointer events (not an OS window).
