# Comprehensive Editor capability roadmap — Unity 6 / Cocos Creator 3.8 benchmark

## 2026-12-28 · Expanded benchmark: Godot Editor

See [GODOT_EDITOR_ROADMAP.md](GODOT_EDITOR_ROADMAP.md) for the pinned upstream
audit, current gap matrix, GD0–GD18 ordering, concrete subsystem mappings
and Windows acceptance. It refines this plan without renumbering or dropping
existing packages. The 2026-12-25 Windows-only Editor host decision overrides
historical Linux/macOS acceptance text below; Engine game targets remain independent.

## CURRENT POLICY — 2026-12-05: new runtime only

[UNIFIED_RENDERING_CANVAS_VFX_ROADMAP.md](UNIFIED_RENDERING_CANVAS_VFX_ROADMAP.md) supersedes all earlier legacy-default/opt-in/dual-renderer/legacy-fallback and separate legacy Build/Preview requirements below. V2 only; no Legacy selector or runtime adapter. M4b's module-only build is an internal stage/diagnostic in target architecture, not a parallel user-facing mode. Replace synthetic game preview and old source-copy pipeline with real engine V2 host. N0–N6/P0–P9 engine and Editor 10.4/11.13–11.14/13.16–13.20/15.7/8.5/4.1 cover world SpriteRenderer, three Canvas modes (Overlay no camera), new CPU ParticleSystem and GPU VFX Graph with collision. Old code is reference until replacement tests pass, then remove obsolete paths; optional offline migration/backup, preserve new staged build rollback. WebGL2 CPU simulation explicit, GPU compute targets separately qualified; no silent fallback. Do not delete unrelated working APIs. Planning only, no new runtime/UI acceptance.


Status: planned expansion approved by owner on 2026-12-03; not implementation. Existing feature numbering stays stable. Rust desktop editor, TypeScript game logic, existing Cocos TS/native runtime remain architectural constraints. This is an independent editor, not a Unity clone or a claim of parity. Prioritize shipping 2D games before full 3D authoring; add 3D as an explicit later milestone, not a rewrite of the 2D tool.

## Research baseline and evidence

Public official references checked 2026-12-03:
- Unity 6.0 LTS manual: https://docs.unity3d.com/6000.0/Documentation/Manual/UnityManual.html — core feature inventory and links to animation, audio, 2D, lighting, rendering, physics, UI, packages, platforms, multiplayer, optional Cinemachine/ProBuilder/Shader Graph/VFX Graph.
- Unity assets: https://docs.unity3d.com/6000.0/Documentation/Manual/AssetWorkflow.html ; profiler: https://docs.unity3d.com/6000.0/Documentation/Manual/Profiler.html .
- Cocos 3.8 LTS manual: https://docs.cocos.com/creator/3.8/manual/en/ — 2D/3D, scripting, UI, animation, physics, particles, terrain, rendering, audio, asset bundles, localization, extension and native workflows.
- Cocos editor UI: https://docs.cocos.com/creator/3.8/manual/en/editor/index.html ; scene: https://docs.cocos.com/creator/3.8/manual/en/editor/scene/ ; Inspector: https://docs.cocos.com/creator/3.8/manual/en/editor/inspector/index.html ; build panel: https://docs.cocos.com/creator/3.8/manual/en/editor/publish/build-panel.html ; project settings: https://docs.cocos.com/creator/3.8/manual/en/editor/project/ ; asset bundles: https://docs.cocos.com/creator/3.8/manual/en/asset/bundle.html ; Unity migration guide: https://docs.cocos.com/creator/3.8/manual/en/guide/unity/ .
- Repo audit: editor baseline 51f6a3fe7bc33bc4aa56db4c8cba9b0fe3d09ae9; engine baseline 505d09a8f9091a3f0e1414d8ab0920b34dce758d. Reviewed existing plans and source tree. Editor has assets/build/console/extensions/game/hierarchy/inspector/scene/settings panels; native export and smoke harness not runtime accepted. Engine tree already has 2d, 3d, animation, rendering, physics, physics-2d, terrain, particles, audio, input, profiler, tiledmap, UI, Spine, sorting, WebGPU, XR. Directory presence is not a verified runtime capability. This is a feature-family/gap study, not a hands-on audit of every Unity/Cocos version or package. Package-level features below are proposals inspired by workflows, not all core features.

## Comparison and gap matrix

| Area | Unity reference | Cocos reference | Rust editor baseline / gap | Roadmap |
|---|---|---|---|---|
| Workbench | Docking, scene/game, hierarchy, Inspector, project/search | Scene, Hierarchy, Assets, Inspector, Console, preferences | Basic docks and panels present; UX depth, recovery, multi-scene missing/unverified | 9 |
| Scene editing | 2D/3D handles, snapping, layers, prefab mode, camera tools | 2D/3D scene gizmos, reference image | 2D transforms, pivot/local modes and bookmarks coded; no complete 3D viewport | 1/2, 9, 10 |
| Inspector | Serialized properties, multi-object, custom drawers | Component property metadata and custom inspectors | Data-driven schema, script properties; expand complex editors, batch and validation | 9 |
| Assets | Import settings, package manager, dependencies, asset bundles/Addressables | Asset DB, meta/sub-assets, bundle settings | Basic asset list and M1 npm; real importer, stable IDs and bundles missing | 4.0, 5 |
| Preview | Play/pause/step, Game view, profiler | Browser/device preview | Legacy renderer; native exporter and E2 harness pending | 3/4, 15 |
| Animation | Clips, state machines, Timeline, optional Cinemachine | Animation editor/graph, procedural animation, skeletal animation | Phase 6 thin timeline plan | 6/12 |
| 2D/UI | Sprite/tilemap tools, Canvas/UI, UI Toolkit | SpriteFrame/atlas, Widget, Layout, UI components, Spine | Basic schema/rendering, no rich authoring | 11 |
| Rendering | Lighting, materials, shader/VFX graph, render pipelines | Effect/material, custom pipeline, particles, terrain | No native render authoring beyond basic 2D | 10/13 |
| Gameplay | Physics, input, audio, navigation | Physics2D/3D, input, audio, tween | Runtime subsystems exist upstream, editor tooling largely missing | 14 |
| Performance | Profiler, frame debugging, memory analysis | Stats, graphics/native profiling | Console only; need actual remote telemetry | 15 |
| Build | Multi-target profiles, package and build tooling | Platform build panel, feature cropping, texture compression | Web legacy and opt-in exporter; platform plan exists | 8 |
| Extensibility | Editor scripting, custom inspectors, packages | Extension manager, messaging, build hooks | Basic extension API; trusted runtime and SDK missing | 7/16 |
| Team workflow | Version-control-friendly assets, test/build tooling | Asset DB/editor extensions and diagnostics | Project files, no merge/recovery/automation workflow verified | 9/17 |

## Delivery sequence (do not jump past validation gates)

G0: reproducible checkout/CI on Windows and Linux (macOS as needed), fix portable Cargo config/backend features, Rust workspace and Dashboard build/test, engine declaration build + E2 fixture smoke. Phase 1/2/3 changes are coded, not accepted. Fix failures instead of marking done from code presence. Run UI automation/screenshots on supported hosts.

G1: current M1 baseline -> M2/M3/M4/M5/M6 (4.0/E5), E3 real preview (4), asset pipeline (5/E7), Web production target (8.1/8.2/E6). Finish 2D authoring essentials (9/11) alongside when independent. A small real 2D game imports texture/audio, uses portable npm libraries, animates, plays, builds and launches.

G2: desktop/mobile/minigame packaging per target 8.3–8.6 (do not block one target on another), advanced 2D/gameplay/animation/diagnostics (11/12/14/15). Verify host SDK and real device/browser where relevant.

G3: 3D viewport and rendering tools (10/13) on verified engine capability, advanced extensions (7/16), production workflow (17). Implement independent slices when prerequisites ready. Animation core (6) before 12; profiling instrumentation may start at G1. Optional XR, advanced visual graphs, terrain and mesh editing follow capability spikes; no promised release date.

## Detailed work packages

All rows Planned unless specifically noted. Each task has owner, dependency and acceptance. Avoid giant panels; use application ports, pure domain commands and testable geometry, data-driven registrations, bounded worker jobs, versioned cross-repo contracts.

| ID | Scope / deliverables | Dependency | Acceptance |
|---|---|---|---|
| 9.1 | Workspace: saved per-project layout, dock/float, multi-monitor, panel search, commands palette, shortcuts, localization/accessibility, responsive scaling | Existing workbench/7.1 | Layout survives restart; keyboard-only workflow and 100–200% DPI; screenshot regression |
| 9.2 | Hierarchy: multi-scene tabs/additive editing, stage contexts, scene visibility/picking/lock, isolate, search/type filters, duplicate/reparent/group, batch rename | 1/2/3; E8 | No accidental edits across stages; multi-scene references explicit; command undo roundtrip |
| 9.3 | Inspector: multi-edit mixed values, component reorder/copy-paste/reset, required/disallow-multiple checks, object picker/reference search, arrays/maps/enums, conditional metadata, custom drawers, validation | 1, 6.1/6.2, E8 | Batch edits single undo; scripts schema migration preserves data; errors identify field |
| 9.4 | Prefab/data: complete nested override propagation and stable IDs/reference remap, apply/revert object/structure, unpack, missing refs repair, ScriptableObject inspector, multi-scene persistence | 1/3, E2/E8 | Nested chain roundtrip, no stale remap; source assets preserved; explicit flatten vs native instance modes |
| 9.5 | Recovery: dirty-state/save-all, autosave journal and restore dialog, atomic writes, file watcher/conflict resolution, undo memory budget, crash logs | G0 | Simulated crash/write failure restores last safe data; external modifications never overwritten silently |
| 5.4 | Asset DB: stable UUID/meta move/rename, recursive watcher, import queue/cache/fingerprint, sub-assets, dependency graph/references/unused analysis, missing dependency repair | 5.1/5.1b, E7 | Move asset keeps references; incremental import invalidates dependents; failure keeps previous artifacts |
| 5.5 | Importer UI: texture/sprite atlas/nine-slice, audio/fonts, JSON/text, glTF/mesh/material/animation, model/FBX via licensed audited converter only, per-target settings/preview | E7/10 | Source retained, deterministic import, correct sub-assets and target compression; explicit unsupported formats |
| 5.6 | Bundles/addressable-style groups, dependency dedup, local/remote catalogs, size reports, streaming and offline policies, content versioning | 5.1b, E7/E6 | Build real bundle, load by stable key, release and reload; hash/version integrity |
| 10.1 | Renderer bridge for Scene View: versioned engine preview frame/IPC or native texture bridge spike, input/picking, explicit fallback | E3/E9, 3D proof of concept | Actual lit cube with correct depth and picking; no synchronous per-frame disk serialization; measured latency |
| 10.2 | 3D viewport: perspective/ortho/axis cube, orbit/fly/pan/frame, grid, transform gizmos XYZ, local/world, pivot/center, surface/vertex snapping, camera bookmarks | 10.1/E8/E9 | Correct projection and parent transforms; group undo; no 2D regression |
| 10.3 | 3D scene authoring: mesh/material, camera/light, primitive/model import, LOD, bounds, selection/picking, gizmo overlays, debug draw | 5.5/10.2/E9 | Model appears in Editor and runtime consistently; material assignment/undo; tested asset references |
| 11.1 | Sprite editor: trim/pivot/borders, atlas packing/preview, sorting layers, 2D lighting capability, Tilemap/Tiled import/edit brush, grid/isometric | 5/E10 | Atlas UVs/nine-slice and tilemap load in real game; pixel-perfect scene |
| 11.2 | UI authoring: Canvas/design resolution, anchors/layout/widget, screen/safe area, Button/ScrollView/EditBox/Mask/Slider/ProgressBar/Label/RichText, event binding | E10/4 | Responsive UI on multiple aspect ratios; input/focus/scroll tests; no invalid callbacks |
| 11.3 | UI localization/accessibility: string tables, font fallback, RTL where supported, scalable text/focus navigation, multi-device preview | E10/E7 | Locale switch + fallback, long-text layout and touch/keyboard navigation verified |
| 12.1 | Full animation clip editor: dope sheet, curve tangent modes, keyframe multi-edit, events, sprite frames, record/preview/undo, wrap/loop, clip import | 6/E11 | Curves evaluate same in editor/runtime; no mutation of source outside recording commands |
| 12.2 | Animator graph: state machine, transitions/conditions/parameters, layers/blend trees, masks, state preview and debugger | E11 | Graph reproduces transitions and blend with runtime tests; invalid edges diagnostic |
| 12.3 | Timeline/cutscene and camera tools: tracks, signals, audio/camera clips, virtual camera/follow, procedural/skeletal/Spine inspector, IK/retarget audit | E11/E9 | Deterministic scrub and playback; no unsupported retarget claim |
| 13.1 | Material/effect inspector, shader compiler diagnostics, shader variants, material preview, render pipeline/quality settings | 10/E9 | Material preview matches actual render; invalid shader keeps last valid output |
| 13.2 | Lighting authoring: lights/shadows, probes/lightmaps, sky/fog/post effects, scene environment, bake job integration where supported | E9/10 | Reference scene screenshots and lightmap persistence; supported tiers explicit |
| 13.3 | Particle editor: emitter/shape/rate/lifetime, color/size curves, simulation preview, GPU/CPU capability, trails | E12/6 | Same seeded test scene across preview/runtime within tolerance |
| 13.4 | Terrain tools: height/paint/texture, terrain assets, foliage/LOD optional; mesh/level prototyping and graph-based shader/VFX editor after spike | E12/E9 | Terrain save/load and rendering; graph compiler uses engine effect API; experimental until validated |
| 14.1 | Physics authoring: 2D/3D collider handles, rigidbody/joints, layers/matrix, materials, trigger/debug draw, simulation preview | E13/10/11 | Known collision/trigger/joint cases; consistent unit/fixed timestep, one gesture undo |
| 14.2 | Input/audio: action mapping/rebind profiles, touch/gamepad, audio source/listener/mixer groups, preview/waveform, attenuation, device settings | E13 | Real target input and audio; imported clip and volume/pause tests |
| 14.3 | Gameplay tools: navigation bake/agent/path debug (module audit), tween/sequence editor, object pool/event diagnostics, scriptable configuration, network session debug optional | E8/E13/E15 | Verified nav/AI path and runtime tools only where implemented; no default online services |
| 15.1 | Runtime inspector: scene tree, live properties, pause/step, play/edit isolation, apply explicit runtime changes, hot reload with restart fallback | 4/E3/E14 | Stop restores edit scene; changes explicit, runtime telemetry safe |
| 15.2 | Profiler: CPU timeline, frame timing, FPS, draw calls/batches, GPU counters if available, memory/asset lifetime, leak diagnostics, capture export | E14 | Compare against instrumented fixture; bounded capture overhead, missing counters labeled |
| 15.3 | Debugger: frame/resource inspector, render pass list, script source maps/stack trace, physics/nav visualization, remote device connection | E9/E13/E14 | Runtime capture + source location verified; authenticated or loopback-only preview bridge |
| 16.1 | Extension SDK: versioned manifest, custom panels/drawers/importers/build hooks, command/menu contributions, permissions and compatibility checks | 7/E8 | Sample extension installs/uninstalls, no direct scene mutation; API compatibility tests |
| 16.2 | Trusted execution: WASM capability sandbox or explicitly trusted native plugin spike; lifecycle, crash isolation, package/extension updates; visual scripting graph optional | 7.2/E15 | Untrusted extension cannot arbitrary filesystem/process/network; no hidden runtime Node |
| 17.1 | Project validation: batch/headless import/build/test, CLI profiles, CI matrix, regression scenes and deterministic artifact reports | 8/E6/E14 | CLI and UI same outputs/diagnostics; failure exit code and previous build retained |
| 17.2 | Team workflow: human-readable deterministic source, merge/conflict diagnostics, asset GUID tracking, Git status/diff, safe migration/backup, project templates | 5/9 | Two independent edits merge or explicit conflict; no automatic git push |
| 17.3 | Production quality: tutorials/samples, migration from compatible Cocos projects (native scene/prefab import adapter, no Unity binary import), crash/recovery/large-project benchmarks | 3/5/8/E8 | Reference projects open, edit, preview, package on declared targets; regression budgets measured |

## Editor and Engine coordination

Engine companion roadmap: https://github.com/PhuNope/cc-engine-custom/blob/main/docs/ENGINE_CAPABILITY_ROADMAP.md . Engine E7 assets ↔ editor 5; E8 scene/script/data ↔ 9/16; E9 render/3D ↔ 10/13; E10 2D/UI ↔ 11; E11 animation ↔ 6/12; E12 VFX/terrain ↔ 13; E13 simulation/input/audio ↔ 14; E14 diagnostics ↔ 15/17; E15 optional gameplay/services ↔ 14/16. M1-M6 and platform matrix remain in MODULE_AND_PLATFORM_BUILD_PLAN.md. Existing Cocos API first; improvements additive and target capability-driven.

## Definition of Done / boundaries

Per task: implementation + automated tests + real runtime/UI smoke when relevant + docs/handoff + supported target evidence. Track Planned, Implemented, Accepted, Blocked separately; no percentage masquerading as acceptance. Performance thresholds measured against a pinned reference machine/scene before setting budgets. Keep source format migration versioned, backward-readable or explicit backup/migration. Only use official APIs/licensed dependencies; no proprietary Unity source, editor assets, Unity C# compatibility, binary .ccc reverse engineering, universal target promise, mandatory cloud/login or second ECS. Optional multiplayer/AI/XR are modular after feasibility/SDK/license review. Game build Release is not a GitHub tool release. No tag until owner approval.

## URP-inspired rendering refinement
[RENDERING_TOOLS_ROADMAP.md](RENDERING_TOOLS_ROADMAP.md) adds 13.5–13.10, 11.4, 15.4 paired with Engine R0–R11: graphics/quality profiles, pass features, lighting/camera, volume/post, 2D lights, Shader Graph -> Cocos Effect, advanced paths and frame/graph debugger. G1 baseline after real preview/minimum asset import, G2 2D lights, G3 advanced paths. No second renderer.

## SerializeReference / SerializeRecord (planned)
See [SERIALIZATION_ROADMAP.md](SERIALIZATION_ROADMAP.md): Phase 9.6 / Engine E8.2-S (S0–S7). Managed reference identity/polymorphism/cycles, typed Record keys and values, Inspector, prefab override, native export and runtime acceptance. Existing by-value serialization stays compatible. G0/E2/M2 remains priority; contract/schema work can proceed independently. No implementation yet.


## Custom shader / programmable UI rendering refinement
[RENDERING_TOOLS_ROADMAP.md](RENDERING_TOOLS_ROADMAP.md) adds 13.11–13.13, 11.5–11.6, 15.5, 5.7/8.3 paired Engine R12–R20. ScriptableObject pipeline/feature assets, custom Cocos Effect, Shader Graph, UIEffect presets/modifiers, CompositeUIRenderer post-bake effects. Planned only; M5/E3/E7 and R0 real render gate first.


## Rendering V2 and Light 2D (2026-12-05)
[LIGHT_2D_AND_RENDERING_V2_ROADMAP.md](LIGHT_2D_AND_RENDERING_V2_ROADMAP.md) controls new Editor 13.14–13.15, 11.7–11.12, 5.8, 15.6, 8.4 paired engine V0–V5/L0–L10 (R7/E10.1 refinement). Owner permits high-level engine renderer rebuild after ADR/real baseline; no duplicate Rust game renderer. Keep legacy projects and explicit migration/rollback. ScriptableObject Renderer2D settings, Light2D/ShadowCaster2D inspector and gizmos, normal/mask/emission import, tilemaps, pixel-perfect, Shader Graph and real lighting debugger. M5/E3/E7/R0 first; V1/R12a/R13a then L0/L1 + 13.14/11.7 vertical slice. No implementation or GPU/UI acceptance in this planning session.


## Runtime systems and content delivery refinement — 2026-12-05
[RUNTIME_SYSTEMS_AND_CONTENT_DELIVERY_ROADMAP.md](RUNTIME_SYSTEMS_AND_CONTENT_DELIVERY_ROADMAP.md) adds PS/TX/IN/CP paired work: Unity-style Particle modules and UI particle output, TextMeshPro replacing game Label/RichText, Input Actions/PlayerInput/UI, Content Groups/address/labels/external packages and signed content + permitted gameplay patch pipeline. CP5 replaces single ESM artifact limitation with package/chunk graph and registry/ABI contracts; restart activation default, live module swap opt-in later. Explicit target policy, no legacy runtime, no auto deploy/release. Planned; real M5/E3/E7/N2 gates before acceptance. Engine plan commit f720a9fdb99e26ea92dda38782f0715508023f6e.


## Feature Clipping / Web-Mobile-PC target refinement — 2026-12-05
[FEATURE_CLIPPING_AND_PLATFORM_ROADMAP.md](FEATURE_CLIPPING_AND_PLATFORM_ROADMAP.md) pairs FC0–FC8 with Editor 8.10–8.13-FC/5.11-FC/15.9-FC. Engine de4cf43 implements planning-only FC0a feature catalog and dependency resolver, 5/5 local tests passed (exact remote blobs verified); no physical clipping yet. Engine-owned catalog, discovered roots and preserve declarations for serialization/reflection/DLC, explicit target/backend/ABI/policy and actual device gates, measured size reports. M5/E3/E7 real runtime critical path; no legacy fallback, unsupported/untested target errors, no automatic release/deploy. Editor plan only.


## Serialized Events V2 — ExtEvents-inspired replacement (2026-12-11)
Owner requests a first-class replacement of authored Cocos event handlers in Engine and Editor. [SERIALIZED_EVENTS_V2_ROADMAP.md](SERIALIZED_EVENTS_V2_ROADMAP.md) defines EV0–EV9: typed event core, persistent/dynamic bindings, generated method identity and converters, native serialization, Inspector picker, built-in migration, clipping/bundles, offline conversion and removal of old authored EventHandler/cc.ClickEvent runtime after parity. Preserve Node/input/internal event dispatch semantics. Shared source remains Editor cocos-shared/engine-features, synchronized to Engine. Independent track; current physics gate still active. No event runtime code or deletion in this commit.
