# Guide for AI agents (and new developers)

AB1: checked v2 same-store bundle metadata with explicit v1 hash backup, stable UUID address/labels/collector, saved three-mode archive profiles and Engine-owned source-only planner. Explicit address roots retained by FC1/FC4; no .data writer/load switch. See docs/AB1_ADDRESSABLE_GROUPS_PLANNER.md. AB2 physical writer next.


AB0–AB8 planned: Addressables-style content build, YooAsset source review and independent logical bundle -> physical .data grouping (per-bundle default after qualification, all, custom). See docs/ADDRESSABLE_DATA_BUNDLES_ROADMAP.md. Reuse CP/FC/GD15/AssetManager; no loose-file fallback or actual build switch until real archive/load gates. Windows Editor only; no auto publish/release.


FC8: explicit local clipped WebGL2 Release packaging uses exact GD15 receipt, trusted Engine policy/SDK matrix and verified staged copy/readback with rollback; separate candidate from device certification, no deploy or auto release. Offline Ed25519 signer pin via Engine CLI. See docs/FC8_PRODUCTION_PACKAGING_GUIDE.md.


FC3: explicit saved GD15 WebGL2 export intent invokes selected ccbuild ESM, checked source-derived declaration facade, strict consumer oracle and sealed receipt. Shared Builtin CRP host roots retained; all FC1 findings and unsupported mappings block. Reverify exact snapshot before publication, never normal Build/Preview fallback. See docs/FC3_PHYSICAL_WEB_BUILD_GUIDE.md.

FC2: Engine owns feature catalog and target/template/quality/profile policy. Named detached profiles save exact checked settings revision. Advisory snapshot key binds canonical profile, catalog/schema/tool and full FC1 union. Explicit clipping intent rejects all normal Build/Preview/GD15 queue/game launch until real compiler qualification; clear explicitly for independent builds. No implicit fallback or target qualification. See docs/FC2_FEATURE_BUILD_PROFILES_GUIDE.md.

Full FC1: preserve FC1b conservative roots; captured TypeScript Program/TypeChecker uses real provided declarations and package metadata, no project execution or generated ID mutation. Candidate reachability is evidence only, never permission to remove assets/features. Missing declarations, package conditions and unresolved dynamic roots stay visible. See docs/FC1_FULL_PROJECT_DISCOVERY_GUIDE.md.

FC1b: the trusted machine-configured Engine host scans captured saved runtime project assets, exact source/class/UUID and TS import witnesses, with preserve reviews bound to source sha256. Project Health and CLI are advisory read-only; never convert this report into a build authorization or treat unknown dynamic/package roots as unused. See docs/FC1B_PROJECT_FEATURE_DISCOVERY_GUIDE.md.

EV9: typed event profiling is opt-in, bounded and read-only. Prepared arguments and runtime snapshot caching preserve reentrant mutation and exact resolver checks. Compare same minified module to pinned EV8, verify real native dispatch; never infer zero allocation or device parity from samples. UI imports detached profile JSON, no implicit invocation or authored mutation. See docs/EV9_EVENT_PROFILING_GUIDE.md.

GD19: Production Readiness is read-only and explicitly triggered. Verify saved GD15 receipt source, settings and bounded inventory with common export algorithms; session-match is integrity evidence only, not release/device/Engine provenance. See docs/GD19_PRODUCTION_READINESS_PLAN.md.

GD18: detached advanced geometry drafts, actual managed .mesh format and exclusive publication; separate explicit place (one scene Undo), checked UUID/material/source and bounded geometry. Offline triangle navigation, static vertex-color lighting, planar IK only; no fake runtime lightmap/skin/NavMesh. Full phase before tests. See docs/GD18_ADVANCED_TOOLS_PLAN.md.

GD11B: managed UI metadata is scene-owned, exact NodeId groups/slices, native export rejects. Root active Sprite only, one orthographic Camera, no animation conflicts, native responsive geometry and distinct UV nine-patch with true SpriteFrame insets. Source PNG checked twice. See docs/GD11B_RUNTIME_UI_PLAN.md.

GD11: UI Authoring operates on checked detached selected sibling layout, one Undo, explicit Save. Sprite crops are new bounded PNG assets, identity/source checked, source unchanged, pivot mapped to UITransform. Theme/locale typed snapshot bake; dynamic runtime UI, focus/clipping, native atlas and font fallback not qualified. See docs/GD11_UI_AUTHORING_PLAN.md.

GD10B: reusable clip asset import binds every source slot explicitly to distinct authored NodeId, never resolve native hierarchy paths. Source UUID/URL and bytes rechecked; copy only to detached draft, explicit Apply/Save. Managed runtime native AnimationClip/VectorTrack consumes only trusted fixed scratch property; no fallback. Native audio and skinned skeletal/quaternion unqualified. See docs/GD10B_REUSABLE_CLIPS_PLAN.md.

GD10: Owner removed integrated Script Editor; retain external IDE and semantic compiler. Animation drafts are scene-owned, exact NodeId, explicitly applied as one command, explicit Save; detached preview never edits scene. Managed V2 animation packet uses exact native UUID and Director dt; native audio/skeletal/.anim conversion not qualified. Complete phase source before running tests/build. See docs/GD10_ANIMATION_PLAN.md.

GD3c: Reusable Content actions bind exact UUID/URL/activation; reject dependency cycles (variant base/nested prefab) before stage entry, nesting or writing prospective candidate. Structural Group/Ungroup preserves authored identities/local TRS via one Batch; no runtime groups. Scene insertion is detached copy, not linked runtime scene. Prefab typed refs map file/instance spaces; draft inherited override revert must be representable, isolated, and Undo-able without writing base. See docs/GD3C_REUSABLE_CONTENT_PLAN.md.

GD3b: Batch hierarchy preview is detached and stage/graph-stamped; never allocate authored IDs or edit on typing. Duplicate/paste remap typed Node owner refs for the entire copy forest (including arrays/objects), existing external refs stay local, missing refs clear; do not rewrite numeric/string/asset or prefab file IDs. Reparent uses exact before/after sibling lists, preserves local TRS and identity, never partial moves on failure. See docs/GD3B_HIERARCHY_BATCH_PLAN.md.

GD3a: node hide, lock, isolate and selection filter live in the owning editor stage only. Never change Node.active/layer, serialization or runtime packet to hide an editor node. Route actions with activation epoch; preflight a complete Command/Batch against locks before apply. Undo/Redo explicitly replays authored history, independent of editor flags. Verify actual hidden/locked meshes still render in the saved-layout Camera case. See docs/GD3A_EDITOR_NODE_STATE_PLAN.md.

GD2d: Prefab is an isolated stage with explicit owner/activation, not a scene document or runtime graph. Route dirty stage Exit/Ctrl+W/Quit through token-bound Save/Discard/Cancel. Stage transition invalidates local IDs and pings. Save only the exact source with checked staged write; preserve variants. Optional reference scenes are borrowed parked graphs, visual-only, never selectable/merged/serialized/runtime-loaded. See docs/GD2D_STAGE_WORKSPACE_PLAN.md.

GD2c: every named document save uses its loaded exact content baseline. Stage, sync, recheck, publish atomically; never fall back to delete/overwrite on conflict. Recovery lives outside assets and restores only fresh untitled documents. Dirty reload requires an archive and matching reviewed graph/disk revision. No automatic merge. See docs/GD2C_SCENE_SAFETY_PLAN.md.

GD2b: Scene document close requires a current token/ID/history/dirty snapshot and explicit Save/Discard/Cancel when dirty. Save All writes addressed docs without activation; new files exclusive. Do not silently discard or resurface unsaved discarded data on Reopen. Owner requests implement whole named phase then test/build together. See docs/GD2B_SCENE_TABS_PLAN.md.

GD2a.1: Scene Documents shares active EditorContext façade; never apply a local NodeId/gesture from one activation to another. SceneDocuments moves graph/History/Selection/CameraView together. Do not bypass workspace dirty close or overwrite guards. See docs/GD2A_DOCUMENT_PLAN.md.

GD1c.2: UI scale is a user Preference relative to native monitor DPI; do not set native screen DPI or scale scene/game camera settings. Dock cycle uses message routes/keymap and never creates another panel/document or changes selection. See docs/GD1C_DPI_PLAN.md.

GD1c.1: use existing Workbench and data/workspaces.json; Scene Focus is transient and must never replace the persisted dock layout. Custom backup/restore uses user Layout settings, not project files or History. See docs/GD1C_WORKSPACE_PLAN.md.

## CURRENT POLICY — 2026-12-25: Windows Editor first

The owner's active Editor host target is **Windows x64 (MSVC)** only until
the Windows Editor is complete. Do not schedule Linux/macOS Editor feature
work, native builds or Editor acceptance gates in this phase. Existing
source and historical Linux probe are preserved for later reactivation,
not deleted or claimed supported. This is an Editor host decision only:
Engine runtime / game build target support (Web, mobile and other desktop
platforms) is independent and unchanged. Preview artifacts are Windows
x64 ZIPs, not tagged releases. Native GUI and full Play/Stop are accepted
only with evidence on a Windows host.

## Shader pre-compilation and cross-bundle warmup — 2026-12-05
[SHADER_PRECOMPILATION_ROADMAP.md](SHADER_PRECOMPILATION_ROADMAP.md) pairs SP0–SP8 with Editor 13.22/13.23-SP, 8.14/8.15-SP, 5.12-SP and 15.10-SP. Engine b7ce6e3 implements planning-only SP0a package closure, boot/on-demand shader variant dedup, feature/target rejection, stable hashes (5/5 local tests, exact blobs verified). Actual offline compilation, GPU PSO warmup, late-load remote bundle activation, signed manifests, feature clipping and hot-update integration remain planned. No legacy fallback, no code/release/deploy in Editor. M5/E3/E7 critical; SP0b actual descriptor/evidence next.

## Feature Clipping / Web-Mobile-PC target refinement — 2026-12-05
[FEATURE_CLIPPING_AND_PLATFORM_ROADMAP.md](FEATURE_CLIPPING_AND_PLATFORM_ROADMAP.md) pairs FC0–FC8 with Editor 8.10–8.13-FC/5.11-FC/15.9-FC. Engine de4cf43 implements planning-only FC0a feature catalog and dependency resolver, 5/5 local tests passed (exact remote blobs verified); no physical clipping yet. Engine-owned catalog, discovered roots and preserve declarations for serialization/reflection/DLC, explicit target/backend/ABI/policy and actual device gates, measured size reports. M5/E3/E7 real runtime critical path; no legacy fallback, unsupported/untested target errors, no automatic release/deploy. Editor plan only.

## Runtime systems and content delivery refinement — 2026-12-05
[RUNTIME_SYSTEMS_AND_CONTENT_DELIVERY_ROADMAP.md](RUNTIME_SYSTEMS_AND_CONTENT_DELIVERY_ROADMAP.md) adds PS/TX/IN/CP paired work: Unity-style Particle modules and UI particle output, TextMeshPro replacing game Label/RichText, Input Actions/PlayerInput/UI, Content Groups/address/labels/external packages and signed content + permitted gameplay patch pipeline. CP5 replaces single ESM artifact limitation with package/chunk graph and registry/ABI contracts; restart activation default, live module swap opt-in later. Explicit target policy, no legacy runtime, no auto deploy/release. Planned; real M5/E3/E7/N2 gates before acceptance. Engine plan commit f720a9fdb99e26ea92dda38782f0715508023f6e.

## CURRENT POLICY — 2026-12-05: new runtime only

[UNIFIED_RENDERING_CANVAS_VFX_ROADMAP.md](UNIFIED_RENDERING_CANVAS_VFX_ROADMAP.md) supersedes all earlier legacy-default/opt-in/dual-renderer/legacy-fallback and separate legacy Build/Preview requirements below. V2 only; no Legacy selector or runtime adapter. M4b's module-only build is an internal stage/diagnostic in target architecture, not a parallel user-facing mode. Replace synthetic game preview and old source-copy pipeline with real engine V2 host. N0–N6/P0–P9 engine and Editor 10.4/11.13–11.14/13.16–13.20/15.7/8.5/4.1 cover world SpriteRenderer, three Canvas modes (Overlay no camera), new CPU ParticleSystem and GPU VFX Graph with collision. Old code is reference until replacement tests pass, then remove obsolete paths; optional offline migration/backup, preserve new staged build rollback. WebGL2 CPU simulation explicit, GPU compute targets separately qualified; no silent fallback. Do not delete unrelated working APIs. Planning only, no new runtime/UI acceptance.


Read this, then `docs/HANDOFF.md` (current state), then `docs/ARCHITECTURE.md` (where things
live). `PLAN.md` is the long feature log. Keep all four current when you change things.

## What this project is
- A Cocos Creator 3.8–style desktop editor in **Rust (eframe/egui 0.37)**. A separate **Dashboard**
  program (its own repository, cloned beside this one as `../dashboard`) and a shared crate
  (`cocos-shared/`, in this repository's Cargo workspace) complete it (`docs/REPOS.md`).
  The editor and the Dashboard **never depend on each other**; they meet only in `cocos-shared`
  (engines, engine features, the launch contract, theme). Each crate has its own AGENTS.md.
- The owner's goals: very strong **custom-editor** support; code that is **SOLID, uses patterns,
  clean architecture, data driven**; Unity editor features (ScriptableObject, prefabs/variants,
  Add Component, ObjectField, editor-only folders, custom inspectors...).
- **The editor is Rust; the game engine stays TypeScript.** The editor reads TS scripts; it never
  re-implements game logic. Engine-side TS features live in `cocos-shared/engine-features/` (one copy).
- The owner prefers replies in **Vietnamese** (technical terms stay in English), short and plain.

## Rules (don't break these)
1. **Layers point inwards**: `domain` ← `application` ← (`infrastructure`, `extension`) ←
   `presentation`. `domain` has no I/O and no egui. `application` talks to the outside only
   through traits in `application/ports.rs` (and `build.rs`, `engine.rs`); implementations are in
   `infrastructure`. The Dashboard follows the same shape in `dashboard/src/`.
2. **Every scene edit is a `Command`** run through `EditorContext::execute` (undoable; drags merge
   via gesture keys). Asset writes that must undo use `WriteAssetText` / `EditDataAsset`.
3. **Features talk by message name** (`ctx.post("open-scene", json)`), routed by `MessageRouter`;
   panels never call each other.
4. **Built-in features use the public extension API** (`CoreExtension` registers panels, drawers...
   exactly like a third-party extension).
5. **Data first**: components, node templates, menus, shortcuts, settings pages, asset types,
   layout and theme are JSON (`data/`, `extensions/*/package.json`). Write Rust only for behaviour
   that can't be data.
6. Prefer small focused types and traits over flags; new behaviour = new implementation of an
   existing trait (Open/Closed), not `if` chains in panels.
7. Change only files inside this repo (the `app/` folder). The custom engine checkout lives
   beside it (`../engine`) and is managed through the Dashboard / Build Engine, not edited here.
8. Code both programs need goes into `cocos-shared/`; the Dashboard ↔ editor contract
   (`cocos-shared/src/contract.rs`: `--project`, `--engine`, `--from-dashboard`, program names,
   settings folder) changes only together with both programs.

## Commands
```sh
cargo build --workspace              # editor, cocos-shared
cargo test --workspace               # editor 23 unit + 8 editor_flow + 4 ui_drag, shared 3
cargo run -- --project sample-project --screenshot shots/now.png --select Enemy   # look at it
cd ../dashboard; cargo run -- --screenshot shots/dash.png                          # the Dashboard repository
node ../dashboard/tools/make-templates.js "$(pwd)" # regenerate the Dashboard's data/templates.json
node tools/make-prefabs.js "$(pwd)"               # regenerate sample-project/assets/prefabs/*
```
Always build, run the tests, and look at a screenshot after UI changes. `tests/ui_drag.rs`
drives the **whole editor without a window** (`EditorApp::draw` + `egui::Context::run_ui` +
synthetic pointer events) — use it to prove an interaction works.

## Toolchain
- See `docs/CI_AND_TOOLCHAIN.md`. Windows CI uses MSVC, local GNU users configure dlltool and its assembler in machine-local Cargo config. Do not commit absolute paths or delete repository config.
- Linux X11 Editor probe is deferred, preserved for later reactivation; not an active acceptance target.
- Use `cargo test --locked --workspace` on a verified host; inspect actual workflow job results before declaring success. No CI release publication.

## Traps we already hit (read before debugging)
- **egui drag and drop**: `Response::dnd_release_payload::<T>()` *takes the payload before checking
  its type*. Asking for the wrong type first silently destroys the drag. Always use
  `presentation::dnd::released::<T>(&resp)`.
- **Popups**: `ui.menu_button` / `Popup::menu` close on any click, including inside a search box.
  For popups with inputs use `Popup` with `PopupCloseBehavior::CloseOnClickOutside`
  (see Add Component, `object_field.rs`).
- **Missing glyphs**: with `monochrome_emoji_fonts`, glyphs like ⋮ ⋯ ✕ ◈ ＋ render as boxes.
  Draw icons with shapes (`theme::kebab_menu`, `theme::trash_button`, `theme::tree_arrow`).
- **egui 0.37 API**: `App::ui(&mut self, ui, frame)`, `egui::Panel::left/top/bottom`,
  `Popup::*`, `UiBuilder::sense` (a container that senses clicks *before* its children).
- **Planned JS/TS + platform builds**: read `docs/MODULE_AND_PLATFORM_BUILD_PLAN.md`. Keep Node/npm/bundler as host tools, no Node runtime in shipped games; project npm operations use PackageManager port, explicit clicks and --ignore-scripts (no auto install during Build/Preview); resolve module formats through one shared pipeline, target-specific unsupported imports must diagnose. Use target adapters behind application ports; UI must not invoke SDK commands directly. Game Release builds are separate from Editor/Engine distribution tags. Only mark a target supported after real build/run acceptance.
- **Scene export**: read `docs/SCENE_FORMAT_MAPPING.md` and `data/export/cocos38-mapping.json`; run `node tools/check-scene-format.mjs`. Native object-table fixtures are pinned references, not exporter outputs. Keep internal save/undo and legacy preview separate; never guess serialized fields or runtime UUID/class IDs. Static checks are not engine load tests. Native export is opt-in on Build (not Preview); use `infrastructure/scene_export/` and explicit `settings/cocos-export.json` runtime IDs. Run `cargo test --test scene_export` and `cargo test --test prefab_export`; preserve source assets and existing output on preflight failure. `Export flattened prefabs` explicitly allows materialized nested/variant/scene instance flattening; never reinstantiate stored nested snapshots or silently renumber ambiguous references. For E2, generate fresh fixtures with `cargo run --example export_runtime_fixtures -- ../engine-smoke-fixtures`, then run engine `npm run test:editor-export -- ../engine-smoke-fixtures`. Do not substitute hand-authored native JSON or claim runtime pass without running.
- **Camera bookmarks**: use `EditorContext::edit_camera_bookmark` and `SettingsScope::Project` via `SettingsStore` (`settings/project.json`); persist before changing live profile. Camera view stores world center + zoom, not scene transforms. Do not put camera bookmarks into scene history or write project files from panels.
- **Dirty flag**: `History` compares a per-step *state id* with the saved one (not a counter), so
  undoing back to the saved state is clean.
- **Prefab variants** resolve by base **uuid**, falling back to `base_url`. Asset uuids are
  derived from the url (`domain::asset::uuid_for_url`, FNV-1a) — moving a file changes its uuid.
- **Editor-only folders**: any folder named `editor` (or containing `.editor-only`) is never
  built. A prefab saved there won't ship.
- **WebStorm** ignores files over 2.5 MB for code insight; the engine's `cc.d.ts` is 3.3 MB, so
  "Update API for IDE" raises `idea.max.intellisense.filesize` in JetBrains' `idea.properties`
  (backup kept). Restart WebStorm after.
- **Shell editing on Windows**: `sed` on lines with Windows paths in Rust raw strings corrupted
  them once; prefer exact-text replacements (an editor tool or a small node script).
- `--screenshot` runs skip IDE-file writing and the saved layout so checks are reproducible.

## How to finish a change
1. Build with no warnings, `cargo test` green, screenshot looked at.
2. Update `docs/HANDOFF.md` (state, unverified items, next steps) and tick/add the item in
   `PLAN.md` with the date. Update `docs/ARCHITECTURE.md` if you added a module or a trait.
3. Say plainly what you could not verify (e.g. things only a real mouse or WebStorm can show).

- Comprehensive roadmap: `docs/EDITOR_CAPABILITY_ROADMAP.md`, G0–G3 and Phase 9–17. 3D/terrain/particles now planned; use existing Cocos runtime via a measured bridge rather than duplicate renderer. Do not claim Unity parity or accept a task before real build/runtime/UI evidence. Prioritize M2/E2 and real 2D game gates; keep source IDs/commands/migrations and extension boundaries intact.

- Rendering roadmap: `docs/RENDERING_TOOLS_ROADMAP.md`, engine `docs/RENDER_PIPELINE_ROADMAP.md`. Reuse CRP; shared versioned profiles, pass descriptors and target capabilities. No duplicated renderer or fake profiler counters. V2 only; offline conversion of old data where needed. Require actual render acceptance.

- Serialization roadmap: `docs/SERIALIZATION_ROADMAP.md`. SerializeReference uses host-local stable IDs and two-pass graph hydration; SerializeRecord uses typed keys/values with collision/prototype safety. Preserve old inline values and unknown type payloads; commands own graph mutation and typed prefab overrides; actual engine clone/load required. Decorator API planned, not implemented.

- Semantic index baseline: `tools/semantic-index/README.md`; run Node tests with pinned TS5.8.3. Keep TS compiler host-only. Do not treat discovery metadata as runtime registration or completed M2/M3. Keep persistent IDs in project VCS, one writer; fail on nonzero exit.

- Semantic index v2: `tools/semantic-index/schema.cjs` handles recursive descriptors. Run all 7 Node tests with pinned compiler. Do not use provisional name-based categories as runtime allowlist, or treat fixture stubs as cc support. Next canonical symbol origin/eligibility and external refs.

- Semantic index v3: validate symbols via configured cc exports, not spelling. Use pinned TS5.8.3, run 10 tests. Ambient fixture declarations and provisional managedEligible are not runtime proof or security allowlist. Validate real cc declarations, factory eligibility and host scope before integration.

- Runtime serialization baseline: see `tools/serialization-runtime/README.md`. Compile/test actual shared TS source; keep source-of-truth in cocos-shared and sync engine. ManagedGraphCodec is explicit trusted per-host baseline, not automatic scene serialization; do not feed its document to legacy codec or claim Map persistence. No native acceptance without actual E2.

- S3/S3b runtime tests now 12 cases; preserve old v1 tags and validate typed keys before game constructors. Only managed keys supported for object identity (external resolver pending), don't treat collection codec as native Cocos or Inspector support.

- Runtime tests now 16; ExternalReferenceOptions resolver must return preloaded canonical objects and enforce scene/class/lifetime. No fabricated IDs, no native loader activation. Test actual Cocos before claiming asset resolution.

- Runtime regression suite now 20 tests. Inline object values require exact registered class and clone by occurrence; do not use as Map object keys. Asset scope validates transitive reachable bindings. Generated bindings/native acceptance still pending.

- Run `tools/semantic-index` npm test (13 cases) and standalone runtime tests (20). Generator CLI uses strict mode and same persistent IDs; compile emitted bindings before use, never consume stale output after failure. No native activation or claims without E2/E7. See generated binding checkpoint.

- Rust semantic metadata baseline: run `cargo test --test semantic_metadata` then workspace tests on configured toolchain. Five tests added but not run in sandbox. Do not activate this consumer without successful generation/freshness policy and actual producer compatibility; bindingReady/managedEligible not runtime authorization.

- Verified G0 run 47121983572: Rust 1.100.1 Windows MSVC/Linux X11, 82 workspace tests each and producer-generated metadata test on Windows pass. Use pinned CI toolchain; no native E2 pass claim from fixture generation alone. Dashboard CI pin separate.

- Semantic generation service baseline: use absolute trusted host tool paths, run on worker, refresh per request and invalidate on input changes. Staged output only, never consume stale snapshot or publish generated source before typecheck. One writer of persistent IDs; standalone CLIs don't share adapter lock. New CI explicit `real_generator_roundtrip` required before acceptance.

- Semantic fingerprint v1: use `checked_snapshot(project, generator)` for reuse, not `has_snapshot` (presence only). `--check` never writes IDs, reanalyzes with observed compiler inputs. Host-local semantic digest, not target build cache or concurrent filesystem snapshot. Previous generator service CI 47126544124 green; verify new revision. No native activation.

- Semantic Build preflight: disabled by default, opt-in only for strict supported projects. Configure trusted absolute COCOS_SEMANTIC_NODE/TOOL/TYPESCRIPT on host. Validate before output clear; report authored-source fingerprint only. Do not claim target compilation, generated registry activation, Inspector or in-editor Play integration. Existing UI synchronous; worker/staging and M2/M3 next. Run new semantic_build tests and inspect CI.

- Build publication: use `infrastructure::build::output::StagedOutput`; write to stage, report final paths, never clear the published folder before complete artifact/report generation. Do not steal stale .<output>.publish locks or discard previous backup; follow recovery in SERIALIZATION_ROADMAP.md. Run workspace tests including semantic_build. No crash-atomic exchange or native acceptance implied.

- Build UI routes through start_build/poll_build, not synchronous build. Use BuildControl checkpoints and enter Publishing before rename; cancellation is cooperative, not process-tree kill. Keep project-file enumeration fallible. Do not start npm operations while a build is active. Test semantic_build and manual UI, verify CI before acceptance.

- Production Node generator must share BuildControl and check cancellation before/after child execution; use direct child kill/reap before normal cleanup, report failures. Normal window close while building defers until poll_build completes, suppresses browser launch, does not pump new actions. No process-tree/forced-termination guarantee. Run explicit real_generator_cancellation in CI and verify GUI separately.

- M2a: use pinned compiler resolver, distinguish import/require and declaration/runtime candidate, do not execute packages or enable unsupported targets. Run `module-resolver.test.cjs` via npm test. No Build/semantic integration until graph and bundler parity; see MODULE_AND_PLATFORM_BUILD_PLAN.md.

- M2b: use AST graph with explicit entries and pinned resolver; preserve edge locations and canonical identity, distinguish SCC from execution order. Run module-graph tests. Syntactic graph is not a security allowlist or emitted-code proof; no Build activation until capability/transform/bundler parity.

- M2c: use buildPortableModuleGraph for strict Web candidate diagnostics, keep discovery separate. No implicit polyfills or blanket node_modules scan. Policy syntactic/conservative, not security allowlist. Run module-capabilities tests. Require M3 bundler execution/parity before Build activation.

- M3a: use graph-backed bundleWeb for experimental Web candidates; never silently fall back to esbuild resolver, reread validated sources or execute project modules in production. Pin host esbuild, keep Node host-only. Run npm run test:bundle (VM fixture execution) and check Windows/Linux CI. No typechecking, generated registry or Build activation yet.

- M3b.1: use bundleCheckedWeb for opt-in strict TS validation; provide explicit project declaration roots; type errors must stop esbuild. Unchecked bundleWeb remains experimental. No generic getComponent or editor-only transform yet; run test:bundle and verify CI. Do not claim actual Cocos runtime acceptance.

- M3b.2: use opt-in bundlePreparedWeb for whole-line conditional directives before graph/checker/bundle. EDITOR false, BUILD/WEB true, explicit DEBUG/PREVIEW. Do not preprocess third-party packages/declarations or mutate authored files. Do not claim runtime if(EDITOR) stripping or generic lowering yet. Run module-preparation and actual test:bundle CI.

- M3b.3a: use symbol-aware lowering only with checked Program and semantic persistent IDs. Do not enable output until generated registration, post-transform checking/graph and source maps are integrated. No text-based interface name matching. Run component-query.test.cjs and verify full CI; fixture is not engine acceptance.

- M3c.1: generate interface registry only from fresh strict metadata and lowering required IDs. Do not auto-register or silently activate until class imports, bootstrap and post-transform graph/check are integrated. Run interface-registry and bindings tests. VM with mocked cc is not native acceptance.

- M3c.2a: generate bootstrap and bindings from the same fresh strict metadata. Register IDs before class imports, await readiness before scene load; never statically import game classes before registration. Validate generated virtual sources through post-transform graph and checker before Build activation. Run runtime-bootstrap and bindings tests. Failure is sticky; no runtime rollback or native acceptance.

- M3c.2b: use experimental bundleGeneratedWeb only with fresh target-scoped strict metadata. No generated disk writes or authored runtime imports of bootstrap files. Revalidate graph/types after lowering and bundle final captured source. Run generated-pipeline and test:bundle; fixture is not engine acceptance. Automatic metadata/fingerprint, authored source maps and Rust activation pending.

- M3c.2b regression: CI 47266983887 Windows failed (zero lowerings); never claim accepted until rerun. Use same canonical filesystem system for graph/checker/lowering and run Windows alias fixture. No Build activation.

- CI 47288776284 still failed Windows virtual reads (lowering report succeeded); test both canonical and alias path reads and missing generated parents. Preserve canonical insertion checks, run virtual-modules tests on both platforms, require Windows CI acceptance before M3c.3.

- M3c.3a: use bundleAnalyzedWeb for fresh strict metadata from explicit asset entries; keep previous IDs, recheck observed input reads before returning bundle, never claim a cache or full filesystem transaction. Run target-analysis and bundle execution tests; require CI before acceptance.

- M3c.3b.1: cache only accepted-ID results, replay physical input observations on every hit, invalidate on mismatch/error, never serve stale result after failure. Use fixed compiler adapters per cache instance; run build-cache and actual bundle tests. No ID writes or Rust activation yet.

- M3c.3b.2a: require successful child exit and independently validate fixed manifest artifacts before accepting staging; never publish proposed IDs directly from Node. Keep stage private and outside project; discard failed/partial stage. Run build-stage and child-process bundle tests. Rust consumer/ID persistence still pending.

- M3c.3b.2b: call verify_web_compilation only after trusted successful child exit, pass original request bytes, publish verified in-memory artifacts (never reopen stage paths), keep IDs proposed until host transaction. Run locked Rust tests including actual_node_stage_consumer. Pin sha2, no manual crypto. CI pending.

- M3c.3b.2c: use same .semantic-generation.lock for old/new semantic hosts. Keep PendingWebCompilation alive through publication, explicitly accept IDs only after validation, never roll back reserved identities automatically. Do not claim process-tree kill or atomic ID+output publication. Run actual_web_compiler tests; require CI.

- M4a: use fixed build/web-modules output only, refuse unowned folders, keep project lock through staged publication. Require fresh BuildControl, advance Publishing before accepting IDs, never delete reserved IDs after publication failure. No runtime activation/Build UI yet. Run actual_web_module_publication and workspace tests; CI pending.

- M4b: keep Web module mode opt-in and module-only; explicit roots, trusted COCOS_SEMANTIC_NODE/COCOS_WEB_COMPILER_TOOL, disallow Preview/native/legacy semantic preflight combinations, never auto-open browser. Historical M4b behavior; superseded by V2-only Build/Preview replacement plan. Run actual_module_build_worker and workspace tests before accepting.


- Programmable render plan: R12–R20 in engine rendering roadmap, editor 13.11–13.13/11.5–11.6/15.5. Use Cocos .effect/CRP/Batcher2D, typed ScriptableObject feature registry, distinct per-element modifiers and composite capture/post-bake. No Unity C# or shader import guarantee, no second renderer, no unsafe JSON eval, no render acceptance without actual engine/target tests. M5/E3/E7/R0 first. Preserve MIT notices if later copying code; this session plan only.


- Rendering V2: read docs/LIGHT_2D_AND_RENDERING_V2_ROADMAP.md and engine docs/RENDERING_V2_AND_LIGHT_2D.md. Owner authorizes high-level renderer rewrite; V0 ADR selects scope after actual baseline. Preserve GFX if viable, one active renderer/camera, no second Rust game renderer. V2 only, offline migration, real target acceptance, Light2D and custom shader contracts before activation.

- SP1b.3d.2b: keep visual preparation controls on the detached recipe row; use application helpers for flags/stages, never infer renderer context or silently replace invalid JSON. Explicit template replacement resets payload. Test preparation_templates_are_structural_only_and_roundtrip and visual_policy_edits_preserve_context_and_reject_invalid_changes; verify CI and real screenshot before acceptance.

- SP1b.3d.2c: use shader_renderer_context for visual material context edits; preserve attachment order and global vertex location uniqueness, do not infer shader inputs or silently rewrite malformed JSON. Apply validates layout, Engine remains authority for actual pass/reflection. Run layout_checks_global_locations_alignment_ranges_and_attachments, context_edits_preserve_mode_and_attachment_order and additions_are_bounded_and_do_not_expand_stride; verify CI and screenshot before acceptance.

- SP1b.3d.3a: incremental shader builds require a trusted session receipt, exact fresh preparation/discovery identity, detached verified copies, and final staged verification. Do not fabricate compiler cache hits or link old output into new publication. Run actual_multi_shader_batches on pinned Engine CI; cross-catalog reuse and GPU qualification remain pending.

- SP1b.3d.3b: do not normalize or ignore compile request fields to obtain reuse. Require same group, exact request bytes, source fingerprint, fresh provenance, pinned old discovery and Engine verify-prepared on rebound stage. Run actual_multi_shader_batches including full-compile equivalence and verification failure rollback. No device or persistent cache claims.

- SP1b.3d.3c: never persist trust receipts inside project or derive them from existing output. Use ReceiptStore with canonical project identity and host user config only; save after successful staged publication, no save on inspection/failure, warn if persistence fails. Test receipt_survives_reopen_and_is_bound_to_canonical_project, corrupt_or_project_local_receipt_cannot_be_used, Unix receipt_directory_and_file_symlinks_are_rejected, and actual_multi_shader_batches reopen simulation. Verify CI/UI before acceptance.

- SP3a: shader delivery must use independently pinned source index, actual consumer package demand, exact object hashes, separate staged output and no cross-output hard links. Test package_demand_does_not_promote_dlc_only_shader_to_boot, rejects_invalid_graph_and_consumer_reachability and actual_multi_shader_batches delivery assertions. No signed-manifest or runtime qualification claim.

- SP3b: package manifests are hash-addressed objects, package IDs are never paths. Verify exact projection and all referenced objects. Delta requires two independently pinned complete stores with same target/toolchain; obsolete is advisory only. Test package_inventory_deduplicates_dependency_objects, delta_counts_only_missing_content_and_never_requests_deletion, and actual_multi_shader_batches archive/rebound delta. No download/runtime/signature claims.

- SP3c: use ShaderDeliveryAction/BuildJob for UI packaging and compare, no UI thread IO, no scene/profile mutation, no browser. Require trusted archive/current digest, keep previous shader receipt unchanged, no implicit archive/deletion. Test actual_multi_shader_batches worker packaging/comparison; real GUI acceptance pending.

- SP3d: scoped transfer requires verified v2 source, exact Boot/package dependency closure and actual cache hash+size readback; no trust from filename, no cache mutation. Keep audit metadata separate and global manifest transfer conservative. Test scoped_transfer_excludes_unrelated_packages_and_deduplicates_dependencies, scope_rejects_unknown_package_and_legacy_manifest, cache_probe_checks_bytes_not_just_filename_and_size and actual_multi_shader_batches. Runtime/signatures pending.

- SP3e.1: never infer trust from a delivered public key or signature alone; use independent policy, Ed25519 canonical SPKI key pin, exact bytes, domain tuple and minimum sequence. Keep private keys outside project. Run node --test tools/shader-compilation/delivery-signing.test.cjs and actual_multi_shader_batches (fixture on-demand-only: empty Boot, nonempty DLC). No persistent anti-rollback or runtime claims until implemented.

- 2026-12-06 SP3e.1 Windows follow-up: CI 47657117797 signing CLI failed at lstat/fstat identity comparison. Compare stable path snapshots plus opened handle type/size on Windows; retain POSIX handle identity checks. Trusted local input paths required; this is not a hostile filesystem race-proof sandbox. New CI pending; no release.

## SP3e.5 — Cross-repo signed delivery acceptance test (2026-12-06)
Editor previous 1b032a3 CI 47657500207 passed. Engine aa74fb2 activation tests passed; Chrome profile cleanup ENOTEMPTY failed and Windows matrix cancelled. Engine follow-up 240bd5c4e01bf62ab9cd8c2805565b68dc9ddc00 implements scoped package lease/read/release and fixes profile cleanup retries. Editor Linux shader CI now pins that Engine revision, exports explicit trusted COCOS_SHADER_DELIVERY_BRIDGE and asserts it exists; actual_multi_shader_batches invokes it with real rebound multi-batch v2 delivery path, trusted manifest digest from Rust publication, and absolute Editor host signer path. Bridge creates ephemeral test Ed25519 key, signs via actual Editor tool, activates Boot, restores, loads every selected package twice, verifies scoped metadata/bytes, warm cache and lease release, checks no audit fetch; Rust checks bridge status, digest, package count and runtimeQualified=false. No private production key, network, persistent runtime device or GPU. Local ignored test without bridge env keeps older host-only behavior, CI requires bridge. New CI pending on both repos, no actual acceptance claim until it passes. Next resource ownership/GPU integration and native adapters; no tag/release.

## SP3e.8 — Real signed shader delivery to native Vulkan dispatch CI (2026-12-06)
Previous Editor a947a9b CI 47661286126 passed signed metadata/cache integration; Engine 1de4d67 CI 47663766071 passed standalone Lavapipe compute import/dispatch. Linux CI now pins Engine 194c01db45378a9ca16e7cd6885cbbfc405e275c, installs Vulkan SDK/Mesa Lavapipe for tests, builds explicit CMake opt-in native probe, requires executable and ICD, passes absolute COCOS_VULKAN_COMPUTE_PROBE to Engine signed delivery bridge in actual_multi_shader_batches. Actual rebound multi-group Rust v2 export and Editor ephemeral signer feed Engine active root/lease, compiled binary resolver, ShaderPipelinePool and VulkanBinaryComputeFactory, reserialized bytes must match signed artifact SHA-256 before subprocess VkCompute dispatch. Rust asserts 2 groups, 2 dispatches, one unique binary, 64 verified values, 2 projected requests created/retired, runtimeQualified=false. CI opts in explicitly; local absent probe keeps prior metadata-only test path. Probe uses isolated software Vulkan devices and fixed 128-byte storage buffer/workgroup 8x4x1; no production JSB/native renderer integration or persistent GPU handle claims. No Rust/npm dependencies; Vulkan tools are CI only. New CI pending, no local Vulkan headers/glslang. Next actual external COCOS_X_PATH source/binding access, graphics pipeline subset and fence-aware retirement. No tags/releases.

- SP3e.8 CI pin correction: Engine e10eec03e39ff6a774b8069fda86f11ec3554cf0 decodes detached Uint8Array compiled metadata before JSON.parse. No other runtime changes; signed native fixture CI pending. No release.


## Physics V2 — Box2D / Box3D integration roadmap (2026-12-06)
Engine commit e13ec6358a5a203dee190173a0d8b777e2436889 adds docs/PHYSICS_V2_ROADMAP.md (https://github.com/PhuNope/cc-engine-custom/blob/main/docs/PHYSICS_V2_ROADMAP.md), milestones PH0–PH6. Release baselines Box2D 3.2.0 and experimental Box3D 0.1.0 alpha; PH0 must resolve immutable revision/digest and audit licenses; no solver added yet. Editor owns project/target backend settings, serialized stable component schema, inspector and material/joint/layer UX, gizmos/debug draw, undo/redo, collider cooking and migration preview with backups; preview runs the engine's actual backend via IPC (no duplicate Rust solver). Preserve existing project IDs and legacy backend selection until explicit migration. New V2 IDs box2d-v3 and box3d-v0 planned, opt-in and mutually exclusive per dimension; no silent fallback, no default backend switch without platform acceptance and user approval. Update canonical cocos-shared/engine-features and sync Engine copy only during feature-clipping implementation PH5; validate physics feature/backend ABI in remote package manifests; native/WASM ABI changes need compatible player. Web WASM scalar/SIMD/thread qualification, Linux/Windows/macOS, Android arm64, iOS device/simulator; test collider roundtrip, play/stop isolation, cooked asset reproducibility, stripped build size and invalid bundle rejection. PH0 can proceed in parallel with shader delivery; no actual physics runtime change in this commit. Prior Editor bf72663 CI 47668751450 passed, including real signed Vulkan compute bridge. No tag/release.

## Physics plugin architecture and deformable simulation (2026-12-06)
Engine 50edd2a6b1a88ada37c363a9a716d7b39e9e7ad0 implements startup-only typed third-party physics registration/selection (2D/3D), existing component factory adapters, capability query/warning and strict missing-adapter errors for selected plugins. See https://github.com/PhuNope/cc-engine-custom/blob/main/docs/PHYSICS_BACKEND_PLUGIN.md and PHYSICS_V2_ROADMAP.md PH1a/PH7–PH10. Existing serialized ccclass IDs remain unchanged; CubeCollider is alias of BoxCollider, not a new serialized type. Do not generate plugin-specific SphereCollider/RigidBody components or duplicate solver in Editor. Plan plugin descriptor (ID, API/ABI/version, platform artifact digests, capability matrix, optional operations, license), explicit backend choice per dimension and bootstrap before physics world; scene validation maps existing component IDs and required operations to capability. Inspector shows unavailable/experimental/not-integrated warning with backend/version, target, scene/node/component and mitigation; preserve unsupported serialized data for editing; required capability blocks build/preview activation, optional visual degradation only explicit project policy. SoftBody2D/3D, Cloth/Cloth2D, Rope, deformable mesh, fluid and vehicle are planned, Engine currently reports PHYSICS_CAPABILITY_NOT_INTEGRATED and returns false on check; do not treat underlying solver brand as evidence. PH7 typed deformable ports, PH8 2D, PH9 3D cloth/softbody, PH10 extended solver and platform tests; independent deformable backend possible with explicit rigid coupling capability. Feature clipping must retain framework while excluding unselected built-in solvers, bind remote bundle required features and ABI, reject incompatible loads; no schema/feature sync until actual implementation. Engine tests pending, no Editor runtime/UI code in this docs-only change. Next PH0 source lock, PH1b lifecycle and operation-level diagnostics, PH4/5 UI/build validation. Rendering depth/stencil deferred to prioritize user request. No tag/release.

## Camera V2 live view (2026-12-16)
Read docs/contracts/managed-game-camera-stream-v1.md alongside the frame
contract. Keep capture and decode off the UI thread. Preserve the single
pending packet and per-session latest frame. Verify both EditorApp exit
tests in both paired Engine jobs. The sample has a static clear color and
the Director count advances. For input see managed-game-camera-input-v1.md
in docs/contracts. Preserve opt-in capture, the bounded queue and reset on
loss of focus. Keep the actual cc.input assertions before Stop cleanup.

## Camera V2 pilot (2026-12-16)
Pilot demo is a trusted, opt-in WebGL sample in the isolated Engine. The
authored Camera still starts with a solid clear. Read the camera pilot
contract and preserve the paired pixel and focus-loss tests. Do not treat
the temporary pilot as general cc.Sprite or project script support.

## Camera V2 pacing (2026-12-16)
Keep the stream contract identical across repos. Preserve the one-packet limit,
per-session PNG validation and independent bootstrap. Pair the Editor commit
with both Engine CI runners and check texture reuse plus alternating drag samples.

## PH2e.4f.1 — Single Sprite (2026-12-17)
Keep the default and plain Camera profiles strict. Read the mirrored
managed-game-camera-sprite-v1 contract. Use the paired actual_editor_camera_sprite
test on both OSes. Preserve exact asset comparisons and worker-only disk access.

## PH2e.4f.2 — Sprite layers (2026-12-17)
Read managed-game-camera-sprites-v1 alongside the single-Sprite contract.
Keep single-image admission strict. Check actual_editor_camera_sprite_layers
in both Engine jobs, including the initial image and live captures. Never
sort draws by texture alone or confuse camera mask bits with layer ranks.

## PH2e.4f.3 · Render Objects (2026-12-17)
Read docs/RENDER_OBJECTS_ROADMAP.md. Keep renderObjectsV1 scoped to
the managed Sprite stack. Preserve the unmodified source and verify
actual_editor_camera_render_objects in both paired Engine jobs.

## PH2e.4f.4 · Project Material (2026-12-17)
Use the paired Sprite stack contract. Material uses Assets UUID and
Effect uses .effect.meta. Keep worker-only source reads, mode 0..2
compatibility and the independent actual_editor_camera_material test.

## PH2e.4f.5 · RO2b
Read the updated Sprite stack contract. Preserve the canonical PNG set,
worker-only chunk reads and independent Aurora and Prism pixel checks.

## PH2e.4f.5 · Assets drag regression (2026-12-17)
The Prism chunks directory shifted the sample tree. Run 50015465347
exposed an obsolete hardcoded drag origin. The UI test now locates
the painted Coin.prefab label with the same helper as double-click.
Runtime and the Engine pin 7d5be00 are unchanged. Verify the full drag
suite including real pointer movement, placement and prefab edit mode.

## PH2e.4f.6 · Material Inspector
Keep material edits in the typed domain projection and EditMaterial.
Check material_inspector_switches_pass_and_edits_only_the_selected_variant
on both platforms. Preserve unrelated metadata and history on conflicts.

### RO2c.1 headless Inspector regression test
The egui test clears texture deltas after each frame because it has no renderer.
This fixes the c850e1b Linux test panic before pass selection. Production rendering is unchanged.

## PH2e.4f.7 · RO2c.2a (2026-12-17)
Prism now combines detailTexture with the panel PNG as maskTexture.
Inspector derives up to four texture fields per pass from the Material.
Stage checks the selected Effect properties, and redraw binds in name
order. See docs/contracts/managed-game-camera-sprites-v1.md in both repos.
Check actual_editor_camera_prism and sprite-material.test.mjs after changes.
Next extend reflection to non-texture uniforms and reuse compiled programs.

### RO2c.2a · packet regression coverage
Use runtime-prism.scene for sampler packing. Only a selected project Material
indexes extra texture candidates. The test expects one additional 2×2 PNG,
shared panel reuse and rejection of an unresolved UUID. Runtime unchanged.

## PH2e.4f.8 · RO2c.2b (2026-12-18)
Camera V2 Prism now exercises float, bounded float and vec2/3/4 uniforms.
See the numeric section in the paired managed-game-camera-sprites-v1 contract.
Test Pass 1 with uGain at 0.5 and restart Play. The filtered half darkens,
the other half stays unchanged. Check actual_editor_camera_prism with
default values. The stage keeps values out of the shader key. Linked
program reuse across draws with different materials remains RO2c.3.

## CRP2g · Opaque depth (2026-12-22)
See docs/OPAQUE_DEPTH.md for the paired actual_opaque_depth_order check.
Keep priority changes and command tracing confined to the developer viewer.

## CRP2h · Shared frustum (2026-12-22)
See [paired test and viewer](docs/SHARED_FRUSTUM.md). Keep observation code out of the staged game.

## CRP2i · Camera movement (2026-12-22)
Run [both frustum sequences](docs/SHARED_FRUSTUM.md) with the existing paired test. Verify the Engine checkout includes the Camera poses.

## CRP2j · Orthographic zoom (2026-12-22)
Use the [paired frustum test](docs/SHARED_FRUSTUM.md) with all 19 views. Preserve the fixed transforms in zoom mode.

## CRP2k · Wheel zoom (2026-12-22)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) with both preset and interactive checks. Keep browser input out of the Rust stage.

## CRP2l · Drag and wheel (2026-12-22)
Use the [paired frustum test](docs/SHARED_FRUSTUM.md) with 19 presets and 13 interactive observations. Preserve the separation between viewer and game input.

## CRP2m · Zoom at the pointer (2026-12-22)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) with 19 presets and 19 interactive observations. Include the high-DPI round trip.

## CRP2n · Object picking (2026-12-22)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) with the selection checks. Preserve the shared assets and test both blue owners.

## CRP2o · Frame selection (2026-12-22)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) with the keyboard, button and resize checks. Keep the viewer shortcuts separate from native Editor commands.

## CRP2p · Multi-selection (2026-12-22)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) with 19 presets and 36 interactive observations. Verify independent selection of both blue owners and framing of unequal bounds.

## CRP2q · Rectangle selection (2026-12-22)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) with the 7 rectangle gestures at DPR 2. Preserve plain drag navigation and cancellation without changing selection.

## CRP2r · Move selection (2026-12-22)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) including the 11 movement observations. Check rollback of both camera and selected transforms after focus.

## CRP2s · Grid snapping (2026-12-23)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) including the 7 snap observations. Preserve off-grid spacing and free movement by default.

## CRP2t · Axis constraints (2026-12-23)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) including the 7 axis observations. Exercise X, Y, Escape and F after using the grid selector.

## CRP2u · Keyboard nudging (2026-12-23)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) including the 11 keyboard movement observations. Preserve native selector input, pointer ownership and repeated steps across pending frames.

## CRP2v · Undo and redo movement (2026-12-23)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) including 16 history observations. Preserve one step per committed drag or held key and retain redo across cancellations.

## CRP2w · Numeric XY offsets (2026-12-23)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) including 9 numeric movement observations. Preserve typed decimals under grid snapping, axis locks and one undo step for the group.

## CRP2x · World position (2026-12-23)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) with the 11 world position observations. Preserve blank axes at full precision and reset absolute entry when switching to a group.

## CRP2y · Group center (2026-12-23)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) with 11 group center observations. Include culled owners, verify the projected center against the combined bounds and preserve one undo step per placement.

## CRP2z · Align objects (2026-12-23)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) including 17 alignment observations. Check the six alignment commands with differently sized owners, locked axes and one undo step per edit.

## CRP2aa · Distribute objects (2026-12-23)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) including 12 distribution observations. Check equal edge gaps, fixed group bounds and preserved redo when space is insufficient.

## CRP2ab · Custom spacing (2026-12-24)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) including 12 custom spacing observations. Verify pair support, all three anchors, axis locks and redo after invalid input. Preserve fixed-span automatic distribution.

## CRP2ac · Spacing preview (2026-12-24)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) including eight preview observations. Keep the overlay separate from picking. Verify the projected and applied bounds match after resize and that cancel preserves redo.

## CRP2ad · Frame both layouts (2026-12-24)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) including 16 preview framing observations. Check both sets of projected outlines at DPR 1 and 2, preserve the draft and redo, and respect manual navigation on cancel.

## CRP2ae · Preview framing preference (2026-12-24)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) including 12 preference observations. Preserve explicit framing in manual mode. Verify pending cancellation, draft retention, resize, redo and operation with session storage blocked.

## CRP2af · Layout export (2026-12-24)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) including 11 export observations. Check UUIDs and committed positions for all three owners during drag and spacing previews, after undo/redo and after reset.

## CRP2ag · Layout import (2026-12-24)
Run the [paired frustum test](docs/SHARED_FRUSTUM.md) including the browser import check. Reject incomplete, mismatched, duplicate or invalid v1 layouts before recording one viewer history entry. Keep the Rust scene unchanged.

## CRP2ah · Native layout import (2026-12-24)
Keep the importer on the application's Scene/History boundary. Run editor_flow layout_import tests and the shared-scene identity and panel unit tests. Do not match old viewer fixtures by owner name; use the actual authored scene URL and runtime UUID helper.

## CRP2ai · Native layout file input (2026-12-24)
Use bounded native file reads; do not call egui dropped-file bytes() or auto-apply. Run layout_file, layout_import_panel and editor_flow tests. Windows chooser is a separate platform acceptance gate.

## CRP2al · Persisted layout Camera verification (2026-12-25)
Always qualify Save Scene with a cold reopen at the same URL. Play captures
the in-memory graph, so same-context Play cannot prove persistence.
Check all owners in the packet, including a culled owner. Detached Chromium
receipt/pixels and OS-contained EditorApp Play/Stop are separate gates.
Do not confuse the existing wheel timeout with this fixed-layout oracle.

## CRP2ak · Native viewer layout export (2026-12-24)
File → Export Viewer Layout writes only a new .json file from the authored
scene (not the import preview). Same saved scene URL, v1 schema, complete
static leaf mesh owner set and finite Float32 coordinates; no scene save,
history, selection or Engine runtime change. Keep import and export on the
same identity/owner validation. Windows chooser selects a destination only;
the explicit Export action writes it.

## CRP2aj · Scene layout ghost (2026-12-24)
Use the pending validated plan as the only overlay source. Do not mutate authored graph/selection or add hit targets; test real egui Preview/Frame/Cancel/Apply and stale/close invalidation.

GD11C: managed Sprite atlas flipbook and local rectangular clip; see [GD11C plan](docs/GD11C_SPRITE_ATLAS_PLAN.md). Windows source/qualification only; generic Canvas controls and focus deferred.

GD11D: managed root Sprite Button/Toggle/Slider, native mouse/keyboard focus and debug observation. See [GD11D plan](docs/GD11D_MANAGED_CONTROLS_PLAN.md); nested Canvas and runtime localization remain unqualified.

GD11E: nested managed native Node panels, viewport intersection, vertical scroll, panel content layout. See [GD11E plan](docs/GD11E_NESTED_SCROLL_PLAN.md); TextInput and dynamic localization remain unqualified.

GD11F: managed Labels/TextInput, text/IME transport, font fallback and runtime locale switch. See [GD11F plan](docs/GD11F_TEXT_LOCALE_PLAN.md); general native Canvas and custom font shaping outside managed scope.

GD15: Build > Export Presets submits only saved Scene UUID/revision and project
defaults. Managed WebGL2 stage is separate from legacy artifact/preview builds.
Debug is uncompressed Engine, Release compressed; no arbitrary project scripts
or unsupported target claims. Explicit optional raw resource bundle closure,
no implicit script copying or runtime AssetManager activation. Worker seals
detached bytes into unique preset directories, rechecks source and identities,
then atomically publishes; prior unrelated directories refused. Queue cancel
does not interrupt publishing. Standalone launcher verifies exact receipt and
inventory, loopback only; no automatic deployment. See docs/GD15_EXPORT_PIPELINE_PLAN.md.

GD16: the only dynamically installed Editor plugin capability is reviewed
SDK v1 JSON, exact manifest bytes/hash and declared permissions, machine-local
per-project checked catalog. Install/update disabled; explicit enable.
Never auto-load loose or project packages, JS/DLL/WASM or shell hooks.
Namespaced owned schemas/templates/messages/store/range drawers, custom dock,
inspector headers/sections and selected-only scene gizmos, pure bounded
import source-size and build scene count guards. Disable/remove drops owned
panel instances, routes, queued events, schemas/templates/shortcuts/store/hooks
without touching authored scene values, source assets or History. Legacy core
and sample are embedded. Executable sandbox remains a separate security design.
See docs/GD16_PLUGIN_SDK_PLAN.md.

GD17: Dashboard stays a separate companion repo with shared structural
health contract and Windows x64 CI. Exact assigned engine, persisted pins and
recent project list; no silent engine replacement. Project Git only touches
index/object storage on explicit reviewed actions, single literal path and
exact SHA. No external filters, hooks, shell, auto merge, commit or push from
the UI. Conflict typed references are inspected, manual source resolution
only. Project Health audits saved files/current scene/recovery/build logs,
no repair on inspection. GD13 unfocused controls never acquire focus from
gameplay Space/Enter/arrows; GD14 native Web Audio reduction measured separately
from automatic makeup gain with actual loud/quiet dynamic range test.
See docs/GD17_PROJECT_WORKFLOW_PLAN.md.

EV8: retired authored callback API is not present in the runtime. Use docs/EV8_REMOVE_LEGACY_EVENTS_PLAN.md and offline migration; no fallback.
