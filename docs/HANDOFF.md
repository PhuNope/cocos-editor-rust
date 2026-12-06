# Handoff

## Shader pre-compilation and cross-bundle warmup — 2026-12-05
[SHADER_PRECOMPILATION_ROADMAP.md](SHADER_PRECOMPILATION_ROADMAP.md) pairs SP0–SP8 with Editor 13.22/13.23-SP, 8.14/8.15-SP, 5.12-SP and 15.10-SP. Engine b7ce6e3 implements planning-only SP0a package closure, boot/on-demand shader variant dedup, feature/target rejection, stable hashes (5/5 local tests, exact blobs verified). Actual offline compilation, GPU PSO warmup, late-load remote bundle activation, signed manifests, feature clipping and hot-update integration remain planned. No legacy fallback, no code/release/deploy in Editor. M5/E3/E7 critical; SP0b actual descriptor/evidence next.

## Feature Clipping / Web-Mobile-PC target refinement — 2026-12-05
[FEATURE_CLIPPING_AND_PLATFORM_ROADMAP.md](FEATURE_CLIPPING_AND_PLATFORM_ROADMAP.md) pairs FC0–FC8 with Editor 8.10–8.13-FC/5.11-FC/15.9-FC. Engine de4cf43 implements planning-only FC0a feature catalog and dependency resolver, 5/5 local tests passed (exact remote blobs verified); no physical clipping yet. Engine-owned catalog, discovered roots and preserve declarations for serialization/reflection/DLC, explicit target/backend/ABI/policy and actual device gates, measured size reports. M5/E3/E7 real runtime critical path; no legacy fallback, unsupported/untested target errors, no automatic release/deploy. Editor plan only.

## Runtime systems and content delivery refinement — 2026-12-05
[RUNTIME_SYSTEMS_AND_CONTENT_DELIVERY_ROADMAP.md](RUNTIME_SYSTEMS_AND_CONTENT_DELIVERY_ROADMAP.md) adds PS/TX/IN/CP paired work: Unity-style Particle modules and UI particle output, TextMeshPro replacing game Label/RichText, Input Actions/PlayerInput/UI, Content Groups/address/labels/external packages and signed content + permitted gameplay patch pipeline. CP5 replaces single ESM artifact limitation with package/chunk graph and registry/ABI contracts; restart activation default, live module swap opt-in later. Explicit target policy, no legacy runtime, no auto deploy/release. Planned; real M5/E3/E7/N2 gates before acceptance. Engine plan commit f720a9fdb99e26ea92dda38782f0715508023f6e.

## CURRENT POLICY — 2026-12-05: new runtime only

[UNIFIED_RENDERING_CANVAS_VFX_ROADMAP.md](UNIFIED_RENDERING_CANVAS_VFX_ROADMAP.md) supersedes all earlier legacy-default/opt-in/dual-renderer/legacy-fallback and separate legacy Build/Preview requirements below. V2 only; no Legacy selector or runtime adapter. M4b's module-only build is an internal stage/diagnostic in target architecture, not a parallel user-facing mode. Replace synthetic game preview and old source-copy pipeline with real engine V2 host. N0–N6/P0–P9 engine and Editor 10.4/11.13–11.14/13.16–13.20/15.7/8.5/4.1 cover world SpriteRenderer, three Canvas modes (Overlay no camera), new CPU ParticleSystem and GPU VFX Graph with collision. Old code is reference until replacement tests pass, then remove obsolete paths; optional offline migration/backup, preserve new staged build rollback. WebGL2 CPU simulation explicit, GPU compute targets separately qualified; no silent fallback. Do not delete unrelated working APIs. Planning only, no new runtime/UI acceptance.


Phiên mới đọc file này trước, rồi `docs/DEVELOPMENT_PLAN.md`, `docs/ARCHITECTURE.md`, `AGENTS.md`.
Cuối mỗi phiên đẩy code: sửa file này (entry mới trên cùng trong *Log*).

## State (2026-12-03)

- Ba repo: editor + `cocos-shared/` = [cocos-editor-rust](https://github.com/PhuNope/cocos-editor-rust), Dashboard = cocos-dashboard-rust, engine = cc-engine-custom.
- Prefab edit mode (phase 1.1) vẫn như phiên trước.
- Phase 1.2 nested prefab: `from_subtree` / `instantiate` / Create Prefab giữ link của prefab lồng. `refresh_nested` thay instance B trong file A, giữ override của A. `apply_prefab` ghi các host plain (một lượt), revert instance trong scene. Instance lồng nằm trong instance host đang revert thì không revert lần nữa. Prefab đang mở trong edit mode không bị ghi đè.
- Phase 1.3: property lệch prefab được vẽ đậm (label vẽ hai lần) và có thanh nhỏ ở Active. Chuột phải: Apply property / Revert property. Không Apply cả cây. Root name/position/rotation/scale không tính là override.
- Phase 1.4: Inspector của asset variant liệt kê override theo node / component / field (`list_overrides`). Revert một dòng gọi `revert_variant_override` (ghi lại file diff, refresh instance trong scene). Apply variant vẫn chỉ ghi `diff` (`PrefabVariant`), không ghi plain prefab.
- Phase 2.1 có implementation trên main: Vertex snapping (giữ V) trong Scene view khi kéo Move tool.
- Phase 2.2: Pivot/Center trên toolbar, mặc định Pivot (gốc root đầu tiên); Center là tâm world bounds của UITransform trong selection/subtree, fallback origin. Rect không đổi.
- Phase 2.3: Global/Local trên toolbar, Global mặc định. Local frame theo world X của selected root đầu tiên, Y vuông góc, fallback nếu scale suy biến; giữ frame lúc drag. Rect không đổi.
- Phase 2.4: Camera Bookmarks trong Scene toolbar, lưu theo project (`settings/project.json`, `camera_bookmarks`). Chỉ lưu world center + zoom, không lưu scene/selection; không đổi scene history.
- Phase 3.1: contract [SCENE_FORMAT_MAPPING.md](SCENE_FORMAT_MAPPING.md), inventory JSON và 5 fixture Cocos 3.8.8 thật từ engine HEAD 6f485e3c. Static check pass.
- Phase 3.2: native scene exporter có implementation trong `infrastructure/scene_export/`; Build opt-in tạo `scenes/current.cocos.scene`, legacy preview giữ nguyên. Runtime load chưa nghiệm thu.
- Phase 3.3: Prefab/Variant Exporter có implementation. Build opt-in `Export flattened prefabs` tạo `native-prefabs/<asset-relative-path>.prefab`, explicit flatten scene instances nếu bật cả native scene; nguồn không đổi.
- Phase 3.4/E2: cross-repo harness có code, chưa chạy. `cargo run --example export_runtime_fixtures -- ../engine-smoke-fixtures`, sau đó ở engine `npm run test:editor-export -- ../engine-smoke-fixtures`.
- `cocos-shared/engine-features/README.md` vẫn là source of truth.
- Workflow: push `main`. Chưa tag.

## Phiên này đã làm

## Rendering V2 and Light 2D (2026-12-05)
[LIGHT_2D_AND_RENDERING_V2_ROADMAP.md](LIGHT_2D_AND_RENDERING_V2_ROADMAP.md) controls new Editor 13.14–13.15, 11.7–11.12, 5.8, 15.6, 8.4 paired engine V0–V5/L0–L10 (R7/E10.1 refinement). Owner permits high-level engine renderer rebuild after ADR/real baseline; no duplicate Rust game renderer. Keep legacy projects and explicit migration/rollback. ScriptableObject Renderer2D settings, Light2D/ShadowCaster2D inspector and gizmos, normal/mask/emission import, tilemaps, pixel-perfect, Shader Graph and real lighting debugger. M5/E3/E7/R0 first; V1/R12a/R13a then L0/L1 + 13.14/11.7 vertical slice. No implementation or GPU/UI acceptance in this planning session.


- 2026-12-05 plan-only: reviewed CompositeCanvasRenderer d71aa0b and UIEffect d6c363c README + core sources/shaders. Engine R12–R20 and Editor 13.11–13.13/11.5–11.6/15.5/5.7/8.3 added. M4b CI 47329488570 success. Next M5/E3/E7/R0, then R12a custom shader vertical slice. No runtime code or actual render acceptance, no tag.


- M4b opt-in module-only Build Worker and Build Panel: optional serde-defaulted WebModuleBuildOptions in application BuildOptions, typed WebModuleOutputReport moved to application and re-exported by infrastructure. FsBuilder dispatches explicitly to trusted NodeWebCompiler + publish_web_modules with effective defines; legacy remains default, no scene/assets or runtime activation. Module mode rejects Preview/non-Web/native exports/legacy semantic preflight and empty roots; reserved legacy platform web-modules (case insensitive) rejected before touching output. BuildJob checks options and suppresses browser auto-launch. Build Panel adds experimental checkbox, editable entry/declaration path lists, incompatible-option validation, Build Modules label, disabled Browser Preview button, separate module report/fingerprint/output paths; context logs module-specific result. Added old JSON compatibility assertions, invalid mode test and actual Node-backed worker test in Windows CI. Previous M4a three CI jobs succeeded. New Rust/UI code not run locally. No actual graphical UI smoke, Rust toolchain unavailable locally, new CI pending. Module roots explicitly specified; no persistence beyond existing in-memory BuildOptions, no automatic entry discovery, no runnable browser/engine host, native scene integration, asset packaging or runtime acceptance. Module mode rejects legacy flags rather than silently changing them; switching off module mode restores legacy options but drops module root list. Preview in Editor stays existing path. No new dependencies/tag/release. Next M5 explicit browser runtime host/engine external contract and real engine acceptance; source-map composition separately.

- Prior process adapter CI 47319621276 SUCCESS. M4a experimental standalone Web module publication: infrastructure/build/web_modules.rs exposes publish_web_modules using NodeWebCompiler + verified in-memory artifacts + existing StagedOutput. Fixed build/web-modules destination; refuses to replace output without exact ownership marker .cocos-module-output. Writes bundle.mjs, map, index.json, report.json and module-output.json receipt with SHA-256/byte lengths, fingerprint, runtimeActivated:false and bootstrap export. No standalone ids.json in output; IDs reserved in project settings after staging. Output lock acquired before semantic lock; Publishing CAS before ID acceptance, holds pending project lock through publication; prior output remains on compilation/cancellation failure, existing StagedOutput rollback on rename failure. Two Rust unit tests for ownership/pre-cancellation and one actual Node->Rust publication/rebuild/failure/ID continuity fixture wired into Windows CI. Existing legacy build/web and preview unchanged. Module-only artifact, not runnable game output: no engine external cc provisioning, browser loader/HTML, Scene/Prefab/asset load, native runtime or Build UI activation. API requires explicit entry/declaration roots, fresh BuildControl, trusted Node tool. Source freshness is checked in child before exit, not a filesystem transaction through publication. Ownership marker protects unmarked directories, not hostile modification; same-directory two-rename rollback is not crash-atomic. IDs reserved before output rename remain on later publication failure. No local Rust toolchain; new code/tests not run locally, CI pending. Next M4b module-only opt-in Build Worker/Panel adapter and explicit configuration, then engine loader acceptance separately. No new dependency/tag/release.

- Prior Rust verifier CI 47315223771 SUCCESS. M3c.3b.2c Rust Node Web compiler adapter: extract shared ProjectLock, RunDirectory, bounded diagnostics and controlled direct-child wait into infrastructure/host_process.rs, reuse in existing semantic generator. NodeWebCompiler accepts trusted absolute Node/tool paths (host env COCOS_SEMANTIC_NODE and COCOS_WEB_COMPILER_TOOL), writes private request and empty stage outside project, removes NODE_OPTIONS/NODE_PATH/ESBUILD_BINARY_PATH, handles timeout/cancellation, verifies successful child artifacts using Rust consumer, checks prior ID bytes unchanged, returns PendingWebCompilation holding same settings/.semantic-generation.lock as semantic generator. Explicit accept_ids uses exclusive sibling temp, sync_all and same-directory replacement after checkpoint and original-byte comparison; preserves identities and keeps lock until pending is dropped. Three actual Node adapter tests added to Windows CI (lock/existing IDs/replacement/type failure, timeout/cancel, external mapping change/cancelled acceptance). No local Rust toolchain; compile and tests pending CI. No Build/Preview activation or automatic ID acceptance. ID acceptance is a separate reservation, not an atomic transaction with build output; cancellation racing the final rename or later publication failure can leave newly reserved IDs, which should not be reused for another identity. Lock protects cooperating writers only; external changes after comparison and source changes after Node exit are not prevented. Direct child kill/reap only, no guaranteed esbuild process-tree kill; diagnostic read bounded, file size not capped; cleanup best effort. No fsync directory/crash recovery guarantee. Pending result owns lock; keep it alive through publication. Next M4 staged artifact output and M6 opt-in worker integration; native/browser bootstrap acceptance separate. No new dependencies/tag/release.

- Prior CLI CI 47313220803 SUCCESS. M3c.3b.2b Rust staged manifest consumer: src/infrastructure/web_compilation.rs adds Serde request/options/report/manifest DTOs and independent verification of request hash, protocol, exact stage filenames, bounded plain-file reads, combined bundle size, SHA-256 and actual bytes. Reuse SemanticDocument -> SemanticIndex validation, require strict bindings and preserve previous IDs, require staged IDs equal index IDs; check report profile and source map version. Return verified in-memory code/map/metadata/IDs/report/fingerprint (no reread, no writes). Added 3 Rust policy unit tests and ignored actual Node-stage cross-language test invoked explicitly on Windows CI. Added pinned sha2 0.10.9 with Cargo.lock entries based on official crates.io-index metadata; no local cargo/rustc, lock resolution and compile/tests must be confirmed by CI. Independent stage verification only; caller must require successful trusted child exit, exclusive stage and immutable request bytes. Not a security boundary against hostile filesystem changes or forged producer manifest; no full report graph DTO/semantic validation, no source freshness after Node exit, no process adapter/cancellation, no persistent ID file writes or publication yet. Existing Build/Preview unchanged. Next process adapter and project lock/ID persistence, then staged output integration. No tag/release.

- Prior cache CI 47299890167 SUCCESS. M3c.3b.2a staged compilation CLI build-stage.cjs accepts versioned Web request JSON with absolute project root, explicit entries, previousIds and options; invokes internal compileAnalyzedWeb with pinned TS/esbuild. Requires an empty plain stage outside project root, writes five fixed exclusive artifacts (bundle.mjs, bundle.mjs.map, index.json, ids.json, report.json), verifies observed inputs and request bytes again after staging, then writes manifest.json last with request SHA-256, fingerprint, exact artifact sizes and hashes. Rejects changed prior IDs and invalid requests; best-effort removes its own files on error. No source writes or actual ID persistence; host must validate and accept staged IDs. Three local Node22.16.0 tests PASS using injected compiler, exact tested blob verification. Added actual Node child-process CLI integration test for successful stage, repeat with accepted IDs and type failure; full CI pending. See MODULE_AND_PLATFORM_BUILD_PLAN.md.

- Prior analyzed Web CI 47298356934 all three jobs SUCCESS. M3c.3b.1 opt-in single-entry in-memory Web build cache: createAnalyzedWebCache binds a project root and fixed TS/esbuild/system adapters. build-cache.cjs owns request snapshot/key, accepted persistent-ID mapping, replay of previous input observations, isolated cloned hit result, fail-closed miss/recompile, exclusive build/clear, and a 48 MiB serialized-result admission limit. Successful builds return cache.status hit/miss; new IDs must be passed back before a hit is allowed. compileAnalyzedWeb internally retains revalidation closure with private fingerprint input snapshot; public bundleAnalyzedWeb API remains unchanged. Three actual local Node22.16.0 cache-policy tests PASS with injected compiler; exact blobs verified. Added real esbuild integration fixture counting calls and checking declaration/lockfile/defines invalidation, caller mutation isolation and failure; new CI pending. See MODULE_AND_PLATFORM_BUILD_PLAN.md.

- Prior virtual path fix CI 47294404366 SUCCESS across host/Windows/Linux. M3c.3a target-scoped semantic analysis and observed compilation: indexCheckedProgram extracts the existing semantic index logic from the checked Program; analyzeWebTarget builds a strict conditional Web graph from explicit project asset .ts roots, indexes only authored asset sources (including type-only interfaces), rejects editor-only sources and decorated class modules not reachable at runtime. bundleAnalyzedWeb derives fresh strict metadata, adds explicit roots to generated bootstrap imports, compiles the checked generated graph and returns metadata/IDs plus SHA-256 fingerprint after rechecking observed physical inputs across analysis and bundling. No project writes or cache. Legacy analyze and existing bundle APIs retained. Added 3 target-analysis tests (defines/ID stability, explicit runtime roots, input mutation) and one actual ESM fixture testing deterministic fingerprint, explicit undecorated entry execution and mutation during bundling. New revision not run locally; full CI required. See MODULE_AND_PLATFORM_BUILD_PLAN.md.

- M3c.2b second Windows regression follow-up: CI 47288776284 at 8d81dfd host-tools/Linux succeeded, Windows failed at generated pipeline/alias tests. All 3 standalone ComponentQuery tests, generated rejection test and junction lowering test passed; virtual read returned undefined for a generated file through original path, and read returned untransformed authored source despite successful lowering report. Fix virtual overlay lookup: first use direct lexical key, otherwise canonicalize closest existing physical ancestor and append nonexistent suffix, for readFile/fileExists/directoryExists/realpath. Keep insertion lexical/canonical validations and use ancestor-aware generated-parent check. Add two focused actual Node22.16.0/TS5.8.3 tests: all nine root/alias/canonical entry/lookup combinations (generated files/dirs, transformed existing source, missing path, no disk writes); symlink/junction parent and override escape rejection. Local Linux tests 2/2 PASS. Add both to host npm suite and Windows explicit tests. Verify exact tested blobs before pushing. Windows CI has not yet accepted the fix; do not claim M3c.2b full acceptance. The canonical alias lookup is for trusted build-local filesystem, not a hostile filesystem sandbox; extra existence/realpath probes may cost time, no memoization or full input freshness. No Rust/UI/native activation. Target-scoped semantic analysis/fingerprint remains pending. No dependency/tag/release.

- M3c.2b Windows regression follow-up: CI 47266983887 failed only Windows Execute experimental Web module bundles (8/9 passed; generated bundle test reported zero class/interface lowerings; host-tools and linux-x11-probe succeeded). Likely root identity mismatch between canonical graph/checker and original project path in lowering. Canonicalize root and source paths through the same filesystem system passed to lowering, normalize entry root before constructing generated pipeline, verify checked Program contains every graph module (case-fold only on case-insensitive host). Add project alias regression (junction on Windows, symlink on Linux), and run component-query/generated-pipeline suites explicitly on Windows before bundle tests. No tests run locally for this revision; diagnosis and fix need actual Windows CI confirmation. No change to generated bundle APIs or native runtime. Do not claim prior M3c.2b full acceptance. Target-scoped analysis/fingerprint is separate and remains pending until acceptance of the fix. No dependency/tag/release.

- Prior bootstrap CI 47264585484 SUCCESS. M3c.2b opt-in generated Web pipeline: virtual-modules.cjs exposes exactly three reserved generated modules and captured existing-source overrides through compiler readFile/fileExists/directoryExists/realpath; rejects existing generated paths and invalid canonical parents/overrides, no source writes. generated-pipeline.cjs composes conditional overlay, generated registry/bootstrap and bindings, initial strict graph + checked Program, compiler-aware class/interface query lowering, active-ID validation, then post-transform graph/capability/typecheck. Reject authored runtime edges to generated modules to avoid early bootstrap evaluation. bundleGeneratedWeb generates bindings from same supplied index and passes final captured graph/sources directly to esbuild (no third graph scan), returns preparation/lowering summaries. Existing bundle APIs retained. Three actual local Node22.16.0/TS5.8.3 graph/checker tests PASS using minimal equivalent engine symbol resolver fixture, exact module/test/typecheck blobs verified before publish. Actual ESM VM bootstrap execution test added to CI; local esbuild unavailable. See MODULE_AND_PLATFORM_BUILD_PLAN.md.

- Prior interface registry CI 47263125000 SUCCESS. M3c.2a standalone generated runtime bootstrap: runtime-bootstrap.cjs projects strict metadata through interface registry generator and emits temp/generated/interface-registry.ts + runtime-bootstrap.ts (matching serialization-bindings.ts remains generated by existing generateBindings). Explicit initializeGeneratedRuntime shares a single Promise, registers interfaces before sequential literal dynamic imports of deduplicated indexed class modules, then loads bindings and validates ManagedGraphCodec before returning hostSchemas and createCodec(external?) factory. Failure stays rejected, no retry or partial ready context. Caller must initialize engine first and load scene only after readiness. Asset class modules restricted to project assets/*.ts (no declarations, editor directory or node_modules, traversal/absolute paths); no source writes/execution by host generator. Three local tests PASS on Node22.16.0/TS5.8.3 with mocked module loader and codec, exact new module/test blob verification. Fourth test added to bindings suite compiles generated bootstrap and actual shared codec against fixture cc and roundtrips managed identity; CI pending. See MODULE_AND_PLATFORM_BUILD_PLAN.md.

- Prior ComponentQuery CI 47261600967 SUCCESS. M3c.1 standalone Generated Interface Registry: interface-registry.cjs projects strict binding metadata v3 into deterministic persistent-ID -> ccclass-ID lists for ComponentQuery. Keeps active interfaces with empty lists and abstract component implementations for runtime inheritance; excludes plain managed classes and inactive historical IDs. Validates ID uniqueness, active interface consistency, required lowered query IDs, duplicate class IDs/references and component module paths. Returns generated TypeScript with explicit registerGeneratedInterfaces() and sorted componentModules metadata for future bootstrap. No ID allocation, source write, auto-registration, class import or Build activation. Three local Node22.16.0/TS5.8.3 tests PASS; runtime fixture executes shared ComponentQuery source with mocked cc Node/Component/js, not actual engine. New fourth integration test feeds real semantic analyzer with inherited component implementation, CI pending. See MODULE_AND_PLATFORM_BUILD_PLAN.md.

- Prior conditional bundle CI 47259644533 SUCCESS. M3b.3a standalone compiler-aware ComponentQuery lowering: component-query.cjs consumes a checked TypeScript Program, resolves the actual cc.Node/cc.Component signature owner via symbols.cjs, changes type-only overloads for the four component query names. Class queries require an existing runtime value binding to a Component subclass; interface queries resolve declaration file#name to a supplied persistent interface ID, insert collision-free cc helper imports, preserve receiver once and optional boolean for getComponentsInChildren interface overload. Duplicate/invalid IDs, missing IDs, type-only class binding, unsupported type/optional/super shapes fail for recognized overloads. Explicit native constructor/string overloads and unrelated methods unchanged. Returns changed source strings, required interface IDs and counters, no file writes. Three local tests pass with actual Node22.16.0/TS5.8.3 and a minimal equivalent engine symbol resolver fixture; full repository resolver and tests pending CI. See MODULE_AND_PLATFORM_BUILD_PLAN.md.

- Prior checked bundler CI 47257884352 SUCCESS. M3b.2 conditional source preparation: opt-in bundlePreparedWeb applies one build-local read overlay before strict graph/typecheck and esbuild. Whole-line // #if (or bare #if), #elif, #else, #endif; nested bounded grammar !/&&/||/parentheses and identifiers, true/false; BUILD/WEB enabled, EDITOR always false, other flags explicit. Invalid grammar/duplicate branches/unclosed directives fail even in inactive branches. Mask excluded text while preserving UTF-16 offsets and CRLF/LF/CR; never write source. Only canonical authored asset JS/TS files, excluding declarations and node_modules; first-read cache shared with type-only compiler reads. Summary profile web-conditional-v1, effective defines, prepared file and masked line counts. Four actual local Node22.16.0/TS5.8.3 tests PASS including graph+checker fixture (local module/test hashes verified before publishing); new esbuild debug/release execution test and host suite added, full CI pending. See MODULE_AND_PLATFORM_BUILD_PLAN.md.

- Prior M3a CI 47254894104 SUCCESS. M3b.1 checked Web bundler: opt-in bundleCheckedWeb calls checkWebTypes on the captured runtime graph sources before esbuild, fixed TS5.8.3 strict Web profile (ES2020/DOM, Bundler/browser, noEmit, isolatedModules, verbatimModuleSyntax, legacy decorators, types:[]). Explicit project-contained .d.ts roots (e.g. cc declarations), db://assets alias in compiler resolution, compare known graph type candidates for matching import/require mode. Return typecheck summary only on success; old bundleWeb remains unchanged. Three CI tests added (typed graph/cc fixture with actual bundle execution and fail-before-esbuild; missing types/no implicit Node types/unchecked API; captured source consistency). Local standalone smoke with actual TS5.8.3 and a minimal fixture resolver confirmed cc declaration, db alias, source snapshot and TS2322; local checked module blob ce82dd892ac7787ab58d15460e67b8cc1ab30384. Full graph+esbuild tests not run locally because esbuild unavailable; verify new CI. See MODULE_AND_PLATFORM_BUILD_PLAN.md.

- Prior M2c CI 47251339945 SUCCESS. M3a experimental Web bundler: host-only esbuild 0.25.12 exact dependency; bundleWeb uses strict M2 graph and captures the inspected source text in memory. A dedicated plugin resolves only validated importer/kind/specifier edges, no fallback, and loads the captured source; rejects CommonJS require(cc), import attributes and unexpected output imports. Single entry ESM ES2020, no splitting, linked source map, preserved legal comments, legacy decorators, no implicit polyfill, no output writes or authored-code execution by production adapter. Four tests added: actual ESM/CJS/TS/JSON/conditional exports/cycle/identity/dynamic import execution in Node VM without Node globals; decorators and cc external; negative policy/unvalidated edge; captured-source consistency. Host CI and Windows invoke actual bundle tests. Local npm registry DNS unavailable, esbuild not installed, tests not run locally; new CI required. See MODULE_AND_PLATFORM_BUILD_PLAN.md.

- Prior M2a/M2b CI 47161762009 SUCCESS. M2c Web portability baseline: opt-in buildPortableModuleGraph uses graph's same-read inspectModule hook. Conservative AST policy rejects direct Node global value references (process, Buffer, global, __dirname/__filename, setImmediate/clearImmediate), explicit global-object members, require aliases/property/optional calls, module references except module.exports, eval/Function and import.meta.resolve. Static require/module.exports remain candidates; graph rejects computed specifiers. Project assets/editor (case-insensitive) and .editor-only directories are rejected. Resolver explicitly diagnoses .node specifiers and tests backslash/NUL validation. Graph resolution/policy errors carry target and first-discovered entry-to-importer chain; JSON matching case-insensitive. Four actual local Node22.16.0/TS5.8.3 tests PASS; host npm test extended. New CI pending; see MODULE_AND_PLATFORM_BUILD_PLAN.md.

- M2b AST graph baseline: explicit runtime entry list, iterative traversal of local and transitive npm files through M2a resolver, source-positioned import/re-export/require/import-equals/literal dynamic import edges; explicit type-only declarations skipped, JSON validated, cc external, canonical module identity, deterministic graph v1 and iterative SCC including self loops. Computed dependencies, malformed syntax/JSON and unresolved reachable candidates fail with diagnostics. Limits 2048 modules, 16384 edges, 32 MiB decoded source text. Four local Node 22.16.0 / TS5.8.3 tests passed; host CI npm test extended. Standalone API, no Build activation. Prior M2a host CI succeeded, full matrix pending at check. See MODULE_AND_PLATFORM_BUILD_PLAN.md.

- Prior direct Node cancellation/shutdown CI 47152720497 SUCCESS at 38e1dd7. M2a Web resolver spike: tools/semantic-index/module-resolver.cjs exports targetOptions and createModuleResolver using pinned TS5.8.3 Bundler resolution, browser custom condition and per-edge import/require mode. Separate declaration and runtime candidates, project-relative canonical paths, local db://assets alias, JSON, exports encapsulation, nested npm resolution, cc external; reject Node builtins, missing/type-only modules, unsupported extensions/targets and out-of-project resolved paths. No module execution or install. Three actual local Node22.16.0 tests PASS using global TS5.8.3; CI npm test includes them. Standalone API only, not yet used by semantic Program or Build. New CI pending. See MODULE_AND_PLATFORM_BUILD_PLAN.md.

- Editor CI [47146402930](https://github.com/PhuNope/cocos-editor-rust/actions/runs/47146402930) at decf3d1 SUCCESS; earlier staged-only run 47144929056 cancelled by newer push, covered by combined successful revision. M3 cancellation/shutdown: production NodeSemanticGenerator observes the same BuildControl during child polling (20ms interval), kills/reaps the owned direct child on cancel, checks before/after generation and freshness; normal window close defers until active BuildJob reports completion, disables pending browser launch, and stops pumping new UI commands. Publication gate remains non-cancellable. No process-tree termination or forced-exit guarantee. New regular and explicit actual Node cancellation tests pending CI.

- M3 background Build/Browser Preview: message handlers submit owned scene/metadata snapshot to one worker via BuildJob, poll on frame pump, stage progress + cooperative cancellation, atomic cancel/publication boundary, browser only on successful report. Package operations and builds are mutually exclusive in EditorContext. Asset walk fails on enumeration errors/missing assets and unsupported symlink/special entries. Synchronous Builder API retained for tools; no target compiler or native registry activation. Four new tests written; CI for staged output was still in progress when checked; new tests not run locally.

- Prior semantic Build/Browser Preview CI [47138436436](https://github.com/PhuNope/cocos-editor-rust/actions/runs/47138436436) SUCCESS at 780b195; Dashboard CI 47123389721 SUCCESS at 7ea4e74. M3 staged output: FsBuilder writes all artifacts/report into a same-filesystem per-output locked stage, then renames old output to previous, publishes stage and rolls back on rename failure. Report paths always refer to final output. Existing output is retained on preflight or reported generation failure. Stale lock/failed rollback requires manual recovery; no atomic exchange, crash durability, worker/cancellation, target compilation or native acceptance. Five new tests written; new revision CI pending.

- Fingerprint CI run 47131441126 all green (36 host tests, 86 workspace tests/platform, 2 explicit Windows integrations). S1a/M3 opt-in semantic preflight checkbox, shared Build/Browser Preview FsBuilder path, host env config, refresh+freshness gate before output clear, report summary, npm busy guard. 3 regular + 1 real CI test added, new revision pending. Existing legacy/native runtime unchanged.

- S1a: previous Rust generator service accepted in CI run 47126544124 (all jobs SUCCESS). New SHA-256 compiler-observation fingerprint v1, snapshot --check read-only IDs, checked_snapshot invalidates on mismatch/error, has_snapshot presence only. 2 JS tests + 1 Rust test and real roundtrip extended, new CI pending.

- G0 pinned Editor run 47123641431 all green; Dashboard run 47123389721 both jobs green 8/8 tests + locked debug builds. S1a SemanticGenerationService/NodeSemanticGenerator staged strict snapshot, explicit absolute tool paths, project lock, timeout, fresh outputs, reject stale state on failure. 1 JS + 3 regular Rust + 1 explicit Rust-to-Node test added; new revision chưa nghiệm thu. No native/UI activation.

- G0 Editor run 47121983572 at bc15677: all jobs SUCCESS, Linux X11 + Windows MSVC each 82 workspace tests PASS, Windows actual producer JSON test 1/1 PASS, debug builds + exporter fixture generation PASS, host 33 tests PASS. Pin Rust 1.100.1 verified on both runners; Cargo.lock unchanged. Dashboard CI added separately 7ea4e74; results pending. Native E2/UI acceptance remains open.

- G0: add Editor verification workflow host tools/Windows MSVC/Linux X11 probe, remove hardcoded GNU dlltool path, document machine-local setup, actual strict generator JSON fixture → Rust explicit ignored test. Cargo.lock untouched. No local Rust toolchain; CI acceptance not yet established. See CI_AND_TOOLCHAIN.md.

- S1/S1a Rust metadata adapter: domain/semantic.rs typed v3 recursive schemas, validation/candidate query; application SemanticMetadataSource port and infrastructure JSON reader (8 MiB). Five new tests in tests/semantic_metadata.rs, chưa compile/chạy do Cargo/Rustc absent. No integration into SchemaRegistry/Inspector/Build, TS code unchanged.

- S1a generated bindings: strict semantic mode, binding-fields.cjs merges inherited @property/serialization fields, generate.cjs emits actual named constructor imports + managedBindings/hostSchemas, stable IDs and deterministic regenerate. 13/13 semantic/generator tests PASS incl actual shared codec roundtrip with fixture cc native stubs; 20/20 runtime regressions PASS. Runtime unchanged, Engine docs only.

- S3/S3b inline object: exact registered class by-value schema/codec, nested managed/external refs, shared quota, preflight, callback order; transitive asset scope validates registered candidates even null/empty. Actual TS5.8.3 strict ES2015 compile + 20/20 Node tests PASS. Sync Engine; update fallback dts.

- S3b external resolver baseline: ExternalReference.ts, optional port/scope in ManagedGraphCodec, canonical preloaded Asset/SO/Node/Component identity in fields/map/record, duplicate/alias/type/scope preflight. TS5.8.3 strict ES2015 + 16/16 Node tests PASS; tested code hashes matched. Sync list/IDE declarations and legacy routing updated.

- S3/S3b: ManagedGraphCodec hỗ trợ typed Record/Partial và SerializableMap, nested values, shared managed key/value/field identity, deterministic Record/order Map, preflight duplicate/unsafe/dangling key validation. TS5.8.3 strict ES2015 + 12/12 Node tests PASS, code/test blob hashes khớp. Update fallback dts/import routing; sync Engine.

- S1/S2 standalone runtime: public zero-arg decorators, SerializableMap native Map wrapper, ManagedGraphCodec explicit trusted bindings + two-pass graph validation/hydration, alias/cycle/stable IDs/callbacks. TS5.8.3 strict ES2015 compile + 7/7 Node tests PASS, code/test hashes matched. Added exports, IDE dts, sync list/legacy reroute. Existing native/legacy loader unchanged.

- S1/S1a v3: symbols.cjs canonical configured cc symbol resolution (alias, _decorator.ccclass destructuring), category/ISerializable heritage/managedEligible preliminary check, external-reference schema Asset/SO/Node/Component keys/values, SO scene-ref diagnostic. 10/10 actual Node tests PASS TS5.8.3; all four git blob hashes match local. Ambient fixture cc declarations only, chưa actual runtime.

- S1/S1a v2: tách schema.cjs, register class IDs trước field scan, baseClassIds/abstract/category, recursive @SerializeReference() class/interface/null/array, @SerializeRecord() Record/Partial/enum keys, @SerializeMap() generic typed map + managed object key. 7/7 Node tests PASS (TS5.8.3), cả 3 git blob hashes khớp source đã test. Chỉ discovery CLI, fixture stubs, chưa public decorators/codecs hoặc Rust/engine integration.

- S1a baseline: tools/semantic-index/{index,test}.cjs + package.json (TS5.8.3 exact), semantic Program/TypeChecker, interface IDs persistent file#name, implements/inheritance, zero-arg SerializeReference interface/null/array schema; 4/4 node:test PASS with global TS5.8.3/Node22.16.0, local tested blob IDs match upload. No Cargo/engine execution.

- Owner muốn không nhập interfaceId thủ công. Bổ sung S1a tự generate từ TS Program/TypeChecker chung Editor index và Build M2/M3, persistent IDs, explicit implements discovery, generated registration, generic ComponentQuery transform optional. Docs-only, chưa code.

- Owner yêu cầu type riêng cho Object key: thêm S3b SerializableMap<K,V> / SerializeMap vào SERIALIZATION_ROADMAP.md; key identity, ordered entries, Inspector/undo/clone/prefab/native acceptance. Docs-only.

- Owner yêu cầu SerializeReference/SerializeRecord. Thêm SERIALIZATION_ROADMAP.md, 9.6/E8.2-S S0–S7, host-local managed identity/cycle, typed Record, schema/Inspector/Prefab/SO/native export acceptance. Docs-only; chưa sửa TS/Rust codec. API và JSON minh họa là proposed.

- Owner yêu cầu so sánh Unity URP. Đã thêm RENDERING_TOOLS_ROADMAP.md, Phase 13.5–13.10 + 11.4/15.4, đồng bộ engine E9-R0–R11 (a63bed3). Graphics/Quality profile, render features, volume/camera, 2D lights, shader graph -> Cocos Effect, frame debugger. Source audit CRP có sẵn nhưng E2 legacy chưa nghiệm thu; docs-only, không sửa renderer.

- Owner yêu cầu nghiên cứu Unity Editor/Engine và Cocos Creator/Engine, nâng cấp toàn diện. Đã thêm [EDITOR_CAPABILITY_ROADMAP.md](EDITOR_CAPABILITY_ROADMAP.md) với nguồn chính thức, gap matrix, 9–17 + 5.4–5.6, gates G0–G3 và mapping Engine E7–E15. Bỏ giới hạn dài hạn 2D-only, terrain/particle nay planned. Giữ Rust Editor/TS runtime, không port Unity. Docs-only, không có feature mới hoặc test mới ở editor.

- 4.0/E5 M1 baseline: `application/packages.rs` (PackageManager port, action/status, registry name + exact stable version validation), `infrastructure/packages.rs` (NpmPackages), EditorContext worker/poll, Build Panel collapsible Project packages. Initialize không overwrite; explicit lock/restore/add/update/remove, không auto install; `--ignore-scripts --no-audit --no-fund --workspaces=false --global=false --package-lock=true`. `node_modules/` gitignored. Không đụng engine dependencies/preview. 3 Rust unit tests thêm, chưa chạy. Test npm CLI trực tiếp trong sandbox với temporary manifest và lifecycle canary: npm 10.9.2 lock-only + ci offline PASS, marker không sinh; không phải test Rust adapter.

- Chủ repo yêu cầu mở rộng Engine import thư viện JS/TS không phụ thuộc Node runtime và Editor build game đa nền tảng. Đã chốt roadmap Phase 4.0/E5 và Phase 8/E6, thêm [MODULE_AND_PLATFORM_BUILD_PLAN.md](MODULE_AND_PLATFORM_BUILD_PLAN.md), cập nhật Plan/Architecture/AGENTS. Chỉ tài liệu, chưa code hoặc test mới.

- Phase 3.4/E2: Rust example sinh fixture bằng chính exporter 3.2/3.3, base + variant override, SceneAsset có Canvas/Camera, mixed Euler, UITransform, SpriteFrame, script E2Probe/E2Stats scalar/vec/array/nested/node/Prefab refs, flattened snapshot. Manifest v1 ghi cuối. Engine repo thêm standalone Chromium smoke runner build ESM và native deserialize/Details/instantiate; so sánh graph/value/reference và clone isolation. Không thêm dependency Rust, không đổi format lưu, không sửa engine core.

- Phase 3.3: `scene_export/prefab.rs` PrefabCatalog resolve UUID trước, fallback URL, cache, cycle/depth guard cả variant/nested; validate topology, stale overrides, removed root/parents, ambiguous added IDs trước domain `apply_overrides`. Giữ nested snapshot đã materialize, không instantiate lại. Chung `export_graph` cho scene/prefab, `LinkPolicy` default Reject; native prefab có `cc.Prefab`, `cc.PrefabInfo`, `cc.CompPrefabInfo`, local stable fileId, không SceneGlobals. Build preflight tất cả native artifacts trước clear, report native_prefabs và warnings; giữ legacy assets/preview. 7 integration tests mới trong `tests/prefab_export.rs` chưa chạy.

- Phase 3.2: graph allocation kiểm tra root/topology/ID; exporter serialize object table, remap globals, local TRS/Quat YZX, 8 builtin mapping, strict unsupported field, typed scalar/Vec/Color/array/object/node/component/asset refs. Project registry `settings/cocos-export.json` là input rõ ràng, asset phải nằm trong build walk. Build checkbox mặc định off, preview bỏ qua, preflight trước khi clear output cũ; report path và warning. 6 integration test trong `tests/scene_export.rs` (chưa chạy); không đổi domain/engine.

- Phase 3.1: đối chiếu domain scene/prefab/value, builtin schema, SceneFormat.ts, Cocos templates + dynamic deserializer + Quat.fromEuler. Chốt native object table opt-in, giữ nguyên editor save và legacy `current.scene.json`. Mapping 8 component/59 property trong `data/export/cocos38-mapping.json`, fixture gốc + checker. Hàm checkContract chạy pass trên JSON lấy từ repo: 5 fixture, 51 object, 82 reference. Không đổi engine/TS runtime.

- Phase 2.4: module `application/camera_bookmarks.rs` (`CameraView`, `CameraBookmark`, `BookmarkEdit`), field default rỗng trong `ProjectProfile` (JSON cũ tương thích), `EditorContext::edit_camera_bookmark` persist qua port trước khi đổi live profile. UI toolbar Bookmarks mở vùng inline có Save new, restore bằng tên, Update, Delete và lỗi; toolbar wrap khi dock hẹp. Lưu world center + zoom, clamp zoom khi restore, không ghi runtime camera/scene. 3 unit + 2 integration tests với fake SettingsStore.

- Phase 2.3: `TransformSpace`, `GizmoAxes`, `move_delta`, `scale_in_frame`, `projected_local_scale` trong `scene.rs`. Vẽ/hover hit-test/drag dùng cùng frame; Ctrl snap lượng dịch chuyển theo frame (thay vì làm tròn local position từng node), V snap chiếu correction lên trục đang kéo. Scale nhóm theo frame, chiếu world scale về local TRS giữ local rotation. Rotate chung Z trong 2D; reference ray theo space. 7 unit test mới, chưa chạy.

- Phase 2.2: `PivotMode`, `selection_origin`, `bounds_center`, `rotate_about`, `scale_about`, `scale_about_local_axes` trong `scene.rs`. Chốt origin khi bắt đầu Rotate/Scale, Position + Rotation/Scale trong cùng `Batch`/gesture. Bỏ qua parent không invert được. Single node giữ tâm kể cả off-anchor; multi-node orbit chung. 4 unit test mới. Không sửa anchor hoặc scene khi toggle.

- Phase 2.1: khôi phục implementation còn thiếu trên HEAD cũ. Chụp world vertices khi bắt đầu gesture, tìm cặp vertex gần nhất trong 24 px, loại toàn bộ cây đang kéo và node inactive; fallback pivot cho node không có UITransform. Axis X/Y chỉ chỉnh đúng trục; Ctrl grid snap nhường V. Marker điểm hút, toolbar hint và 3 unit test hình học. Scene edit vẫn qua `execute_gesture`.
- Domain không đổi. Logic nằm trong presentation (`scene.rs`: `world_corners`, `nearest_vertex`, `nearest_vertex_pair`, `constrained_delta`).

## Chưa kiểm chứng

- S3/S3b standalone explicit schemas: external refs/inline class codec/generated bindings, Rust/Inspector/Prefab/SO/native loader chưa làm. Graph v1 additive tags, codec cũ không đọc tag mới; legacy loader giữ nguyên. Cargo/engine tests chưa chạy, callbacks no rollback, Record only enumerable string keys, collection by value. Xem checkpoint.

- S1/S2: actual Cocos/TS4.9 build and Rust tests not run; Cargo/Rustc absent, GitHub direct DNS unavailable. No generated bindings/Rust metadata adapter, Record/Map persistence, external resolver, native prefab/SO/scene integration. Trusted per-host registry/factory/schema and parsed JSON only; callbacks no rollback; unknown fields fail. Old compiled engine declarations require rebuild. See SERIALIZATION_ROADMAP.md checkpoint.

- v3: configured cc module identity != verified genuine declarations/runtime; managedEligible preliminary, inherited constructor access and full class constraints pending. Builtin class IDs limited/need native verification. Transitive SO scope, explicit args, real public decorators/Map/codec, Rust adapter/Build/registry, canonical asset resolver and native load pending. Cargo/Rustc absent, direct GitHub DNS failed. Existing editor/engine not changed.

- S1/S1a v2: category và decorator/SerializableMap nhận diện qua symbol name, chưa canonical cc origin/eligibility; external asset/SO/node/component descriptors, explicit descriptors, generic aliases/union/readonly array/tuple, enum value constraints, package scope, rename/watch, runtime codecs và integration chưa làm. Cargo/Rustc thiếu, E2 chưa chạy. Xem checkpoint trong SERIALIZATION_ROADMAP.md.

- S1a CLI only, no Editor/Build/registry/transform, no M2 complete, no Record/Map inference or class eligibility/rename migration, no external package/interface namespace/generic/merged support, no editor-only filtering. StrictNullChecks required (sample strict:false), decorator origin not checked; no tool lockfile yet. Do not use old output on nonzero exit. Cargo/Rustc absent, GitHub direct DNS fails; E2 blocked.

- M1: chưa Cargo build/test/UI (Cargo/Rustc không có, direct GitHub DNS lỗi được kiểm tra lại). UI chỉ direct dependencies, dev list read-only; add/update exact stable x.y.z, registry names; manifest sửa tay cho spec khác. node_modules/lockfile indicator chỉ existence, không chứng nhận lock consistent hoặc installed version. npm ci kiểm tra lock; chưa tree, offline/cache option, cancellation, lock concurrency giữa nhiều editor process, transactional npm rollback, IDE resolution audit, npm compatibility Windows thực tế. Npm output không log để tránh leak private registry credentials; failure chỉ exit status, xem npm logs/terminal. Không claim CommonJS/ESM import runtime. E2 vẫn pending; M1 là task độc lập làm song song do blocker.

- Phase 3.4/E2: sandbox có Node v22.16.0 và Chromium, không Cargo/Rustc, GitHub direct DNS lỗi; chưa chạy fixture generator, Cargo test, ccbuild hay browser smoke thực tế. Engine fork Jest setup thiếu tests/; dùng standalone runner. Deferred asset injection bằng SpriteFrame rỗng + Prefab fixture, chưa import texture/.meta/bundle, chưa init director/game/render/lifecycle. Round-trip chỉ export -> engine object graph assertions, chưa reverse importer. E2 acceptance chưa pass; không chuyển sang Phase 4 trước khi xử lý failure.

- Phase 3.3: không có Cargo/Rustc và DNS GitHub trực tiếp lỗi; chưa compile/test/screenshot hoặc deserialize/instantiate engine. Flatten chỉ snapshot cuối cùng, không native nested instance/variant inheritance, không tự refresh snapshot nếu base thay đổi; không sửa nguồn. Variant added ID collision, duplicate node/component ID, stale override, thiếu/excluded dependency hoặc unresolved reference sẽ fail (không đoán remap). Existing domain copy/instantiate/remap có thể để Value::Node stale; exporter không thể phát hiện reference trỏ sai nhưng vẫn tồn tại. Cần test/correct editor-side remapping riêng. Build registry asset/class vẫn explicit; chưa import/bundle. Opt-in prefab export xử lý tất cả prefab trong runtime build walk, nên một asset lỗi làm fail preflight. Native prefab IDs/format chưa được Cocos xác nhận.

- Phase 3.2: container có Node nhưng không có Cargo/Rustc; GitHub DNS trực tiếp không resolve. Chưa compile/test/screenshot hoặc load bằng engine. Registry user cung cấp runtime IDs và field map, chưa tự đọc .meta hoặc kiểm chứng class đã register; chưa import/bundle asset. Strict mặc định từ chối prefab links (Phase 3.3 có opt-in flatten), Graphics, unknown builtins/script/field; nonempty tag warning, null Canvas camera/SpriteFrame warning. Fail-fast một diagnostic; không tự sửa scene. Preflight giữ output cũ khi export lỗi, không phải transactional toàn bộ build. Sample main.scene hiện chưa xuất strict thành công. 

- Phase 3.1: chưa chạy Node CLI trên checkout, Cargo hoặc engine deserializer; chỉ chạy hàm static check trong phiên kết nối GitHub. Cargo/Rustc không có, GitHub direct DNS lỗi. Asset UUID editor khác runtime UUID/subasset; cần resolver, class ID registry. Sample main.scene có Graphics shape, script và Canvas camera null, chưa phải strict load/render fixture. Native prefab override/variant chưa map, flatten phải explicit. Không claim engine load/byte compatible.

- Phase 2.4: chưa build/test/screenshot (container không có Cargo/Rustc; GitHub DNS trực tiếp không resolve). Cần test menu hẹp, restart thật, nhiều project, lỗi ghi file và khôi phục sau đổi min/max zoom. Bookmark theo project, không theo scene, không tự chuyển scene; Reset Project Settings xóa bookmarks theo default; chưa có rename riêng (Save new + Delete). Existing SettingsStore xử lý file như trước, không thêm adapter.

- Phase 2.3: chưa build/test/screenshot do không có Cargo/Rustc, DNS GitHub trực tiếp không resolve. Cần test Local với parent xoay/scale, multi-select, hit handle, Ctrl/V, undo, scale âm/zero. Non-uniform scale lệch trục được xấp xỉ bằng projection về local TRS (có thể lệch tâm hình học nếu shear); không lưu shear. Global/Local là panel state chưa persist; Rotate 2D không khác trục Z. Toolbar có thể chật khi dock hẹp.

- Phase 2.2: build/test và screenshot chưa chạy (container không có cargo/rustc, GitHub DNS trực tiếp không resolve). Cần test 2D UI, single/multi, parent rotated/scaled, Undo/Redo. Multi-node group rotate/axis scale dưới parent non-uniform scale hoặc node xoay khác nhau chỉ giữ world origin orbit + local TRS, không biểu diễn shear. Phase 2.3 đã thêm Local/Global axis, xem giới hạn mới; Rect vẫn như cũ. Pivot/Center là state trong panel, chưa persist.

- Chuột thật: Apply prefab lồng, chuột phải Apply/Revert property, label đậm, danh sách override của variant, Revert một dòng, vertex snap với nhiều sprite.
- `cargo test` cả crate editor: sandbox không bật được `x11`/`wayland` của `winit` khi `eframe` tắt default features.
- Variant của host không được rewrite khi Apply B (chỉ file plain). Apply một property không sửa file prefab cha đang nhúng B; instance trong scene thì có, nếu giá trị còn bằng giá trị cũ.
- Node thêm vào trong nested instance mà chính nó là prefab khác: link được giữ nếu id không bị đổi khi diff. Chưa thử trên UI.
- Prefab edit mode đang mở chính là host: file không ghi; instance B trong cây đang sửa được revert. Save sau đó mới ghi A.
- Vertex snap: cần test UI node xoay, parent scale, multi-select, undo, zoom, axis và giữ/thả V. Đích không có UITransform bị loại; edge-only snap chưa triển khai. Không có Cargo/network trực tiếp trong phiên này; 3 test mới chưa chạy.

## Việc kế

- Inspect new semantic_build CI and fix actual failures. Next worker/cancel + staged publication, target-aware M2/M3 resolver and generated module compile/bootstrap. Preflight currently validates authored strict source only (synchronous, may block UI), no target bundle/native loader, in-editor Play excluded. Configure trusted COCOS_SEMANTIC_NODE/TOOL/TYPESCRIPT from host. Native E2/E7 separate.

- Inspect new fingerprint CI, then opt-in Build/Preview preflight with checked snapshot and target/module closure; no watcher/cache/native activation. Fingerprint host-local semantic observations only, coordinate source edits/ID writers; native E2 still open.

- Inspect new Editor CI (incl real_generator_roundtrip). Then revision/freshness and target-aware opt-in Build/Preview integration; invalidate on source/config/dependency changes; no automatic native load before E2. Standalone CLI single writer; don't race adapter. G0 GUI/native E2 still pending.

- G0 remaining: Dashboard CI results, actual Engine E2 smoke consuming fresh exporter fixtures, UI screenshots. Semantic Rust baseline accepted on tested fixture; proceed opt-in generation/freshness port and Build/Preview integration without native activation. Review new pinned CI run. No tag.

- Inspect actual Verify editor (G0) jobs and fix first failing step; pin verified Rust version and resolve Linux X11 lock closure on a real Cargo host. Then Dashboard sibling-checkout verification and E2 actual Engine smoke (export fixture creation alone does not qualify). Do not enable Inspector/Build metadata before Rust producer test passes.

- G0: chạy cargo test --test semantic_metadata, cargo test --workspace trên toolchain hỗ trợ; validate actual strict generator artifact. Sau đó opt-in generation/freshness adapter, Build/Preview/Inspector wiring. Rust baseline chưa nghiệm thu. Không activate stale index hoặc coi managedEligible là runtime allowlist.

- Typed Rust metadata consumer/port, opt-in Editor/Build integration and actual Cocos declarations/property options/module scope. Generator currently standalone CLI, named exports/bare/no-arg fields only, separate bootstrap; compile generated module before use. No Cargo/native acceptance. G0/E2/E7 open.

- Generated metadata binding adapter (semantic index v3 + real constructors, inherited and @property field metadata), then typed Rust consumer and native E2/E7 integration. Explicit bindings still required; no actual AssetManager/native/Rust acceptance. Asset scope conservative across registered candidates. No tag.

- Inline object codec, generated metadata binding adapter, typed Rust consumer. Actual E7 AssetManager/scene ID/remap/native E2 acceptance pending. Resolver requires preloaded instances, caller owns class/scene/lifetime checks; null/empty collection scope validation still needs schema-level pass. No native/Rust test, no tag.

- Tiếp external reference resolver/canonical identity + inline object codec, metadata binding adapter; sau đó Rust/Inspector và native E2/E7. G0/M2/M3 vẫn mở.

- S3/S3b typed Record/Map persistence codec sharing ManagedGraph identity; generated bindings/metadata port and actual Cocos load later. G0/E2/M2/M3 still open. Never route new graph format through legacy deserializeValue.

- S1/S1a tiếp: version-3 metadata adapter/typed consumer and shared runtime schema/codec; verify actual cc declarations and candidate factory eligibility/transitive scope before activation. G0/E2/M2/M3 still open.

- S1/S1a tiếp: canonical cc symbol origin + ISerializable eligibility, typed external refs, metadata adapter port và runtime registry/codec theo S2/S3/S3b. G0/E2/M2 vẫn chưa nghiệm thu. Không coi metadata v2 là runtime support.

- S1a next: semantic descriptor coverage and eligibility, durable rename migration, package/target scope, wire via Rust port, M2/M3 shared resolver, generated registration and runtime tests. G0/E2 remains gate.

- S1a cùng S1/M2/M3: semantic compiler metadata, VCS-tracked ID mapping, watch/index + clean build parity; không dùng regex hoặc runtime reflection interface.

- S3b sau S1/S2/S3; tích hợp S4–S7, không stringify object key hay so sánh fields, preserve identity và order. Chưa code.

- Serialization S0/S1 có thể làm độc lập sau khi đọc roadmap; G0/E2/M2 vẫn ưu tiên. S6 cần native smoke và asset/lifecycle integration. Không coi SerializeRecord là Unity attribute; giữ ISerializable by-value và source-of-truth sync.

- G0/E2/M2 vẫn ưu tiên; G1 sau E3/E7 minimum bắt đầu CRP smoke + graphics/quality profile (13.5/R0/R1), sau đó pass/lighting/post; G2 2D lights, G3 advanced 3D. Dùng contract chung với engine, không renderer riêng Rust.

- Roadmap mở rộng ưu tiên G0 toolchain/CI và E2 acceptance, tiếp tục M2/M3 khi blocker còn; G1 real 2D game (modules, preview, asset import, Web), sau đó native targets + tooling 2D/animation, G3 3D/advanced. Đọc EDITOR_CAPABILITY_ROADMAP.md. Existing 1–8 giữ số, không nhảy sang feature nặng trước prerequisite.

0. Nghiệm thu E2/3.4 và M1 (`cargo test --workspace`, UI package actions/Windows npm); khi còn blocker, làm M2 resolver spike và M3 tool selection độc lập. Thứ tự: 4.0/E5 module pipeline → 4/E3 real preview → 5 asset import/meta/bundle → 8/E6 multi-platform build → 6/7. Đọc plan chi tiết; không claim hỗ trợ module/target trước smoke test thực tế. Node/npm chỉ ở host tooling; không nhúng Node vào game. Build game release không phải tag/release Editor.

1. Nghiệm thu 3.2–3.4/E2: `cargo test --test scene_export`, `cargo test --test prefab_export`, `cargo test --workspace`, Build UI, sinh fixture bằng example và chạy engine `npm run test:editor-export -- ../engine-smoke-fixtures` ([engine smoke docs](https://github.com/PhuNope/cc-engine-custom/blob/main/docs/EDITOR_EXPORT_SMOKE.md)); sửa lỗi thực tế trước Phase 4. Nghiệm thu 2.1–2.4 vẫn pending (edge-only snap thiếu).
2. Không đổi `EDITOR_PROGRAM`.
3. Chưa tag release (Dashboard Download vẫn trống đến khi có tag `v*`).

## Bẫy

- `egui` `dnd_release_payload` nuốt payload sai kiểu. Mọi drop dùng `presentation/dnd.rs` `released::<T>()`.
- Popup đóng khi click bên trong: `PopupCloseBehavior::CloseOnClickOutside`.
- Glyph emoji thành ô vuông; icon vẽ bằng `cocos_shared::theme`. Label đậm của override là vẽ galley hai lần, không phải font bold.
- `.cargo/config.toml` trỏ `dlltool` tuyệt đối máy cũ. Không đổi toolchain sang LLVM dlltool.
- UUID suy từ url. Folder `editor` hoặc `.editor-only` không được build.
- `open_scene` / `new_scene` từ chối khi đang ở prefab edit mode, để khỏi mất scene đang cất.
- Sửa `engine-features/` ở repo engine sẽ bị sync đè. Sửa bản trong `cocos-shared`.
- Apply cả prefab không revert instance nguồn, và không revert instance con nếu tổ tiên của nó cũng đang revert (tránh RemoveNode hai lần).
- `refresh_nested` chỉ một lượt. Prefab không được chứa chính nó (instantiate đã từ chối).

## Log

- 2026-12-04 — M4b experimental module-only Build Worker/Panel integration, tests added, CI pending; no tag.

- 2026-12-04 — M4a standalone staged Web module output, new Rust tests/actual Node publication CI pending; no tag.

- 2026-12-04 — Rust Web compiler process adapter, shared lock and explicit ID reservation; actual Node CI tests added, local Rust unavailable, no tag.

- 2026-12-04 — Rust stage verifier and actual Node producer contract test; CI pending, no local Rust toolchain, no tag.

- 2026-12-04 — M3c.3b.2a staged Web compilation CLI, 3 local staging tests PASS, actual child process CI pending; no tag.

- 2026-12-04 — M3c.3b.1 observed-input memory cache; 3 local policy tests PASS, esbuild integration CI pending; no tag.

- 2026-12-04 — M3c.3a target-scoped checked semantic index and observed generated bundle API; tests added, CI pending, no tag.

- 2026-12-04 — M3c.2b virtual lookup alias regression fix; 2 local Linux tests PASS, Windows acceptance pending, no tag.

- 2026-12-04 — Windows generated bundle regression fix and alias coverage; CI pending, no tag.

- 2026-12-04 — M3c.2b virtual generated Web compilation, 3 local graph/checker tests PASS, actual bundle CI pending; no tag.

- 2026-12-04 — M3c.2a generated runtime bootstrap, three local tests PASS, actual shared codec fixture CI pending; no tag.

- 2026-12-04 — M3c.1 generated interface registry, 3 local fixture tests PASS; actual analyzer CI test pending, no tag.

- 2026-12-04 — M3b.3a standalone symbol-aware ComponentQuery lowering, local fixture tests PASS, full CI pending, no tag.

- 2026-12-04 — M3b.2 opt-in conditional source preparation, 4 local tests PASS, actual bundle CI pending; no tag.

- 2026-12-04 — M3b.1 opt-in checked bundle, standalone TS smoke PASS, full CI pending; no Build activation/tag.

- 2026-12-04 — M3a experimental graph-backed esbuild adapter and execution tests; local install blocked, CI pending, no tag.

- 2026-12-04 — M2c opt-in Web portability validation, 4 local tests PASS, no Build activation/tag.

- 2026-12-04 — M2b AST graph and SCC, four local tests pass; CI pending, no runtime activation/tag.

- 2026-12-04 — M2a Web module resolver spike, 3 local tests pass; no Build/runtime activation, no tag.

- 2026-12-03 — M3 direct Node cancellation and graceful build-window shutdown; previous combined CI accepted, new CI pending; no tag.

- 2026-12-03 — M3 Build worker, cooperative cancellation, progress stages and fallible enumeration; CI pending, no tag.

- 2026-12-03 — M3 staged Build/Browser Preview publication, rollback and output lock; previous CI accepted, current tests pending, no tag.

- 2026-12-03 — fingerprint accepted CI 47131441126; opt-in semantic Build/Browser Preview preflight + tests implemented, new CI pending; no tag.

- 2026-12-03 — S1a fingerprint and checked snapshot implementation, prior service CI green; new CI pending. No tag.

- 2026-12-03 — S1a Rust generator service/staged CLI, tests wired to CI pending; previous Editor and Dashboard pinned CI green. No tag.

- 2026-12-03 — G0 Editor all 3 CI jobs green (run 47121983572), Rust adapter + cross-language fixture accepted; pin Rust 1.100.1. Dashboard CI baseline added. Native E2 not accepted.

- 2026-12-03 — first G0 CI run 47121631417: host-tools 33/33 + scene contract PASS; Windows npm --prefix ENOENT, fixed working-directory; Rust steps skipped. Linux still running at inspection. Verify new run; do not mark G0 accepted.

- 2026-12-03 — G0 Editor CI and cross-language metadata fixture wiring, no local Rust test or release.

- 2026-12-03 — Rust semantic metadata consumer/port baseline, 5 integration tests added NOT run, no tag.

- 2026-12-03 — S1a generated binding CLI baseline, 13 semantic/generator + 20 runtime tests pass; no native integration/tag.

- 2026-12-03 — S3/S3b inline object/transitive scope baseline, 20/20 standalone tests PASS, no native acceptance, no tag.

- 2026-12-03 — S3b external resolver baseline, 16/16 standalone tests PASS, no native acceptance, no tag.

- 2026-12-03 — S3/S3b standalone collection codec, 12/12 tests PASS, no native/Rust acceptance, không tag.

- 2026-12-03 — S1/S2 runtime baseline, strict TS compile + 7/7 Node tests, no native/Rust acceptance, no tag.

- 2026-12-03 — S1/S1a v3 canonical symbols and external-ref schema; 10/10 Node tests PASS; no Rust/runtime, không tag.

- 2026-12-03 — S1/S1a recursive schema v2 (7/7 Node tests pass), chưa Rust/runtime, không tag.

- 2026-12-03 — S1a semantic index CLI baseline, actual 4/4 Node tests pass, no Rust/engine build, no tag.

- 2026-12-03 — S1a automatic interface metadata roadmap, docs-only, không tag.

- 2026-12-03 — SerializableMap S3b roadmap, docs-only, không tag.

- 2026-12-03 — SerializeReference/SerializeRecord roadmap 9.6/E8.2-S, docs-only, không tag.

- 2026-12-03 — URP 17 comparison và rendering authoring roadmap, docs-only, không tag.

- 2026-12-03 — Nghiên cứu Unity 6/Cocos 3.8 và mở rộng roadmap Editor toàn diện; docs-only, không tag.

- 2026-12-03 — M1 npm package manager baseline, 3 Rust tests chưa chạy; direct npm offline lock/ci lifecycle smoke pass. Không tag.

- 2026-12-03 — Roadmap theo yêu cầu chủ repo: JS/TS module compatibility và multi-platform game build; docs-only, chưa triển khai, không tag.

- 2026-12-03 — Phase 3.4/E2: fixture generator + cross-repo engine smoke harness; chưa chạy end-to-end, không tag.

- 2026-12-03 — Phase 3.3: native prefab exporter, variant dependency validation, explicit snapshot flatten, Build opt-in + 7 integration tests chưa chạy. Không tag.

- 2026-12-03 — Phase 3.2: strict native scene exporter + opt-in Build, registry + 6 integration tests chưa chạy. Không tag.

- 2026-12-03 — Phase 3.1: native format contract + fixture + mapping/checker (static pass), chưa export/load; không tag.

- 2026-12-03 — Phase 2.4 Camera Bookmarks: typed project settings + persistence use case + inline UI, 3 unit/2 integration test chưa chạy. Không tag.

- 2026-12-03 — Phase 2.3 Local/Global: shared gizmo frame, axis-aware snap + scale, 7 unit test chưa chạy. Không tag.

- 2026-12-03 — Phase 2.2 Pivot/Center: toggle + bounds + transform quanh origin, 4 unit test chưa chạy. Không tag.

- 2026-12-03 — Đối chiếu HEAD: thêm code Vertex Snapping thực tế, marker và 3 unit test chưa chạy; không tag.

- 2026-12-03 — Phase 2.1: Vertex snapping (giữ V) trong Scene view Move tool. Hút vào góc UITransform gần nhất.
- 2026-12-03 — Phase 1.4 danh sách override của variant trên Inspector, Revert từng dòng.
- 2026-12-03 — Phase 1.2 nested prefab và 1.3 Apply/Revert từng property.
- 2026-12-03 — Prefab edit mode (1.1) và README source-of-truth cho engine-features.
- 2026-12-03 — Plan: user chỉ tải Dashboard; editor được lấy theo D0.
- 2026-12-03 — Thêm development plan + cập nhật handoff.
- 2026-12-02 — Ba repo trên GitHub. `cocos-shared` trong repo editor.
- Trước đó — xem `PLAN.md` mục *Done*.

## SP2c.1 — Rust shader artifact-only compilation and staged publication (2026-12-06)
Engine CLI pinned [8d87311](https://github.com/PhuNope/cc-engine-custom/commit/8d87311034eeb0d69db159ea1cdd5cce3ffb74d1), Engine CI [47555591945](https://github.com/PhuNope/cc-engine-custom/actions/runs/47555591945) passed. Application ShaderCompiler port, ShaderCompileInput exact request JSON/hash store and typed summary/metrics/report. Infrastructure NodeShaderCompiler trusted absolute COCOS_SHADER_NODE/COCOS_SHADER_CLI/COCOS_SHADER_HOST_OPTIONS, host config snapshot, versioned identify/compile envelope, direct-child wait_controlled cancellation/120s per CLI invocation, bounded response reads, no shell. Rust shader_artifacts verifier independently checks manifest digest, toolchain/effect/qualification/counts/metrics, consumer closure from request, role/source/entry reference integrity, exact file set, raw SPIR-V size/magic/SHA-256 and aggregate 64 MiB, returns in-memory snapshots. It trusts Engine for compiler semantics and JS PSO hash canonicalization, not a duplicate shader planner. New infrastructure::build::shader_artifacts::publish_shader_artifacts uses existing StagedOutput and BuildControl, fixed build/shader-artifacts output with ownership marker, writes only snapshots, publication cancellation boundary; no legacy Web/Preview mutation. Windows/Linux workspace tests guard unowned/cancelled output; Linux CI additionally checks out pinned public Engine, installs compiler and runs actual Rust-to-Engine CLI integration including cold/warm cache, valid publish and invalid PSO rollback. CI pending at commit; no local Cargo/real compiler execution. This is an opt-in callable service, not wired to BuildOptions/BuildJob/UI yet, one effect, Linux Vulkan artifacts only, not playable game/native GPU qualification. Direct child stop only (grandchildren may outlive cancellation); stdout/stderr use private log files with bounded reads, not hard disk-write quotas; trusted local host and directories required. Next SP2c.2: worker integration, UI/profile explicit request selection, typed diagnostics/progress, tests for malformed CLI output, tampering and timeout/cancellation; then automatic variant discovery and cross-bundle package manifests. M5/E3/E7 remain critical. No dependencies/tag/release.

## SP2c.2a — Shader artifact build profile, worker and Build Window (2026-12-06)
Prior Editor SP2c.1 CI [47556075327](https://github.com/PhuNope/cocos-editor-rust/actions/runs/47556075327) passed all jobs including real pinned Engine CLI. BuildOptions optional ShaderArtifactBuildOptions {request,source_store} default settings/shaders/request.json and settings/shaders/sources, Linux Vulkan explicit target; rejects Preview, module/native/semantic flags, extra defines and reserved legacy output platform identifiers; project-relative settings/ paths only, plain file/dir per component, bounded request snapshot on worker. FsBuilder routes before legacy pipeline to NodeShaderCompiler + StagedOutput, BuildReport optional shader_artifacts, BuildJob suppresses browser launch, BuildStage::ShaderCompilation added to atomic state mapping, Console logs metrics on success and existing errors on failure. Build Window checkbox selects profile, edits request/store, disables settings while busy, exposes Compile Shaders, disables Browser Preview, shows actual stage/binary/pipeline counts, binary KiB, wall/stage time, cache rate and manifest hash; existing module/legacy outputs preserved. Debug/Release and active game defines do not alter explicit shader variants. Workspace regression for profile path/conflict/serialization and real Linux pinned Engine worker test cold/warm/invalid request rollback added; CI pending, no local Cargo test/UI execution. Settings are current BuildOptions session data (serde-compatible, no new persistent profile manager); explicit prepared request/store still required, no automatic discovery or editor asset picker. Cancellation only direct CLI child, no native GPU or runnable output; no Windows-native Vulkan qualification. Next SP2c.2b: adversarial process/output verification and cancellation tests plus project profile persistence as needed, then SP1b automatic variant discovery / SP3 cross-bundle packaging. No dependencies/tag/release.

## SP2c.2b — Persistent shader inputs and process/output robustness (2026-12-06)
Prior SP2c.2a 836751a CI [47557400786](https://github.com/PhuNope/cocos-editor-rust/actions/runs/47557400786) was in progress at implementation; do not assume PASS. ProjectProfile optional shader_build stores only validated request/source_store; explicit Save/Load buttons in Build Window, existing SettingsStore Project scope, persist-before-publish on save, no automatic profile activation, no executable paths or discarded existing game flags. Added wait_controlled_checked shared process polling hook with sampled stdout/stderr size checks (256 KiB each for shader adapter) before/after exit, kill/reap direct child on limit or cancellation. Existing wait_controlled behavior preserved for other callers. Node mock process test covers malformed JSON, exit/command mismatch, structured error, stdout/stderr oversize, timeout and actual running direct-child cancellation; enabled in pinned Engine Linux CI. Two independent Rust verifier tests use synthetic non-executable SPIR-V headers for integrity/closure tests (binary tamper, extra file, cancellation, manifest/consumer/stage/qualification mutations with recomputed digest). Project settings regression covers save/load, failed write, invalid saved path, project isolation and existing flag preservation. CI pending at commit; no local Cargo or GUI run. Single saved shader input profile (not named multi-profile manager), no auto-execute or host config persistence. Log cap is polling-based, not a hard disk quota; direct child only, no process tree cancellation; trusted local executable and filesystem, no adversarial concurrent FS sandbox. Next SP1b automatic variant discovery and request generation; retain native GPU smoke, multi-target compilation, cross-bundle packaging, process-tree cancellation and M5/E3/E7 in plan. No dependencies/tag/release.

## SP1b.3a.1 — Rust discovery/preparation service ports (2026-12-06)
Engine 5dc5751949ec5c970c16460b64937e1810ba59c9 CI 47629849306 passed, includes compile-prepared/verify-prepared and dynamic preparation. Editor adds application/shader_discovery.rs typed discovery/preparation summary, input/selection/mode, detached verified snapshots and Send+Sync service ports; infrastructure/shader_discovery.rs checks catalog/report identity, bounded group counts and uniqueness, request/provenance digests and selection mapping, pipeline ID coverage, hash-addressed source byte closure/size, exact output directory entries, cancellation checkpoints. NodeShaderCompiler implements both ports via existing bounded subprocess envelope and private RunDirectory; discover needs no host options file when constructed explicitly, prepare snapshots trusted host config, refuses stale catalog before process. Engine remains authority for full discovery fingerprint canonicalization, source graph/render state/dynamic draw semantic checks; Rust does not independently recompute JS fingerprint or prove individual provenance consumer semantics. Prepared snapshots returned only; no Build Window integration or prepared compiled publication yet. Fixture generates catalog from existing real Engine fixture; CI pins latest verified Engine and adds actual discover/prepare test with stale/cancel, corrupt source, unexpected file and tampered provenance checks. CI pending at commit; no local Cargo claim. Next SP1b.3a.2 compile-prepared/verify-prepared adapter with independent nested snapshot validation and staged publication; then asset catalog scanner and worker/UI orchestration. No tags/releases/deps. M5/E3/E7 remain critical.
