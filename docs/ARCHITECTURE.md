# Architecture

AB1: checked v2 same-store bundle metadata with explicit v1 hash backup, stable UUID address/labels/collector, saved three-mode archive profiles and Engine-owned source-only planner. Explicit address roots retained by FC1/FC4; no .data writer/load switch. See docs/AB1_ADDRESSABLE_GROUPS_PLANNER.md. AB2 physical writer next.


AB0–AB8 planned: Addressables-style content build, YooAsset source review and independent logical bundle -> physical .data grouping (per-bundle default after qualification, all, custom). See docs/ADDRESSABLE_DATA_BUNDLES_ROADMAP.md. Reuse CP/FC/GD15/AssetManager; no loose-file fallback or actual build switch until real archive/load gates. Windows Editor only; no auto publish/release.


FC8: explicit local clipped WebGL2 Release packaging uses exact GD15 receipt, trusted Engine policy/SDK matrix and verified staged copy/readback with rollback; separate candidate from device certification, no deploy or auto release. Offline Ed25519 signer pin via Engine CLI. See docs/FC8_PRODUCTION_PACKAGING_GUIDE.md.


FC3: explicit saved GD15 WebGL2 export intent invokes selected ccbuild ESM, checked source-derived declaration facade, strict consumer oracle and sealed receipt. Shared Builtin CRP host roots retained; all FC1 findings and unsupported mappings block. Reverify exact snapshot before publication, never normal Build/Preview fallback. See docs/FC3_PHYSICAL_WEB_BUILD_GUIDE.md.

FC2 domain/feature_profiles holds versioned Engine catalog and planning receipt, checks profile and cache key/fingerprint; application host port and infrastructure atomic profile file/trusted Node entry. Presentation Feature Build Profiles binds explicit drafts and reason tree, while BuildOptions.feature_profile_snapshot always rejects advisory intent before output. FC1 conservative discovery retained; no duplicate Rust closure policy. See FC2_FEATURE_BUILD_PROFILES_GUIDE.md.

Full FC1 extends the same Engine catalog/FC1b read-only capture, TypeScript Program/TypeChecker reads only captured files plus hashed compiler libraries, independently verifies conditional package runtime exports, maps registered class/derived/interface/converter roots to source modules. Editor validates v2 provenance chains and candidate plan without build authority; old v1 remains readable. See FC1_FULL_PROJECT_DISCOVERY_GUIDE.md.

FC1b: Engine scripts/feature-clipping owns catalog and project demand map; pinned TypeScript AST consumes detached hashed source bytes. Editor domain/feature_discovery validates bounded compact report/fingerprint; application host port routes trusted Node child; Project Health asynchronously presents read-only evidence and copy/Locate. No project-selected executable, compiler or runtime invocation. See FC1B_PROJECT_FEATURE_DISCOVERY_GUIDE.md.

EV9: the shared use of SerializableEvent.ts keeps exactly one runtime. Configure derives immutable ordered argument readers; subscriptions cache the next-dispatch snapshot until mutation. The bounded opt-in capture exports stable IDs only, aggregated clone rows and inclusive timings. Rust domain/signals/event_profile validates untrusted detached snapshots; presentation/panels/game_debug renders them without scene writes. See EV9_EVENT_PROFILING_GUIDE.md.

## 2026-12-31 · GD19 · Production readiness (Windows-first)

New follow-on requested after GD18; read-only [Production Readiness](GD19_PRODUCTION_READINESS_PLAN.md) panel audits project, validates GD15 saved export source/settings and exact artifact inventory, distinguishes missing/invalid/stale/unanchored/session-matched. No automatic build, release, or device pass claims. Native Windows qualification pending.


## 2026-12-31 · GD18 · Advanced authoring

Native mesh GridMap XZ paint/erase/rotate, bounded terrain and slope-connected triangle routes, Catmull–Rom ribbon, exact mesh weld, directional vertex lighting and local ray probe, reviewable planar static IK with one Undo. New exclusive .mesh publication, then explicit typed root MeshRenderer placement, existing real V2 Scene3D. Tile terrain / Graph / Particle links reuse existing panels. Recast, native UV lightmaps/GI/culling, skinned or runtime IK, glTF conversion and GPU VFX remain gated. [Plan](GD18_ADVANCED_TOOLS_PLAN.md). Windows native qualification pending.


## 2026-12-30 · GD9 · Script Editor

GD9 integrated Script Editor: exact asset UUID/URL tabs with unsaved buffers, conflict-checked Save/reload/close, quit guard, gutter and TS-like highlighting, go-to-line, outline/diagnostics, literal replace and pinned TypeScript completion/hover/definitions/references/rename; detached checked draft transaction, undo, explicit save, no automatic npm or code evaluation. Real standalone TS source-map debugger (owned Node Inspector worker, breakpoint/step/continue/locals) only; Cocos game component debugging awaits module runtime/source-map activation. Generated Cocos declarations read-only. Windows actual UI/adapter and packaging gates pending. Next GD10 Animation. [Plan](GD9_COMPLETE_SCRIPT_EDITOR_PLAN.md)


## 2026-12-30 · GD8 · Full managed Game Debug

GD7d Windows ZIP 52677016074 artifact 18211170490 / 563 Rust passed, actual placement paired pending at source launch. GD8 one phase: F5 configured stable startup scene, F6 current snapshot, F8 Stop; explicit managed GameDebug host with bounded private request/report and owned lifecycle. True native Pause and exact Director.tick(1/60) step with after-render PNG; paused report heartbeat and release/discard input. Remote hierarchy+component read-only default, opt-in paused typed local TRS/active on non-camera-critical nodes, explicit authored diff/checked one Undo batch and conflict validation. Native CPU frame/update/render timings, draw/triangles/instances/GFX memory, optional JS heap/GPU elapsed query, bounded actual command trace, frame breakpoint/errors. No arbitrary script debugging or unsupported GPU statistics; managed static profile still scoped. [Plan](GD8_COMPLETE_GAME_DEBUG_PLAN.md); Windows actual full native gate pending. Next GD9 TypeScript editor and debugger.


## 2026-12-30 · GD7d · Scene 3D gizmos and mesh placement

GD7c.3 Windows 559 Rust, ZIP 52673080513 artifact 18207928410, actual camera/root live/nested live all passed. GD7d editor-only extensible SceneDrawer3d registry, camera frustum, directional light, authored 2D collider and Line/vector-path overlays, Off/Selected/All, independent indexed x-ray selection silhouette, acknowledged-pose projection/depth clip. Empty camera-only scene supported. Mesh asset drop on actual surface or XZ plane, optional snap, explicit opaque Material, raw indexed ghost, exact source/ACK/lock/budget revalidation, one subtree command; topology restart iff confirmed Stop/Join and post-edit stamp current/panel open, no disk writes before Save. Existing transform live protocol unchanged. [Plan](GD7D_SCENE_GIZMOS_PLAN.md); Windows native empty/drop/restart qualification pending. Next GD8 Game View pause/step/remote Inspector/profiler.


## 2026-12-30 · GD7c.3 · Hierarchical Scene 3D mesh

GD7c.2 Windows ZIP 52671230112 artifact 18209005169 / 555 Rust passed; paired 52671324883 failed old Perspective Stop/Join Cleanup after successful initial and pose-2 pixel picks (236/236 and 255/255); live root step was not reached. Separate exact Windows root-live and nested-live steps now run independently of legacy Camera cleanup, retaining exact Stop/Join assertions. GD7c.3 adds canonical meshV3 child paths for nested owners with table/native backlinks, shared asset inventory, stage and binding ordinal Scene-only TRS, old V1/V2 unchanged. Full parent affine indexed world picking/marquee/fit; world Move inverse parent, Local Rotate/Scale native TRS, World Rotate uniform proper parent only, World Scale aligned orthogonal axes only, shear rejected. Descendants recomputed on admitted edit and ACK rebase. Identity scene root, bounded 16-level parent, static subset. [Plan](GD7C3_HIERARCHY_PLAN.md); Windows qualification pending. Next GD7d extensible component gizmos/outlines/drag-drop.


## 2026-12-30 · GD7c.2 · Live Scene transform and marquee

GD7c.1 qualified 552 Rust, 1092/1092 actual pixel picks, Windows ZIP 52663248066 artifact 18203493905, G0/V2/paired passed. GD7c.2 adds typed native absolute root-mesh TRS / verified child binding, shared state revision (24-byte Scene header unchanged, Game 16-byte unchanged), same-session preview, coalesced samples, cancel restores original; one authored history command only after exact native frame ACK, guarded rebase only that change, Save explicit; Undo/unrelated edits stop stale capture. Marquee selection clips actual triangle projections; Ctrl additive, root constraints remain. [Plan](GD7C2_LIVE_TRANSFORM_PLAN.md); Windows tests pending. GD7c.3 nested mesh binding and hierarchy-space transforms (not this root protocol).


## 2026-12-30 · GD7c.1 · Static mesh picking and transform draft

GD7b qualified: 547 Rust, Windows G0 and exact paired render/Stop passed (rerun); Linux Engine legacy frustum wheel still separate. GD7c.1 complete-source scope: frame-aligned triangle depth picking on full native scene-only surface, pending pose/letterbox blocked, Ctrl selection, indexed root geometry, XYZ Move/Rotate/Scale in local/world, snap, detached wireframe drag, one authored command on release and normal stale Stop/Join; no runtime writeback; restart to refresh. World shear-producing scale and nested roots unsupported. [Plan](GD7C1_SCENE_PICKING_PLAN.md). GD7c.2: actual live mesh pose IPC, hierarchy and marquee. Windows qualification pending.


## 2026-12-29 · GD7b · Live Scene 3D camera navigation

Orbit (Alt+LMB), pan (MMB), fly-look / WASD QE (RMB, Shift speed), scroll zoom, six axis views, live projection toggle preserving center-plane scale, frame selected authored mesh bounds (F), Frame All and Reset. Separate editor-only absolute bounded numeric pose command, monotonic revision, coalesces latest in one existing private input slot, scene-only host flags/validation; Game key/mouse/Pilot remains original. Verified generated camera path/name in Engine, set native position/euler/projection/clip and wait after actual render, validate applied properties. Scene stream 24-byte header session/Director/applied pose rev, Game unchanged 16-byte; strict monotonic parse, displayed acknowledgement / requested revision; no same-session rebuild or authored mutation. Source visibility/history/document/graph stale invalidation remains. Tests math, input coalescing/replay/cross-mode, header monotonicity and paired existing actual Scene 3D gate extended with two poses, changed pixels, painted panel, same runtime session and clean Stop/Join. Node 38 tests and static scene format passed; Windows Rust and live navigation runtime gate pending. GD7a ZIP 52507562127 artifact 18137778854 passed 541 Rust tests, paired ongoing at launch; GD6d repaired paired passed. [GD7b plan](GD7B_SCENE_NAVIGATION_PLAN.md). Next GD7c XYZ move/rotate/scale, local/world snapping and actual picking, not part of this navigation phase.


## 2026-12-29 · GD7a · Actual Scene 3D snapshot session

Panel > Scene 3D starts Perspective or Orthographic through existing authenticated Camera V2 Engine/Chromium stream and Windows Job owner, exclusive runtime reservation but separate purpose, frame and texture from Game View, no game input/Pilot. Detached authored snapshot, generated angled Editor camera fit to referenced mesh vertex conservative bounds, fixed reference viewport 1280×720. Preserve authored node identities, transform, scene URL, original camera, selection/history/disk; editor-visible active root static meshes only (max 64 owners/16 mesh assets, source <=1024 nodes/4 MiB), strip other components and prefab links in snapshot, normalize unlit profile layer/shadow; report omitted components; reject nested/duplicate mesh or incompatible material. No game scripts, physics, 3D live editing/picking, disk staging per pointer or runtime viewport override. Source document/history/graph/visibility change hides old frame and stops, panel close stops, shared close/cleanup quarantine preserved. Separate test-only host flag --editor-camera-ci for read-only scene capture while existing Game --editor-input-ci remains unchanged. Actual paired Windows gate tests both projection types with mesh pixels including off-game-camera owner, separate panel/no Game frame, explicit Stop and stale edit Stop/Join, owned cleanup. 32 local Node tests and static scene format passed; Windows Rust and real perspective/ortho gate pending, no runtime acceptance claim. GD6d UI drag test repair dfdfdf5980d6262b20215adb298cb829b10986c2 Windows ZIP 52505959509 artifact 18138861698 passed 538 Rust tests including three prefab drops and new helpers; GD6c corrected paired 52502793886 passed. [GD7a plan](GD7A_SCENE_3D_PLAN.md). Next GD7b camera orbit/pan/fly, F and axis views; live camera commands without per-drag rebuild.


## 2026-12-29 · GD6d · Camera 2D and Sprite helpers

Scene View Camera 2D menu: rotated orthographic reference frame, reference resolution presets/custom aspect, 90% safe frame and thirds overlay, editor-only Frame Camera, Fit selected actual anchored UITransform rectangles / parent Canvas in camera axes with margin, reference pixel density and optional world pixel grid snap. Native orthoHeight is half vertical extent, scale magnitude not camera extent; reject unsupported nonplanar/mirrored/sheared/singular camera, fit to its own descendants and invalid coordinates. Explicit checked history Batch preserves Z/rotation. Sprite menu: actual full PNG/JPEG texture dimensions (bounded unique runtime texture UUID), Native Size / preserve width or height and ratio, CUSTOM sizeMode, leaf Center Pivot keeps geometry with local TRS compensation even reflected, leaf Flip X/Y via scale and world pixel grid snap; anchor and dimensions overlays. Ordinary built-in properties/native exporter, no new renderer or runtime viewport override; camera/sprite helper-specific actual Game View pixels not yet qualified. Pure geometry, checked history, native structural export and actual egui Frame Camera menu tests added. GD6c fixture repair 14bff09220bf88bb96163095805577c2146d8ca3 Windows ZIP 52502719380 artifact 18136753353 passed 530 workspace Rust tests; GD6b corrected paired 52499830470 passed. GD6d 30 Node tests/static scene format passed; Windows Rust/ZIP pending. [GD6d plan](GD6D_CAMERA_SPRITE_PLAN.md). Next GD7a real 3D Scene View session on existing V2 bridge with separate Editor camera.


## 2026-12-29 · GD6c · Orthogonal TileSet / TileMap authoring

Panel > TileSet / TileMap: reusable versioned editor-only assets in assets/Editor; stable texture/tileset UUID, actual PNG/JPEG atlas crop via margin/spacing and row-major IDs. Grid max 128×128, max 8 layers/18,000 total cells (checked 512 KiB text bound). Layer add/remove/reorder/rename/visibility/lock; Brush, Erase, contiguous Fill, rectangular Pattern stamp, N/E/S/W terrain rules (up to 8 terrain groups) with adjacency retiling and atomic rejection of missing variants. Logical-pixel hit testing, zoom, fast drag rasterization, detached map preview, one checked asset history write on release; Escape/lost focus/pointer/stale stage/history/asset/texture reject, exact Undo/Redo. TileSet changes check all bounded saved dependent maps. Real texture authoring preview only; editor-only folder excluded from build; misplaced authoring file rejected. Engine upstream TiledMap exists but V2 native scene/runtime mapping and TMX export remain unqualified, no synthetic Game View. GD6b compile repair 65a2e87b8f03bb6265fb125ed820f19fd2de0eb1 (egui ModifiersChanged event) Windows ZIP 52499748646 passed 522 Rust tests; G0/paired in progress. GD6c local 30 Node tests and static scene format passed; Windows Rust/ZIP qualification pending. [GD6c plan](GD6C_TILE_AUTHORING_PLAN.md). Next GD6d 2D camera and sprite helpers.


## 2026-12-29 · GD6b · Polygon, Line and Path authoring

Scene View Edit Shape uses explicit typed Vec2/Vec3 array properties on a single selected component, supports open/closed custom paths, PolygonCollider2D points with offset and Line positions with world-space option. Two native schemas are clearly authoring-only; current V2 exporter still rejects them (no fabricated runtime rendering/collision). Drag previews detached, release one checked history step; Ctrl/grid snap, Shift-click edge insertion with interpolated Z, Shift-click empty to append open paths, Initialize empty, Remove point. Finite bounded geometry with concave polygons allowed, duplicate/degenerate/self-intersecting closed shapes rejected, Z retained, local affine and prefab root projection; stale schema/scene/selection/epoch/revision/view/readonly protection. Existing scalar collision handles guard scene/epoch/revision. Custom script array native mapping roundtrip test and unsupported builtin regression added. GD6a Windows ZIP 52494956861 passed 514 workspace Rust tests and G0; paired 52495088110 Cold Reopen failed, later saved-layout checks passed so far, not fully green. GD5d paired 52493124837 passed. New 29 Node tests and static scene contract passed; Windows Rust/ZIP pending. [GD6b plan](GD6B_SHAPE_EDIT_PLAN.md). Next GD6c TileSet/TileMap authoring, actual runtime capability separately qualified.


## 2026-12-29 · GD6a · 2D authoring rulers, guides, snapping and detached transform

Scene View session-local rulers and stable vertical/horizontal guides parked with document/prefab editor state, ruler pull / Alt-drag / explicit remove. Configurable grid, vertex, segment edge, guide and smart min/center/max bounds snapping with fixed source world geometry, axis-constrained segment intersections, zoom-correct logical point radius and drawn snap indicators; Ctrl/V shortcuts retained. Aggregate selection bounds/dimensions/pivot. Actual rotated quad hit test; rectangular resize holds opposite corner with arbitrary anchor, rotated/reflected transforms and same snapped size/position. Transform previews render the detached graph through existing drawers, no scene write until release; one history Batch, cancel/stale/locked/singular/no-op rejected. Windows-only Editor. No Engine wire change. GD5d Windows ZIP 52493031875 passed 507 workspace Rust tests, G0/paired pending at start. GD6a Windows qualification pending. [GD6a plan](GD6A_SCENE_VIEW_PLAN.md). Next GD6b polygon/line/path and collision handles.


## 2026-12-29 · GD5d · Authored schema diagnostics and safe migration

On-demand Inspector report for single/common selected components and ScriptableObject. Missing schema/fields, unknown fields, exact typed mismatch and nested record/array diagnostics, reference and curve/gradient validity. Explicit checked row repairs only: lossless numeric conversions, known enum ids and strictly validated explicit scalar defaults for absent fields. Preserve explicit Null, unknown and protected fields, unsupported values and raw asset envelope; no guessed rename/clamp/delete. Preview/Cancel inert, recapture exact stage/selection/history/schema/targets and raw asset before one Batch or checked text history. Ordinary ScriptableObject Inspector edits reject external changes and retain unrelated raw fields. Windows ZIP/G0 and paired runtime pending; no runtime wire change. [GD5d plan](GD5D_SCHEMA_MIGRATION_PLAN.md). Next GD6a 2D selection overlay, rulers/guides and snapping.

GD5c exact corrected Windows ZIP 52489982015 passed 503 workspace Rust tests; all paired runtime steps passed 52490071288.


## 2026-12-29 · GD5c · Complex Inspector drafts and curve/gradient drawers

Detached array/record draft for single/multi Component and ScriptableObject, explicit Apply/Cancel with stale stage/selection/history/raw-source validation, mixed replacement consent, recursive typed changed-value checks and opaque record preservation. Typed Add/Duplicate/Remove/Reorder and nested drawer dispatch, record visibility/readonly, exact RGBA8 and editable HEX. Named curve/gradient drawers reuse existing Vec2 array and typed stop record Value wire format with normalized strictly ordered positions and linear preview. No new runtime curve serializer/evaluation. Fixed GD5b compile error in missing UUID branch. Windows ZIP/G0 and paired runtime pending. [GD5c plan](GD5C_COMPLEX_INSPECTOR_PLAN.md). Next GD5d schema errors and migrations.

## 2026-12-29 · GD5b · Typed resource reference management

Inspector Resource… window for Component fields (single/multi), ScriptableObject and Camera Renderer. Type/name/path/UUID picker, explicit repair/clear, unique current identity re-scan, stale selection/stage/history/source checks. Create Data, Material from a unique project native Effect, Renderer from inline Camera stack; Duplicate supported self-contained authored resources and Make Unique for one target, exclusive new stable ID, Undo rebinds but retains explicit new files. Ordinary drawer also rejects invalid/ambiguous/editor-only/stale assignments. No deep dependency copy or prefab/glTF clone. GD5a first Windows ZIP failed on a folding animation timing assertion; deterministic settled-state test retained in GD5b. Initial GD5b ZIP failed E0308 in ResourceDialog missing UUID branch; corrected in GD5c. [GD5b plan](GD5B_RESOURCE_PICKER_PLAN.md). Next GD5c nested arrays/records and drawers.

## 2026-12-29 · GD5a · Inspector search, fold, reset, mixed selection

Inspector property filter matches name/label/component/group/header/tooltip; Expand/Collapse All; filtered single and multi common type+occurrence schema view with explicit Mixed/Use First, per-property Reset Default separate from prefab revert, visibility intersection, typed validation, partial vector axes, stale/locked/busy guard and one atomic Batch. Explicit continuous Inspector gesture merges until release/save; preserve authored absence vs explicit Null on Undo. Normal single custom inspectors retained; nested arrays/objects read-only in schema view until GD5c. ScriptableObject search and scalar reset. Initial Windows ZIP 52483874189 failed one egui fold assertion during collapse animation; corrected test settles animation in GD5b. [GD5a plan](GD5A_INSPECTOR_PLAN.md). Next GD5b typed resource picker.

## 2026-12-29 · GD4e · Asset bundle definitions and dependency reports

Assets > Bundles: explicit versioned bundle metadata under settings, stable folder UUID, implicit main, no overlapping roots or declared cycles, editable dependency declarations and checked atomic Save. Saved-file typed graph reuses GD4b traversal, native material Effect and glTF local URI, animation external native refs marked unresolved. Source-byte sizes, direct asset and bundle edges, transitive declared access/asset closure, missing/ambiguous/truncated refs, editor-only leakage, observed cycles and skipped-file visibility. Audit Draft, Locate, Copy JSON and exclusive Windows export outside assets. This is authoring/planning metadata: no runtime bundle packing, script analysis, unsaved edits, or safe-delete claim (GD15b shipping). Windows ZIP and 490 Rust tests passed (52482416665); G0/paired status verified separately. [GD4e plan](GD4E_BUNDLE_REPORT_PLAN.md). Next GD5 per roadmap.

## 2026-12-29 · GD4d · Multi-format source/subasset preview

Import Queue v2 catalogs deterministic local subasset slots from stable source UUID: PNG/JPEG dimensions + texture/SpriteFrame descriptors, PCM16 WAV waveform/duration, TTF/OTF SFNT metrics, native indexed mesh XY wireframe, material pass color swatches with native Effect and texture dependency fingerprints, glTF/GLB structural catalog and safe project-relative URI dependencies, native AnimationClip header/track metadata without external native refs. Inspect each imported source and derived slot UUID. Atomic validated cache, source unchanged; preview descriptors are not runtime resources, no remote/data URI, MP3/Ogg/FBX/FNT, glTF mesh conversion or animation playback. Windows ZIP (483 Rust tests) and G0 passed (52480689182/52480689125); paired gate separately verified. [GD4d plan](GD4D_ASSET_PREVIEW_PLAN.md). Next GD4e dependency/bundle reports.

## 2026-12-29 · GD4c · Versioned import worker and artifact cache

Assets > Import Queue imports selected/all supported PNG/JPEG and .renderer via a bounded off-UI worker. Small/Standard/Large thumbnail presets, Import Changed, force Reimport, cooperative Cancel, per-source status and actual thumbnail. Cache v1 under temp, one atomic digest-verified record keyed by stable UUID and source/settings/sorted direct dependency content fingerprints. Rechecks current sources before publication; error/cancel leaves previous record; never modifies source or runtime input. Other formats, transitive dependency import policy and runtime subassets are GD4d/e. Windows ZIP, 478 Rust tests, G0 and all actual paired runtime gates passed (52476968886/52476968919; Engine 52477047634). [GD4c plan](GD4C_IMPORT_QUEUE_PLAN.md).

## 2026-12-29 · GD4b · FileSystem navigation and owners

Assets All/Favorites/Recent, user/project-scoped pins, stable UUID resolution after migration, path/name/type/UUID search, exact Quick Open confirmation, explicit saved-file direct typed dependency audit with incomplete-result diagnostics and Locate. Scene, prefab/variant, ScriptableObject, renderer and supported material, Effect native metadata included. No inferred strings, script analysis, transitive graph, unsaved document edits, or reimport. Windows ZIP and 471 Rust tests passed (52475254116); G0/paired status checked separately. [GD4b plan](GD4B_FILESYSTEM_PLAN.md). Next GD4c import queue.

## 2026-12-29 · GD4a · Stable Asset UUID and metadata

Project-local versioned settings/asset-identities.json; read-only scans, explicit migration preserving legacy IDs, registered creation, external missing/untracked fail-closed, explicit reattach/retire and duplicate survivor repair, stable descendants across rename/move and opaque Cocos .meta transfer. Runtime asset lookup, native prefab catalog and build URL map honor stable IDs; existing scene-node UUIDs and Cocos Effect native UUIDs unchanged. File > Asset Identity or Assets IDs toolbar. Windows ZIP/G0 and actual migrated-and-moved mesh saved/reopened Chromium gate passed (Editor runs 52458384210/52458384189, Engine 52458523169); all previous seven and GD3d actual signals passed. Next GD4b filesystem favorites/recent/search/dependency owners. [GD4a plan](GD4A_ASSET_IDENTITY_PLAN.md).

## 2026-12-29 · GD3d · Signals-style typed Button Click

Node > Signals / Inspector opens a detached exact Button draft with ordered stable listener IDs, enabled state, same-stage class-qualified unique targets, five explicit built-in methods and typed constant arguments. Apply is one Undo, stale/locked/runtime edits rejected. Native export emits direct component refs and Engine Button dispatches explicit adapters (not reflection or legacy ClickEvent). Disabled unresolved refs remain inert. No custom/static/dynamic tuple methods, arbitrary script discovery, or legacy removal; separate EV0–EV9 roadmap retained. Windows ZIP/G0 and actual Chromium prefab dispatch gate pending; GD3c corrected ZIP 452 tests and G0 passed. [GD3d plan](GD3D_SIGNALS_PLAN.md).

GD3c: HierarchyEditPlan uses scratch identity wrapper + ReparentForest for Group/Ungroup. Reusable Content projection routes exact asset UUID/URL/activation; context/reusable_content.rs bounded DFS over canonical prefab URLs, base/nested edges and prospective source override. Scene Copy uses GD3b forest remapper with source root as detached identity wrapper. Prefab typed refs map across file/instance identity spaces, variant additions reserve IDs globally, preserve nested links; resolve validation and variant representability checks prevent silent structure loss. Isolated variant stage lists current diff against immediate resolved base; ReplacePrefabDraft checks graph and retains high-water allocator, Undo independent of disk, Save retains checked source publication. No runtime registry/format changes.

GD3b: application/hierarchy_edit.rs owns immutable stage/history/editor-state/selection/graph stamp, preview, numbering, name reservations and scratch forest allocation. Node references remap recursively across all roots of one copy group; preserve existing same-stage externals, null missing, detach incomplete prefab links. Context duplicate/paste and Hierarchy DnD use same planner; ReparentForest command atomically checks all affected sibling/parent relationships and restores exact ordering on Undo. Only local transforms stay constant. HierarchyBatchPanel holds disposable preview and uses existing message/registry, resets on stage switch/close. Prefab instantiation and runtime schema unchanged.

GD3a: application/context/editor_node_state.rs holds the nonserialized authoring flags and selection filter, moved with a parked document/prefab stage; root shell not flaggable, prefab root is. UI messages carry activation epoch, view-state revisions cancel local gestures. Command::check_editor_lock checks known explicit edit footprint and recursively checks batches pre-execution. No runtime snapshot or scene schema flags; authored history Undo/Redo stays explicit. Shared presentation/panels/node_authoring.rs controls and Hierarchy row controls project the state; authored ScenePanel order excludes hidden/isolated nodes, pick filters locked/component-mismatched nodes, while Game/Build remains full scene.

GD2d: AuthoringStageId distinguishes document from prefab activation (explicit owner scene ID); prefab_edit.rs owns lifecycle and close stamps, context/scene_documents.rs shares stage boundary cleanup and a bounded document reference set. Scene tabs/prefab close modal route explicit messages, EditorApp suppresses interaction while prompting. AssetRepository::write_text_checked uses GD2c staging for actual file replacement, variant base and exact source guard. Scene View draws reference outlines from immutable parked Scene borrows, separate from active draw/pick/transform/runtime paths. Prefab root transforms are explicit to the authoring view; scene-shell root convention unchanged. No nested editor or runtime additive scenes.

GD2c: SceneRepository versioned read/revision/checked-save returns exact content hashes. FsSceneRepository and FsSceneRecoveryStore share atomic_scene_file (unique same-directory staging, sync + rename/hardlink). SceneDocuments retains per-doc TrackedSceneFile and RecoverySession; disk.rs owns compare/reload preflight, recovery.rs owns dirty snapshot lifetimes. Scene Safety is presentation only, routed edits. Recovery data outside assets and restore new untitled, not original.

GD2b: SceneDocuments owns pending close token and document stamp; application performs direct targeted writes, no document swaps on Save All. SceneRepository::save_new exclusive port, FsSceneRepository publishes complete temp file via hardlink (refuses existing target). presentation/scene_tabs.rs is only projection and modal; EditorApp pauses workbench/shortcuts during decision, quit joins existing lifecycle. Open routes preserve previous graph. Recently closed stores URLs only. GD2c retains named conflict detection/recovery scope.

GD2a.1: application/context/scene_documents.rs owns parked graphs and histories using session IDs, active graph remains EditorContext façade. Activate moves both scene/history and selection as one transaction, no file writes; CameraView persisted in memory per document. Workbench clears scene-dependent transient panel instances on activation epoch; prefab stage keeps prior view; palette stamps include epoch. Cross-document clipboard remap deferred; guard dirty shutdown.

GD1c.2: EditorProfile owns the relative UI scale setting; EditorApp applies egui zoom factor on the composition root (native DPI supplied by eframe), disables conflicting built-in zoom keys. Workbench uses UiRequest::CycleDockFocus for existing registered dock tabs; PaletteWindow consumes page navigation and sizes result scroll from logical content rect. Existing preference/keymap stores; no project or runtime changes.

GD1c.1: data/workspaces.json + loader define named layouts. Workbench owns custom DockSnapshot in existing per-user Layout JSON; Scene Focus is a transient render branch over the same scene panel instance, not another document or layout. UiRequest routes workspace/focus actions; no scene history mutation.

GD1b extends application/palette.rs with typed creation records and
document/selection/history stamps; NodeFactory + Batch remain the only
creation path. recent_assets.rs owns bounded MRU identity records, using a
separate SettingsScope::RecentAssets file per canonical project in user
settings, not project data. UI modal routes distinct creation modes.

GD1a: application/palette.rs owns deterministic search records, asset
lookup and document-switch admission. presentation/palette.rs composes
registered menus/Keymap/MessageRouter, hosts transient modal and consumes
navigation keys; requests routed via UiRequest::OpenPalette. No arbitrary
message/path parsing, no dependency from application to egui/extension.

CRP2av extends SelectionLayoutOperation with GroupCenterX/Y absolute
target; the same asset-bound plan computes aggregate indexed bounds and
a uniform translation without mutating the graph until Batch Apply.
No new runtime contract; bounds overlay and stale snapshots reused.

## Planned Godot-inspired authoring boundaries (2026-12-28)

See [GODOT_EDITOR_ROADMAP.md](GODOT_EDITOR_ROADMAP.md). Extend existing
Action/MessageRouter and Workbench; introduce document-owned History/Selection
and stable asset metadata through repository ports, separate authored Scene
View from managed Game View through versioned runtime session adapters.
No dependency reversal or duplicated renderer; no new code in this planning change.

CRP2au qualification-only Camera projection sidecar is associated with
the existing single-slot frame ACK, parsed boundedly in Rust tests only.
WorldToScreen basis and canvas crop transform yield PNG cell boundaries;
no production wire, Camera planner or layout history changes.

CRP2at extends the existing edge packing planner with automatic fixed-span
distribution. The application owns the computed free-space gap and rejects
insufficient span before preview. Test-only material palette oracle checks
actual projected silhouette edges, not non-background pixels.

CRP2as reuses MeshLayoutSources and the selection plan for edge-to-edge
spacing. World-min order with stable NodeId ties, aggregate group anchor,
and indexed extent packing stay in application; ghost/Frame/Apply use
the existing bounds plan. No packet or scene format changes.

CRP2ar separates pure indexed geometry validation/projection (domain) from
asset-bound layout snapshots (application), using the bounded read_mesh_bytes
port and same plain-file resolver as managed runtime. Bounds plans retain
source bytes and revalidate before native Batch. Scene View only paints
authored/proposed XY bounds; no duplicate renderer.

CRP2aq extends the existing selection layout plan with validated pivot gap
and anchor. The same snapshot/selection/Batch and ghost projection remain
authoritative; the widget holds the number and anchor only for the session.

CRP2ap selection layout reuses the application layout owner/snapshot/Batch
contract, adding ordered selection and pivot operations. ScenePanel owns
a disposable selection preview widget (separate from viewer import) and
shares existing read-only XY ghost/frame rendering. No Engine schema changes.

CRP2ao keeps initial scene selection in EditorApp composition; an explicit
canonical scene URL is resolved by the existing asset index and SceneRepository.
The headless --check-scene route uses this same app, not a separate parser.
No Dashboard contract or Engine runtime schema change.

CRP2an adds a test-only readiness/identity barrier inside the Windows Job
qualification fixture, not a production process-manager abstraction.
The Windows Job receives and cleans up its real descendant as before.

[Windows-first Editor delivery](CI_AND_TOOLCHAIN.md) separates native host
packaging from game runtime target support. Package Windows x64 only, with
source-relative host tools and verified build manifest; Engine contracts
remain unchanged.

[CRP2al persisted layout qualification](SHARED_FRUSTUM.md) uses the real
FsSceneRepository through EditorContext. A fresh context, not the live
Apply graph, provides the staged managed Camera snapshot. The detached
receipt/pixel check and the contained EditorApp Game View test are separate.

[CRP2ak layout export](SHARED_FRUSTUM.md) uses the same application schema,
identity and static leaf owner scope as import. The independent export panel
requests a snapshot at the click; infrastructure exclusively creates a new
file. It neither executes a command nor reads the pending ghost.

[CRP2aj Scene View layout preview](SHARED_FRUSTUM.md) shares one pending
LayoutImportPlan in EditorContext; presentation reads it for the XY ghost
overlay and explicit Frame Preview. Workbench clears on panel close;
Application invalidates stale state. No scene edits before Apply.

[CRP2ai file import](SHARED_FRUSTUM.md) keeps native file access in the
infrastructure layout_file adapter. The panel owns explicit chooser/path/
drop input and uses the existing application preflight and Batch command.

[CRP2ah native viewer layout import](SHARED_FRUSTUM.md) is an application
preflight (layout_import.rs), based on stable authored runtime node UUIDs.
Presentation owns paste/preview UI; Apply uses the existing Batch/history.
No file write is done until the user invokes normal scene save.

[CRP2ag layout import](SHARED_FRUSTUM.md) validates the complete exported
JSON v1 in the Engine viewer and records one immutable movement-history
edit. No changes to the Rust scene serializer, native command stack or
build receipt are required. The browser owns the file input.

[CRP2af layout export](SHARED_FRUSTUM.md) is a viewer-only JSON v1
contract. The Engine pairs the immutable movement history snapshot with
the deserialized scene and owner UUIDs. The browser owns the download.
The Rust scene serializer and managed build receipt remain unchanged.


[CRP2ae preview framing preference](SHARED_FRUSTUM.md) belongs to the
Engine viewer. The controller gates automatic scheduling independently
of its explicit frame command and return view. A browser binding reads
and writes sessionStorage with an in-memory fallback. The Rust scene,
movement history and receipt formats do not store the preference.

[CRP2ad preview framing](SHARED_FRUSTUM.md) combines two immutable sets
of world bounds in the Engine viewer. The preview controller debounces
input, captures a single return view and releases it on manual navigation.
The regular orthographic focus calculation handles toolbar clearance and
resize. Cancel restores the camera directly without replaying a preset.
This path adds no Rust scene mutations or movement history entries.

[CRP2ac spacing preview](SHARED_FRUSTUM.md) keeps draft geometry in the
Engine viewer. The solver returns a fixed point on the pre-edit bounds
alongside the proposed immutable layout. A separate SVG layer projects
mesh vertices using the current camera after every draw and on input.
It does not participate in picking, native scene storage or movement
history. Confirmation reuses the same solver and the normal edit path.

[CRP2ab custom spacing](SHARED_FRUSTUM.md) shares the world-bounds
distribution algorithm in the Engine viewer. The form validates the
requested gap and constrains the selected axis. The solver shifts the
start by zero, half or all of the difference between the old and new
spans. One changed layout enters viewer history. Rust scene storage,
native undo history and the managed game receipt are unchanged.

[CRP2aa distribution](SHARED_FRUSTUM.md) uses the selected owners’ world
bounds in the Engine viewer. The original group span sets the available
space. A successful edit sends one layout to movement history. Rejected
and redundant commands preserve the original reference and redo stack.
No native scene data changes.

[CRP2z alignment](SHARED_FRUSTUM.md) computes one target from the original
selection bounds. The Engine viewer resolves each selected owner's edge or
center independently, then commits one immutable layout to the existing
movement history. The Rust scene and native history remain unchanged.

[CRP2y group placement](SHARED_FRUSTUM.md) uses the union of the selected
world bounds. The Engine viewer captures extents relative to each owner
after rendering the static mesh fixture. Projection reads the displayed
layout. Numeric movement resolves the latest requested layout and records
one shared translation. The Rust scene and undo stack remain independent.

[CRP2x world position](SHARED_FRUSTUM.md) reads the latest requested
layout in the Engine viewer. The selected owners are direct scene children
in this fixture. Absolute XY entry changes one immutable position and
preserves depth. Only the displayed values are rounded. Both entry modes
share the existing movement history. Native scene storage is unchanged.

[CRP2w numeric offsets](SHARED_FRUSTUM.md) are viewer-local. The Engine
form validates both fields before the translation operation constrains
the requested delta. A single immutable layout enters movement history
and the existing render queue. Native scene storage stays unchanged.

[CRP2v movement history](SHARED_FRUSTUM.md) lives in the Engine viewer.
Immutable position snapshots share unchanged owners. The history cursor
tracks committed edits while the renderer can display a provisional drag.
Replay uses the existing render queue and keeps the camera and selection.
The native Editor undo stack is independent.

[CRP2u keyboard movement](SHARED_FRUSTUM.md) belongs to the Engine
viewer. Arrows use the same selected owner indices and displacement
rules as dragging. The viewer accumulates changes before rendering so
rapid repeats retain every step. Rust scene storage stays unchanged.


[CRP2t axis constraints](SHARED_FRUSTUM.md) belong to the Engine developer
viewer. The drag captures the selected axis and step. Translation applies
the constraint once per shared displacement. SVG feedback follows that
result. The native Scene panel and game keyboard handlers stay unchanged.

[CRP2s snapping](SHARED_FRUSTUM.md) is local to the Engine developer
viewer. The translation operation snaps one world-space displacement.
A separate SVG guide projects that same result in CSS pixels. The Rust
scene model, native input and game framebuffer are unchanged.

[CRP2r movement](SHARED_FRUSTUM.md) is local to the WebGL2 viewer.
Pointer capture owns the drag lifetime. The selection provides renderer
indices. The viewer stages a shared XY translation per observed frame
without modifying the Rust scene model or saved assets.

[CRP2q rectangle selection](SHARED_FRUSTUM.md) maps captured pointer
coordinates into the viewer SVG. It reuses the projected mesh hulls
of the latest submitted frame and separates preview from committed selection.

[CRP2p multi-selection](SHARED_FRUSTUM.md) belongs to the WebGL2 viewer.
Each selected MeshRenderer has its own identity and overlay polygon.
The Camera fits a temporary union of world bounds including culled owners.

[CRP2o framing](SHARED_FRUSTUM.md) belongs to the Engine developer viewer. It fits projected world bounds between its controls. The native Rust Scene panel keeps its separate frame_selection implementation.

[CRP2n picking](SHARED_FRUSTUM.md) runs on the developer page using the rendered Camera and model triangles. SVG feedback stays outside the managed game framebuffer.

The [CRP2m viewer](SHARED_FRUSTUM.md) uses CSS coordinates for pointer input and framebuffer pixels for readback. The Engine test verifies both spaces at DPR 2.

The [CRP2l viewer](SHARED_FRUSTUM.md) owns pointer capture and maps CSS deltas to Camera translations. The paired Chromium test exercises drag, wheel, blur and reset without changing the staged game.

The [CRP2k check](SHARED_FRUSTUM.md) exercises the exported viewer controls through Chromium. Wheel events and resize handling stay in the Engine developer page.

The [CRP2j viewer](SHARED_FRUSTUM.md) measures projected width from the center scanline on the Engine side. The existing Rust test supplies the unmodified shared mesh scene.

The [CRP2i viewer](SHARED_FRUSTUM.md) adds Camera movement to the existing frustum test. The Engine owns pose selection, independent framebuffer sampling and checks for stationary world matrices.

The [CRP2h frustum check](SHARED_FRUSTUM.md) reuses SingleCamera staging and the shared mesh sample. Only the Engine developer viewer moves owners and inspects WebGL objects.

The [CRP2g depth check](OPAQUE_DEPTH.md) uses the existing meshV2 export and Rust-owned stage. The Engine developer page alone instruments queue order.

## CURRENT POLICY — 2026-12-05: new runtime only

[UNIFIED_RENDERING_CANVAS_VFX_ROADMAP.md](UNIFIED_RENDERING_CANVAS_VFX_ROADMAP.md) supersedes all earlier legacy-default/opt-in/dual-renderer/legacy-fallback and separate legacy Build/Preview requirements below. V2 only; no Legacy selector or runtime adapter. M4b's module-only build is an internal stage/diagnostic in target architecture, not a parallel user-facing mode. Replace synthetic game preview and old source-copy pipeline with real engine V2 host. N0–N6/P0–P9 engine and Editor 10.4/11.13–11.14/13.16–13.20/15.7/8.5/4.1 cover world SpriteRenderer, three Canvas modes (Overlay no camera), new CPU ParticleSystem and GPU VFX Graph with collision. Old code is reference until replacement tests pass, then remove obsolete paths; optional offline migration/backup, preserve new staged build rollback. WebGL2 CPU simulation explicit, GPU compute targets separately qualified; no silent fallback. Do not delete unrelated working APIs. Planning only, no new runtime/UI acceptance.


Clean architecture with dependencies pointing inwards. Three crates in two repositories (see
`REPOS.md`):

- `cocos_editor_rs` (this folder): the **editor** (`src/main.rs`).
- `cocos-dashboard` (repository cocos-dashboard-rust, cloned as `../dashboard`): the **Dashboard** program.
- `cocos-shared` (`cocos-shared/`, in this repository's workspace): what both need — `engines` (Creator discovery, custom engine
  set-up, `EngineEvent`), `engine_features` (the TS features in `cocos-shared/engine-features/`, sync),
  `contract` (launch arguments, program names, `config_dir`, `locate_program`), `os`, `style`
  (`ThemeProfile`), `theme` (egui palette, drawn icons; feature `ui`).

The editor and the Dashboard never depend on each other. Below is the editor crate.

```
presentation (egui)  ──►  extension (custom-editor API)  ──►  application (use cases)  ──►  domain (data)
        │                                                          ▲
        └──────────────►  infrastructure (files, TS reader, build) ┘ implements application ports
```

## domain/ — pure data, no I/O
| File | Contents |
|---|---|
| `scene.rs` | `Scene`, `Node`, `Component`, `NodeId`, `Subtree` (detached node trees for undo/copy/prefabs) |
| `value.rs` | `Value` (typed property values) and `ValueKind` |
| `schema.rs` | `ComponentSchema` / `PropertySchema` (what a component's fields are), `SchemaRegistry`, `link_class_reference` (class-typed TS fields → object / node / component refs; sets `component_type`) |
| `asset.rs` | `AssetInfo`, `AssetTypeTable`, `uuid_for_url`, editor-only folder rules |
| `prefab.rs` | `PrefabAsset`, `PrefabLink`, `count_overrides`; **variants**: `PrefabVariant`, `VariantOverrides`, `PrefabFile`, `diff_prefabs`, `apply_overrides` |
| `scriptable.rs` | ScriptableObject data assets |
| `math.rs` | `Vec2`, `Vec3`, `Color`, `Affine2` |

## application/ — use cases and ports
- `context.rs` — **`EditorContext`**, the editor's state and its operations: scene (open/save,
  create from templates, copy/paste, drop_script), components, assets, prefabs and variants
  (`load_prefab` resolves variant chains through `resolve_prefab`), ScriptableObjects, script
  import (`import_scripts`: schemas, interfaces, TS editor declarations), build/preview, engine and
  IDE files, settings, a key/value `store` for data-driven widgets, `ui_requests` for panels.
- `commands.rs` — `Command` trait and all edits (`SetProperty`, `InsertSubtree`, `Reparent`,
  `Batch`, `SetPrefabLinks`, `WriteAssetText`, `EditDataAsset`...). `history.rs` — undo/redo with
  gesture merging and a saved-state id (dirty flag).
- `messages.rs` — `MessageRouter`: message name → handler (`undo`, `save-scene`, `open-scene`...).
  Extensions add handlers; data-driven `actions.rs` turns JSON action lists into handlers.
- `ports.rs` — `SceneRepository`, `AssetRepository`, `ScriptSchemaParser`, `SettingsStore`;
  `build.rs` — `Builder`, `Launcher`; `engine.rs` — `EngineTools` (engine sync, IDE files).
- `templates.rs` (node templates + `NodeFactory`), `selection.rs`, `keymap.rs`, `settings.rs`
  (settings pages from data), `profile.rs` (`EditorProfile`: theme, scene, programs, IDE, project),
  `camera_bookmarks.rs` (typed project camera view, validation and edits; context persists through SettingsStore),
  `search.rs` (`t:Type` filters), `console.rs`.

## infrastructure/ — adapters
- `fs_repos.rs` — file-system repositories (assets under `<project>/assets`, `db://` urls),
  settings store (`%APPDATA%/cocos-editor-rs`, `<project>/settings/project.json`).
- `ts_scripts.rs` — `TsSchemaParser`: reads `@ccclass` / `@property` (+ `@header`, `@space`,
  `@hideInInspector`...), ScriptableObjects, ISerializable classes, interfaces and the TS editor API
  (`@customEditor`, `@customPropertyDrawer`, `@editorWindow`, `@menuItem`).
- `build/` — web build/preview: copies assets (skips editor-only folders), `ts_transform.rs`
  strips `#if EDITOR` / `if (EDITOR)` code and rewrites `getComponent<T>()` and `cc` feature imports.
- `engine.rs` — locates the project's engine (discovery from `cocos-shared`), syncs the shared
  engine features into a custom engine, compiles it, writes IDE declarations (`temp/declarations`, tsconfig), raises the
  JetBrains file-size limit. `ide.rs` — IDE exclude files. `programs.rs` — open browser/IDE.
- `loader.rs` / `manifest.rs` — find `data/` and `extensions/`, parse extension manifests.

## extension/ — the custom-editor API
- `api.rs` — traits: `Panel`, `PropertyDrawer`, `ComponentEditor` (header/body/footer),
  `AssetInspector`, `SceneDrawer`; `DrawEnv`, `PanelEnv`, `ComponentView`.
- `registry.rs` — `Registries` (drawers by kind / ui id / `scripts:object:<Type>`, editors,
  panels, scene drawers), `EditorExtension` trait, `activate_all`, owner-based removal.
- `data_driven.rs` — `DataExtension` turns `package.json` contributions into registrations
  (components, templates, inspectors, simple-json panels, menus, shortcuts, messages); also
  `apply_script_editors` for editors declared in TypeScript (owner `scripts`, re-applied on hot reload).
- `widgets.rs` — JSON widgets (`label`, `button`, `property`, `store-*`, `row`, `if`...).

## presentation/ — egui
- `app.rs` — `EditorApp` (menu bar, toolbar, status bar, workbench; `draw(ui)` is one frame,
  also used by UI tests), `LaunchOptions` (`--project`, `--engine`), `GateApp` fallback.
- `workbench.rs` — dock layout from data: groups, tabs, splits, drag tabs, floating panels.
- `core_extension.rs` — registers the built-in panels/drawers through the public API.
- `panels/` — `hierarchy`, `scene` (2D view, gizmos, drops, vertex snapping, Pivot/Center, Local/Global, Camera Bookmarks; orthonormal gizmo frame, gesture origin and selection bounds remain presentation state, scene edits via Batch commands), `game`, `inspector` (node, components,
  Add Component popup, prefab bar, asset inspectors, ScriptableObjects), `assets`, `console`,
  `build`, `extensions` (manager + history), `settings` (Preferences, Project Settings, Shortcuts).
- `drawers.rs` — default property drawers; reference fields use `object_field.rs` (Unity-style
  ObjectField with drag highlight and search picker). `dnd.rs` — type-safe drop helper.
  `ping.rs` — cross-panel pings (locate asset, ping/select node). `theme.rs` — palette and drawn
  icons. `menus.rs`, `shortcuts.rs`.

## dashboard/ (crate cocos-dashboard) — project & engine manager (same layering)
`model.rs` (ProjectEntry, EngineEntry, templates, editor path) → `ports.rs` (DashboardStore,
EngineCatalog, ProjectScaffolder, EditorLauncher) → `service.rs` (`DashboardService` use cases,
unit-tested with fakes) → `infra.rs` (JSON store in `config_dir()/dashboard.json`, engines via
`cocos-shared`, scaffolding from `dashboard/data/templates.json`, starting the editor with
`EditorArgs`) → `ui.rs`.

## Main flows
- **Edit**: panel → `ctx.execute(Box<dyn Command>)` → `History` → scene changes → panels redraw.
- **Menus / shortcuts / buttons** → `ctx.post(name, args)` → `MessageRouter` handler.
- **Scripts**: assets refresh (every 2 s) → `import_scripts` → schemas + TS-declared editors →
  `apply_script_editors` registers inspectors/drawers/windows/menus.
- **Prefabs**: create (node → `.prefab`, node becomes linked instance) → instantiate (fresh ids +
  `PrefabLink` per node) → Apply (variant: write only `diff_prefabs` vs its base; update other
  instances and instances of derived variants) / Revert / Unlink.
- **Open a project**: Dashboard → `cocos_editor_rs --project <dir> --engine <dir> --from-dashboard`
  (`cocos_shared::contract::EditorArgs`). The editor without `--project` starts the Dashboard
  (`locate_program`: beside itself or `../dashboard/target/...`).
- **Scene export contract (Phase 3.1)**: [SCENE_FORMAT_MAPPING.md](SCENE_FORMAT_MAPPING.md), `data/export/cocos38-mapping.json`, native reference fixtures and static checker. Phase 3.2 implements `infrastructure/scene_export/`: graph allocation, typed value encoder, resolver/registry, native object-table writer. Build opt-in preflights before output cleanup, reports native artifact separately, keeps internal scene format and legacy preview. Asset/class ID resolution is a boundary, not a domain concern. Phase 3.3 adds `scene_export/prefab.rs` (catalog, dependency/override validation, snapshot flatten) and a shared scene/prefab object-table encoder with native prefab metadata. Build `native_prefabs` is explicit opt-in; artifacts remain separate under `native-prefabs/`. Phase 3.4 provides `examples/export_runtime_fixtures.rs`, feeding the engine repo's native browser deserialization/instantiate harness; test fixture generation is separate from production Build.
- **Build (current)**: Build panel → `FsBuilder` → `<project>/build/web[-preview]/` + `build-report.json`.
- **Project packages (M1 baseline)**: Build panel → EditorContext → `application/packages.rs` PackageManager port → `infrastructure/packages.rs` NpmPackages worker, project-local npm manifest and lockfile. UI polls completion; no automatic install or lifecycle scripts. No runtime module loading yet.
- **Planned module/platform build architecture**: [MODULE_AND_PLATFORM_BUILD_PLAN.md](MODULE_AND_PLATFORM_BUILD_PLAN.md). Application owns build use case/profiles/target capabilities and ports; infrastructure owns package resolution, external JS/TS bundler, engine invocation, SDK detection, platform packaging and execution. Shared game pipeline feeds target adapters; Node is host tooling only. This is planned, not current support.

## Planned comprehensive editor architecture
See [EDITOR_CAPABILITY_ROADMAP.md](EDITOR_CAPABILITY_ROADMAP.md). Keep 2D/3D viewport tools behind presentation/application boundaries; renderer IPC/texture bridge is a spike, not a selected implementation. Scene mutation remains commands; import/preview/build/profiling are versioned ports and bounded worker jobs. Custom panels and importers register through extension API. Project migrations/recovery preserve source assets; runtime Play changes isolated from edit graph. No engine renderer reimplementation in Rust unless a measured, documented need is approved.

## Planned rendering authoring contract
[RENDERING_TOOLS_ROADMAP.md](RENDERING_TOOLS_ROADMAP.md): versioned engine capabilities and render/renderer/quality/volume profiles; same selected profile and dependent assets/scripts in real preview and Build. Render features and graph diagnostics via engine port; UI only edits typed descriptors through commands, Cocos CRP owns execution. Never expose a target mode as supported from source inventory alone.

## Planned managed references and records
[SERIALIZATION_ROADMAP.md](SERIALIZATION_ROADMAP.md): pure Rust host-local graph and recursive value schema; application commands own reference allocation/clone/override/undo; infrastructure owns TS metadata, migration and native encoding; Inspector never recursively expands a cycle. Record key paths typed and validated; no runtime object allocation inside domain.

- S1a host CLI baseline: `tools/semantic-index/index.cjs` emits semantic discovery JSON and persistent IDs with real TS compiler. Not yet invoked by Rust; future application port consumes versioned schema with explicit diagnostics, no stale index after errors.

- Semantic index v2 separates schema inference (`schema.cjs`) from discovery/CLI (`index.cjs`), class registration scan before field inference. Metadata only; no runtime constructors or Rust/Build integration yet.

- Semantic index v3: symbols.cjs isolates compiler symbol resolution and ancestry; schema.cjs emits recursive external-reference descriptors. Candidate flags are discovery, not constructor authorization. Rust consumer and real Cocos asset/reference loader not wired yet.

- Standalone runtime serialization: `SerializationMetadata.ts` decorator metadata, `SerializableMap.ts` composition, `ManagedGraph.ts` trusted registry + host-scoped codec. Separate from legacy value codec and native loader; explicit bindings only. Rust sync embeds modules; generated bindings and typed metadata port planned.

- ManagedGraphCodec S3/S3b adds recursive Record/Map tags to v1, typed key schemas and preflight duplicate validation; collection containers by-value, managed references shared through graph. No native loader activation.

- `ExternalReference.ts` isolates trusted preloaded object lookup/identity/type-check port from graph codec. Operation cache, external refs as typed Map keys/values, no Cocos dependency or asset loading; native adapter will be supplied by E7/scene loader.

- Inline objects are embedded exact-class values, not managed IDs; nested refs share graph and external resolver. Scope walker validates reachable class schemas and all registered matching managed subtypes, even for absent values. Keep standalone codec separate from native loader.

- `tools/semantic-index/binding-fields.cjs` and `generate.cjs` separate strict field collection from source generation; output is static typed imports and schemas, no runtime compiler. Strict mode separate from discovery; generated module consumed from separate post-generation bootstrap, not analyzed game code. Native loader unchanged.

- Semantic metadata adapter: `domain::semantic` owns recursive schema and validated candidate index; `application::ports::SemanticMetadataSource` abstracts retrieval; `infrastructure::semantic_metadata` reads bounded JSON. No coupling to existing Value/SchemaRegistry or runtime class creation. Freshness and process execution remain separate future application service.

- `application::semantic_generation` owns refresh/invalidation; `infrastructure::semantic_generator` invokes trusted Node staging CLI and validates outputs using existing metadata reader. No direct game source writes or automatic pipeline integration. Caller owns worker, input revision and publication/typecheck policy.

- Semantic input fingerprint uses compiler-host observation/replay (`fingerprint.cjs`), strict output hash and read-only staged reanalysis. Application `checked_snapshot` fail-closed consumption; `has_snapshot` presence only. Host-local, not target module closure; worker and source-edit coordination required.

- Application Build semantic_preflight use case orchestrates fresh generation and checked_snapshot; FsBuilder injects host Node adapter only when opt-in, before old output clear. BuildReport carries summary rather than registry. Presentation checkbox/report; no target script compile or bootstrap. Existing synchronous build and nontransactional output remain pending improvements.

- M3 staged output: FsBuilder writes all artifacts/report into a same-filesystem per-output locked stage, then renames old output to previous, publishes stage and rolls back on rename failure. Report paths always refer to final output. Existing output is retained on preflight or reported generation failure. Stale lock/failed rollback requires manual recovery; no atomic exchange, crash durability, worker/cancellation, target compilation or native acceptance. Infrastructure `build::output::StagedOutput` owns filesystem staging and lock; application Builder port unchanged. See SERIALIZATION_ROADMAP.md recovery instructions.

- M3 background Build/Browser Preview: message handlers submit owned scene/metadata snapshot to one worker via BuildJob, poll on frame pump, stage progress + cooperative cancellation, atomic cancel/publication boundary, browser only on successful report. Package operations and builds are mutually exclusive in EditorContext. Asset walk fails on enumeration errors/missing assets and unsupported symlink/special entries. Synchronous Builder API retained for tools; no target compiler or native registry activation. `Builder: Send + Sync`, `BuildControl` owns state, `BuildJob` owns receiver and snapshot; worker never accesses UI/EditorContext. UI pump owns console/browser. See SERIALIZATION_ROADMAP.md limits.

- M3 cancellation/shutdown: production NodeSemanticGenerator observes the same BuildControl during child polling (20ms interval), kills/reaps the owned direct child on cancel, checks before/after generation and freshness; normal window close defers until active BuildJob reports completion, disables pending browser launch, and stops pumping new UI commands. Publication gate remains non-cancellable. No process-tree termination or forced-exit guarantee. Application controlled preflight checks between adapter calls; infrastructure Node adapter owns child lifetime; eframe presentation owns normal close policy. No cross-layer UI references.

- M2a module resolution is host-only in `tools/semantic-index/module-resolver.cjs`; separate declaration/runtime candidate lookup and explicit target options. No new Rust port yet; do not treat candidates as compiled output. See module roadmap.

- `tools/semantic-index/module-graph.cjs` separates AST edge extraction, graph traversal and SCC analysis; uses M2a resolver. Explicit entries only, no source execution. Versioned graph is a candidate host artifact, not an application port or runtime loader.

- M2c `module-capabilities.cjs` applies optional policy via graph's same-source inspection hook; graph identity/edges unchanged. No UI/Rust domain policy or runtime loader. See module roadmap.

- M3a `tools/semantic-index/module-bundler.cjs` consumes strict graph + in-memory source capture and wraps pinned esbuild through an explicit no-fallback plugin. Host-only API returns ESM/source map and graph, no Rust port or game runtime integration. See module roadmap.

- M3b.1 `module-typecheck.cjs` owns compiler host and fixed Web profile; checked bundler runs it over captured source before invoking esbuild. No UI or Rust port changes. See module roadmap for scope and caveats.

- M3b.2 `module-preparation.cjs` owns bounded directive grammar, masking and build-local read overlay; `bundlePreparedWeb` composes it with existing checked bundler. No Rust or UI changes. Reserved line syntax, not general AST transform; see module roadmap.

- M3b.3a `component-query.cjs` owns AST lowering using checked Program and exact engine signature owner; reports changed files and persistent ID requirements without side effects. Registry/bootstrap remains separate; no UI/Rust changes.

- M3c.1 `interface-registry.cjs` pure semantic projection; explicit generated registration function targets existing shared/engine ComponentQuery port. No implicit imports or runtime activation; bootstrap owns load order. See module roadmap.

- M3c.2a `runtime-bootstrap.cjs` owns pure bootstrap source generation and explicit asynchronous readiness; interface registry and managed bindings stay separate producers. Host owns engine/scene lifetime and supplies external reference resolver. No activation in Rust/UI yet.

- M3c.2b `virtual-modules.cjs` owns explicit source overlay, `generated-pipeline.cjs` composes checked pre/post-transform graphs, and `module-bundler.cjs` consumes final graph/snapshot. No Rust/UI activation; caller owns fresh strict metadata. See module roadmap.

- M3c.2b path identity: canonicalize project and source IDs consistently across graph, checked Program and query lowering; assert graph membership in compiler Program. Windows alias regression acceptance pending.

- M3c.2b virtual module identity: lexical insertion checks plus direct/canonical-existing-ancestor lookup for all four filesystem methods, including missing generated descendants. No additional disk writes. Windows acceptance pending.

- M3c.3a `target-analysis.cjs` owns explicit Web target graph/checker/index composition; `indexCheckedProgram` reuses semantic projection, `bundleAnalyzedWeb` observes physical inputs across analysis and bundling. Host owns ID persistence and publication. No cache or Rust port yet.

- M3c.3b.1 `build-cache.cjs` owns standalone single-result cache policy; `createAnalyzedWebCache` supplies observed-input revalidation from compiler adapter. Host owns lifetime, ID persistence and staged publication. No persistent cache or native activation.

- M3c.3b.2a `build-stage.cjs` owns versioned request/staged artifact protocol; manifest written last after revalidation. Rust host owns process lifetime, stage validation, persistent ID transaction and publication. Stage outside project, no direct source or ID writes.

- M3c.3b.2b infrastructure/web_compilation.rs owns staged Web wire protocol and independent artifact validation; domain SemanticIndex owns metadata invariants. No worker/UI activation; process and publication ownership remain host-side.

- M3c.3b.2c `host_process.rs` shared infrastructure process resources; `web_compiler.rs` owns trusted Node adapter and pending result/ID reservation. `web_compilation.rs` stays pure stage consumer. No UI/Build activation. No Build/Preview activation or automatic ID acceptance. ID acceptance is a separate reservation, not an atomic transaction with build output; cancellation racing the final rename or later publication failure can leave newly reserved IDs, which should not be reused for another identity. Lock protects cooperating writers only; external changes after comparison and source changes after Node exit are not prevented. Direct child kill/reap only, no guaranteed esbuild process-tree kill; diagnostic read bounded, file size not capped; cleanup best effort. No fsync directory/crash recovery guarantee. Pending result owns lock; keep it alive through publication. Next M4 staged artifact output and M6 opt-in worker integration; native/browser bootstrap acceptance separate. No new dependencies/tag/release.

- M4a `build/web_modules.rs` composes process adapter + stage consumer + StagedOutput for isolated module-only output. Node compilation stage never published directly. Ownership guard and Publishing boundary precede ID reservation/output rename. Existing FsBuilder unchanged.

- M4b application BuildOptions carries optional module roots and module-only report; FsBuilder delegates to independent module publisher, BuildJob remains owner of worker/cancellation, BuildPanel renders opt-in controls and typed result. Legacy remains default; runtime not activated.


## Planned programmable rendering and UI effects
Rust authors versioned SO pipeline/renderer/feature and effect presets, typed shader graph IR, reflected material properties and commands; engine CRP/GFX and Batcher2D execute registered TS features and Cocos Effects. Distinct per-element mesh/material modifier chain vs offscreen subtree capture + post-bake pass DAG. No GPU handles serialized or second game renderer. Actual engine preview bridge, shared asset/compiler/profile fingerprint and staged publication; see R12–R20 and editor 13.11–13.13/11.5–11.6/15.5.


## Rendering V2 and Light 2D (2026-12-05)
[LIGHT_2D_AND_RENDERING_V2_ROADMAP.md](LIGHT_2D_AND_RENDERING_V2_ROADMAP.md) controls new Editor 13.14–13.15, 11.7–11.12, 5.8, 15.6, 8.4 paired engine V0–V5/L0–L10 (R7/E10.1 refinement). Owner permits high-level engine renderer rebuild after ADR/real baseline; no duplicate Rust game renderer. Keep legacy projects and explicit migration/rollback. ScriptableObject Renderer2D settings, Light2D/ShadowCaster2D inspector and gizmos, normal/mask/emission import, tilemaps, pixel-perfect, Shader Graph and real lighting debugger. M5/E3/E7/R0 first; V1/R12a/R13a then L0/L1 + 13.14/11.7 vertical slice. No implementation or GPU/UI acceptance in this planning session.


## Runtime systems and content delivery refinement — 2026-12-05
[RUNTIME_SYSTEMS_AND_CONTENT_DELIVERY_ROADMAP.md](RUNTIME_SYSTEMS_AND_CONTENT_DELIVERY_ROADMAP.md) adds PS/TX/IN/CP paired work: Unity-style Particle modules and UI particle output, TextMeshPro replacing game Label/RichText, Input Actions/PlayerInput/UI, Content Groups/address/labels/external packages and signed content + permitted gameplay patch pipeline. CP5 replaces single ESM artifact limitation with package/chunk graph and registry/ABI contracts; restart activation default, live module swap opt-in later. Explicit target policy, no legacy runtime, no auto deploy/release. Planned; real M5/E3/E7/N2 gates before acceptance. Engine plan commit f720a9fdb99e26ea92dda38782f0715508023f6e.


## Feature Clipping / Web-Mobile-PC target refinement — 2026-12-05
[FEATURE_CLIPPING_AND_PLATFORM_ROADMAP.md](FEATURE_CLIPPING_AND_PLATFORM_ROADMAP.md) pairs FC0–FC8 with Editor 8.10–8.13-FC/5.11-FC/15.9-FC. Engine de4cf43 implements planning-only FC0a feature catalog and dependency resolver, 5/5 local tests passed (exact remote blobs verified); no physical clipping yet. Engine-owned catalog, discovered roots and preserve declarations for serialization/reflection/DLC, explicit target/backend/ABI/policy and actual device gates, measured size reports. M5/E3/E7 real runtime critical path; no legacy fallback, unsupported/untested target errors, no automatic release/deploy. Editor plan only.


## Shader pre-compilation and cross-bundle warmup — 2026-12-05
[SHADER_PRECOMPILATION_ROADMAP.md](SHADER_PRECOMPILATION_ROADMAP.md) pairs SP0–SP8 with Editor 13.22/13.23-SP, 8.14/8.15-SP, 5.12-SP and 15.10-SP. Engine b7ce6e3 implements planning-only SP0a package closure, boot/on-demand shader variant dedup, feature/target rejection, stable hashes (5/5 local tests, exact blobs verified). Actual offline compilation, GPU PSO warmup, late-load remote bundle activation, signed manifests, feature clipping and hot-update integration remain planned. No legacy fallback, no code/release/deploy in Editor. M5/E3/E7 critical; SP0b actual descriptor/evidence next.

### Shader preparation visual authoring (SP1b.3d.2b)
The pure application shader_recipe_edit helpers own mode templates and constrained flag/mask mutations. The presentation Build panel projects those controls onto the detached row JSON; no filesystem writes or Engine calls occur in the form. Apply/Save retain the existing ShaderRecipeStore port, structural checks, and optimistic revision guard. Engine is authoritative for actual renderer compatibility.

### Visual renderer context (SP1b.3d.2c)
Application shader_renderer_context owns typed detached context and bounded structural validation; presentation panels/build/shader_context projects controls and writes the detached JSON only after explicit interaction. Apply validates material layout; existing ShaderRecipeStore revision guard remains the only disk write path. Engine owns reflection and actual renderer semantics; reflected policy remains a separate JSON schema.

### Incremental shader batch reuse (SP1b.3d.3a)
EditorContext owns an in-memory last successful shader batch receipt per builder. BuildJob routes the explicit incremental request through Builder capability; FsBuilder verifies the pinned prior aggregate under StagedOutput lock. Fresh prepared identity plus byte equality determines reuse. Reused snapshots enter the same BinaryPool and final independent aggregate verification as compiled groups. Stage metrics are execution-only; reused_groups is not an index field. Never derive trust from the prior directory's own hash.

### Cross-catalog reuse (SP1b.3d.3b)
The existing incremental service reads the old discovery with its pinned digest. Same-group exact request and source identity permit wrapper-only provenance rebinding via prepared_shader_bundle; NodeShaderCompiler exposes a capability for Engine verify-prepared on the new stage, and final aggregate verification remains mandatory. Other compiler adapters keep exact reuse/full compile. Rebound metrics are not part of deterministic index identity.

### Persistent shader receipt (SP1b.3d.3c)
FsBuilder writes the returned aggregate digest only after successful publication through infrastructure shader_receipt_store; user config storage is separate from portable project settings and output. EditorContext obtains the receipt via the optional Builder load port and retains it in memory. The receipt is a local trust anchor, not a signed manifest; exact aggregate verification under StagedOutput remains required. Receipt write errors become warnings, not publication rollback. Concurrent/crash-stale receipts fail closed.

### Shader delivery SP3a
Application shader_delivery computes actual consumer demand over a validated package graph. Infrastructure build/shader_delivery consumes an independently pinned verified aggregate, copies detached bytes into a separate staged content-addressed store, then verifies the manifest/object closure before publication. Headless CLI invokes the service; no UI, Engine or runtime dependency added. Original output and receipt are not mutated.

### Shader delivery SP3b
Application shader_delivery derives immutable package projections and a pure object-set delta; infrastructure publishes projections in the shared object store and verifies byte-exact canonical reconstruction under the global manifest digest. Global v2 adds refs while legacy v1 remains readable. Delta service verifies both archived stores before planning, does not mutate either, and excludes deletion/activation from its responsibilities.

### Shader delivery UI SP3c
ShaderDeliveryAction is a one-shot application command behind Builder, using shared BuildJob cancellation. FsBuilder produces compact package report projection and verified delta. Presentation subpanel uses typed reports, explicit trusted digest inputs, no IO or BuildOptions mutations. BuildContext does not change shader receipt on delivery operations.

### Scoped shader transfer SP3d
Pure application shader_transfer derives scope closure and partitions required objects using a cache probe; infrastructure verifies source and reads only requested cache objects, returns detached plan. Builder action uses existing worker, UI does not touch cache files. No eviction, transport or runtime activation; hash pin is a local trust input, not signature.

### Delivery signature SP3e.1
Trusted host tool uses Node crypto for Ed25519 over domain-separated fixed tuple, detached from exact v2 manifest. Public key pin is canonical SPKI digest, provisioned in independent policy with publisher/channel/sequence floor. Authenticated root digest feeds existing Rust integrity verification. Private keys are external and never persisted by Editor. Authentication, artifact integrity and runtime qualification remain separate gates.

## SP3e.5 — Cross-repo signed delivery acceptance test (2026-12-06)
Editor previous 1b032a3 CI 47657500207 passed. Engine aa74fb2 activation tests passed; Chrome profile cleanup ENOTEMPTY failed and Windows matrix cancelled. Engine follow-up 240bd5c4e01bf62ab9cd8c2805565b68dc9ddc00 implements scoped package lease/read/release and fixes profile cleanup retries. Editor Linux shader CI now pins that Engine revision, exports explicit trusted COCOS_SHADER_DELIVERY_BRIDGE and asserts it exists; actual_multi_shader_batches invokes it with real rebound multi-batch v2 delivery path, trusted manifest digest from Rust publication, and absolute Editor host signer path. Bridge creates ephemeral test Ed25519 key, signs via actual Editor tool, activates Boot, restores, loads every selected package twice, verifies scoped metadata/bytes, warm cache and lease release, checks no audit fetch; Rust checks bridge status, digest, package count and runtimeQualified=false. No private production key, network, persistent runtime device or GPU. Local ignored test without bridge env keeps older host-only behavior, CI requires bridge. New CI pending on both repos, no actual acceptance claim until it passes. Next resource ownership/GPU integration and native adapters; no tag/release.

## SP3e.8 — Real signed shader delivery to native Vulkan dispatch CI (2026-12-06)
Previous Editor a947a9b CI 47661286126 passed signed metadata/cache integration; Engine 1de4d67 CI 47663766071 passed standalone Lavapipe compute import/dispatch. Linux CI now pins Engine 194c01db45378a9ca16e7cd6885cbbfc405e275c, installs Vulkan SDK/Mesa Lavapipe for tests, builds explicit CMake opt-in native probe, requires executable and ICD, passes absolute COCOS_VULKAN_COMPUTE_PROBE to Engine signed delivery bridge in actual_multi_shader_batches. Actual rebound multi-group Rust v2 export and Editor ephemeral signer feed Engine active root/lease, compiled binary resolver, ShaderPipelinePool and VulkanBinaryComputeFactory, reserialized bytes must match signed artifact SHA-256 before subprocess VkCompute dispatch. Rust asserts 2 groups, 2 dispatches, one unique binary, 64 verified values, 2 projected requests created/retired, runtimeQualified=false. CI opts in explicitly; local absent probe keeps prior metadata-only test path. Probe uses isolated software Vulkan devices and fixed 128-byte storage buffer/workgroup 8x4x1; no production JSB/native renderer integration or persistent GPU handle claims. No Rust/npm dependencies; Vulkan tools are CI only. New CI pending, no local Vulkan headers/glslang. Next actual external COCOS_X_PATH source/binding access, graphics pipeline subset and fence-aware retirement. No tags/releases.

- SP3e.8 CI pin correction: Engine e10eec03e39ff6a774b8069fda86f11ec3554cf0 decodes detached Uint8Array compiled metadata before JSON.parse. No other runtime changes; signed native fixture CI pending. No release.


## Physics V2 — Box2D / Box3D integration roadmap (2026-12-06)
Engine commit e13ec6358a5a203dee190173a0d8b777e2436889 adds docs/PHYSICS_V2_ROADMAP.md (https://github.com/PhuNope/cc-engine-custom/blob/main/docs/PHYSICS_V2_ROADMAP.md), milestones PH0–PH6. Release baselines Box2D 3.2.0 and experimental Box3D 0.1.0 alpha; PH0 must resolve immutable revision/digest and audit licenses; no solver added yet. Editor owns project/target backend settings, serialized stable component schema, inspector and material/joint/layer UX, gizmos/debug draw, undo/redo, collider cooking and migration preview with backups; preview runs the engine's actual backend via IPC (no duplicate Rust solver). Preserve existing project IDs and legacy backend selection until explicit migration. New V2 IDs box2d-v3 and box3d-v0 planned, opt-in and mutually exclusive per dimension; no silent fallback, no default backend switch without platform acceptance and user approval. Update canonical cocos-shared/engine-features and sync Engine copy only during feature-clipping implementation PH5; validate physics feature/backend ABI in remote package manifests; native/WASM ABI changes need compatible player. Web WASM scalar/SIMD/thread qualification, Linux/Windows/macOS, Android arm64, iOS device/simulator; test collider roundtrip, play/stop isolation, cooked asset reproducibility, stripped build size and invalid bundle rejection. PH0 can proceed in parallel with shader delivery; no actual physics runtime change in this commit. Prior Editor bf72663 CI 47668751450 passed, including real signed Vulkan compute bridge. No tag/release.

## Physics plugin architecture and deformable simulation (2026-12-06)
Engine 50edd2a6b1a88ada37c363a9a716d7b39e9e7ad0 implements startup-only typed third-party physics registration/selection (2D/3D), existing component factory adapters, capability query/warning and strict missing-adapter errors for selected plugins. See https://github.com/PhuNope/cc-engine-custom/blob/main/docs/PHYSICS_BACKEND_PLUGIN.md and PHYSICS_V2_ROADMAP.md PH1a/PH7–PH10. Existing serialized ccclass IDs remain unchanged; CubeCollider is alias of BoxCollider, not a new serialized type. Do not generate plugin-specific SphereCollider/RigidBody components or duplicate solver in Editor. Plan plugin descriptor (ID, API/ABI/version, platform artifact digests, capability matrix, optional operations, license), explicit backend choice per dimension and bootstrap before physics world; scene validation maps existing component IDs and required operations to capability. Inspector shows unavailable/experimental/not-integrated warning with backend/version, target, scene/node/component and mitigation; preserve unsupported serialized data for editing; required capability blocks build/preview activation, optional visual degradation only explicit project policy. SoftBody2D/3D, Cloth/Cloth2D, Rope, deformable mesh, fluid and vehicle are planned, Engine currently reports PHYSICS_CAPABILITY_NOT_INTEGRATED and returns false on check; do not treat underlying solver brand as evidence. PH7 typed deformable ports, PH8 2D, PH9 3D cloth/softbody, PH10 extended solver and platform tests; independent deformable backend possible with explicit rigid coupling capability. Feature clipping must retain framework while excluding unselected built-in solvers, bind remote bundle required features and ABI, reject incompatible loads; no schema/feature sync until actual implementation. Engine tests pending, no Editor runtime/UI code in this docs-only change. Next PH0 source lock, PH1b lifecycle and operation-level diagnostics, PH4/5 UI/build validation. Rendering depth/stencil deferred to prioritize user request. No tag/release.

## PH2d.4g.1 — Visual collision matrix inspection (2026-12-08)
Editor 3c3cbae verify 48107731495 Windows/Linux/host-tools all passed: PH2d.4f.3 headless input/history gate accepted (not full OS UI). Engine c35a27a feature-plan 48108449838 passed and native 48108450298 all jobs passed including WASM/browser interoperability; PH2d.5.1 debug snapshot gate accepted. Add Project > Physics Collision Matrix via CoreExtension and data-driven menu, consuming existing cached validated ConfiguredPhysicsBackend only. Domain row_mask/allows_pair preserve absent vs explicit zero, mutual masks and signed bit31; bounds checked before shift. View all 32 groups or explicit rows only, select symmetric pair and inspect signed/unsigned category and mask; distinguish invalid config, absent backend, absent matrix, undeclared rows and blocked/allowed pairs. No per-frame IO, file writes, runtime/contact monitoring, collision policy change, group names or edit/save yet. Unit test covers signed bit31, missing/zero rows, symmetry and invalid index. New Editor CI pending; no local Rust/UI screenshot. Next add explicit draft editing and safe persistence port preserving other validated settings, then visual input test; Engine renderer sink/feature clipping remains separate. No Engine/Dashboard source, dependency/default backend/tag/release changes.

## PH2d.4g.2 — Explicit collision matrix draft and guarded persistence (2026-12-09)
Engine 15b074a feature-plan 48115126594 and native 48115126471 all passed (including WASM/browser line submission); PH2d.5.2a accepted, actual V2 GPU pass remains pending. Editor 84d9f02 verify 48110210606 passed. Add detached matrix draft Edit/Apply/Cancel, explicit initial default-only matrix or external player inheritance, declare/remove groups, mutual pair toggle and diagonal/high-bit support. Domain preserves symmetry, removes incoming bits on row removal, rejects last-row removal unless explicit inheritance, and emits authored sparse rows (zero distinct from absent). Application CollisionMatrixStore port blocks save/load during play/build/package operations, updates cached diagnostics only after persistence. FsCollisionMatrixStore uses same bounded strict physics-web parser as build, exact full-file SHA-256 revision, cooperating create-new lock, unique same-directory temp with sync and rename, rechecks bytes before replace; preserves all non-matrix JSON values and file permissions, no backend creation or solver package modification. Non-cooperating external writers still have a narrow check/rename race; crash may leave lock requiring manual recovery after verifying no writer active. JSON formatting may change. No scene undo or auto-remap of components; existing Inspector/build preflight diagnoses missing categories. Domain and filesystem regression tests cover symmetry/diagonal/bit31, no-op, inheritance, preservation, stale/missing/invalid config and lock. No actual UI input test or screenshot/local Rust build; new CI pending. Next verify CI, add headless draft/apply/cancel UI gate, group naming and real V2 debug pass. No Engine/Dashboard source, dependency/default backend/tag/release changes.

## PH2d.4g.2a — Headless collision matrix input regression gate (2026-12-09)
Editor 8ca760c verify 48121524006 host-tools passed; Windows/Linux still running at inspection. Add three actual egui RawInput pointer regression tests for PhysicsMatrixPanel using EditorContext and real FsCollisionMatrixStore in isolated temporary projects. Test-only hitboxes record actual widget response rectangles, not synthetic direct draft mutations. Cover symmetric high-bit pair selection/toggle, unchanged disk and cached diagnostics before Apply, Cancel, persisted matrix/unchanged scene history, external capacity change rejecting stale draft with retention and reload, explicit default template, declaration/removal, inheritance, and Play Mode disabling Apply plus application guard. Headless output explicitly clears TexturesDelta. Existing production controls and save behavior unchanged except small response helper; no screenshots/OS window or actual game runtime gate. No local Rust test; new CI pending, do not mark UI gate accepted until pass. Next verify input tests and then Collision Group Naming (stable bit identity, editor-only metadata) or independent V2 rendering work. No Engine/Dashboard changes, dependencies, tag or release.

## PH2d.4g.3 — Stable collision group display names (2026-12-09)
Editor 148545b CI 48122305727 Linux passed including all three matrix pointer tests and domain/filesystem tests; Windows still running at inspection, host-tools passed. Add validated sparse CollisionGroupNames metadata in ProjectProfile, saved through existing SettingsStore before publishing. 32 stable bit IDs, signed/unsigned high-bit normalization, custom labels trimmed/limited to 48 characters, case-insensitive uniqueness among custom labels, clear restores default label. New Project > Physics Group Names panel with explicit save/cancel/clear and idle guard. Matrix selected details and hover labels show names with bit ID; numeric grid retained. Inspector shows authored group name for rigidbody/box/circle and explicitly notes default collider inheritance; existing numeric field, component schema, native serialization, matrix masks and backend selection unchanged. Names independent of group declaration/removal, no implicit category remapping or runtime TypeScript registry. Tests cover validation, sparse serde, high bit, Inspector projection and real project settings persistence/failed save/unchanged physics config and history. Uses existing whole-profile settings persistence, not full-file revision protection against external writers; malformed imported names follow existing profile error behavior. No named category dropdown or actual OS UI gate in this slice; next verify CI, add named group selection with existing undoable numeric field contract and UI qualification. No Engine/Dashboard source, dependency, tag or release changes.

## PH2d.4g.3a — Named integer category drawer (2026-12-09)
Editor 6c3141d verify 48123934446 host-tools passed; Windows/Linux still running at inspection. Add pure application inspector-schema projection for existing cc.RigidBody2D/BoxCollider2D/CircleCollider2D group Int fields only; decorate cloned schema with 32 stable bit labels, explicit matrix undeclared marker and collider bit0 inheritance. Respect explicit extension drawer, leave registered schema, defaults, prefab comparison and serialized native mapping unchanged. CoreExtension registers physics-group-category PropertyDrawer; explicit selection writes Value::Int via existing ComponentView and SetProperty/Batch gesture/history path, new bit31 uses signed JS category, existing signed/unsigned aliases remain untouched when same category selected. Invalid imported values remain visible until explicit repair; undeclared groups selectable with diagnostics/preflight, no implicit declaration. Existing multi-selection editing semantics preserved. Unit tests cover projection scope, Int/default preservation, high-bit label/alias, missing rows, extension precedence, invalid selection and numeric replacement. No local Rust compile/UI input test, new CI pending. Next verify both OS gates, add actual named dropdown pointer/undo gate and then Rendering V2 debug pass or independent runtime debug IPC contracts. No Engine/Dashboard source, dependency/default backend/tag/release changes.

## PH2d.4g.3b — Named collision group Inspector input/history gate (2026-12-09)
Editor 29d6bde verify 48125010301 passed Windows/Linux/host-tools, including previous matrix pointer gates, name persistence and numeric drawer unit tests. Add three actual egui RawInput tests driving full InspectorPanel, actual built-in component schemas, CoreExtension drawer registration and real scene/history commands. Test-only thread-local hitboxes record visible dropdown item and combo response rectangles, no synthetic category mutation or test-only branch in command path. Cover two selected RigidBody2D nodes with different categories (including original unsigned bit31), one batch, exact original numeric representation on Undo, Redo and dirty-state restoration; explicit repair of imported invalid CircleCollider2D to an undeclared category without declaring matrix rows; same-category BoxCollider2D selection creates no history. Registered schema remains Int/unmodified. Use low visible popup options; high-bit selection/alias semantics remain covered by prior unit tests, not pointer scrolling. Existing first-selected multi-edit policy unchanged (selecting first node's current category does not apply to other mixed nodes); no OS-window/prefab override pointer gate or local Rust execution. New CI pending; next verify both OS gates before closing PH2d.4g.3, then move to runtime debug IPC/V2 render pass. No Engine/Dashboard changes, dependencies, tag or release.

## PH2d.5.3a — Runtime debug wire receiver contract (2026-12-09)
Editor a2273d1 verify 48129297959 passed; Engine 15b074a native/feature planner passed. Engine 601edf8f428b4a73cbf7f70d1f1f39841e1a4d72 adds opt-in versioned JSON encoder. Mirror its actual golden fixture in docs/contracts/physics-debug-2d-v1.json. Add standalone application PhysicsDebugSession strict typed JSON decoding, max 2 MiB before parse / 8192 lines / finite coordinates within 1e9, known roles and fields only, explicit admitted session, monotonically increasing positive u32 sequence (gaps allowed, duplicates/out-of-order/wrap rejected), atomic latest-frame replacement, empty frame and disconnect clear. Invalid packets preserve last accepted frame. Tests decode Engine fixture, reject malformed/over-budget/stale/wrong-session packets and exercise rotation/exhaustion/clear. Session token is correlation, not authentication; caller must use fresh IDs and enforce peer identity. No transport, socket, scheduling, Game panel wiring or GPU rendering. No automatic capture or runtime build flag yet. Fixture mirrored by exact source copy, not live cross-repo CI checkout. New Editor/Engine CI pending; no local full test. Next add transport admission, bounded read/rate/backpressure and runtime view before enabling delivery; real V2 render pass/physical clipping remain pending. No Dashboard changes/dependencies/tag/release.

## PH2d.5.3b — Single-use authenticated local byte-stream adapter (2026-12-09)
Editor 93e68c1 verify 48212173566 and Engine 601edf8 feature/native gates passed. Engine 85375254a06234de8c14922700d1f5c9c67b9d97 adds matching TypeScript framing and shared protocol doc. Add opt-in LocalDebugListener/LocalDebugConnection in Infrastructure; bind IPv4 127.0.0.1:0 only, caller supplies fresh CSPRNG 32-byte bearer and session, single-use admission (including denied attempts), CPD1 handshake, bounded admission wait <=30s, absolute 2s handshake/frame deadline, u32 BE length validated before allocation <=2 MiB, strict application decoder, latest frame only, EOF/protocol error/disconnect clear state and close. Five real loopback tests cover split/coalesced writes, authentication, invalid/truncated length/payload, replay/session mismatch, deadline and teardown. No automatic launcher, secure token generation/provisioning, rate/backpressure, UI wiring, browser transport, TLS or OS peer attestation; bearer possession only and no untrusted-local-process guarantee. Blocking API must run off UI thread. No dependencies/tag/release. New Engine/Editor CI pending; next qualify launcher secrets and cancellation, bounded sampling/rate/backpressure, then browser-compatible admission and runtime viewer. Shared protocol doc mirrored exactly, not live cross-repo integration gate.

## PH2d.5.3b.1 / PH2d.5.3c.1 — Fix transport test compile and private launcher bootstrap (2026-12-09)
Engine 8537525 feature-plan 48214188901/native 48214189070 passed. Editor 6bbd9f4 verify 48214334698 host-tools passed, Windows/Linux failed Rust parse at oversized payload tuple (missing opening parenthesis); fix that tuple without changing assertion. Add single-use PreparedDebugLaunch/LaunchedDebugPeer, OS CSPRNG via direct exact getrandom 0.4.3 already resolved in Cargo.lock (no new package/version), 16-byte session and separate 32-byte bearer, ephemeral loopback listener, fixed CDB1 54-byte bootstrap over private piped stdin followed by EOF. No credential in command arguments/environment/settings/assets/logs; child stdout/stderr null in this adapter. Trusted caller selects executable, no arbitrary command from peer; direct-child Drop attempts kill/reap, listener transfer exactly once; worker owns accepted connection separately. Tests cover random credential separation, actual child-process private bootstrap through real TCP decoder, spawn failure; ignored child probe is explicitly launched by parent test. No production runtime host hookup, browser, worker cancellation/rate, process-group teardown, secure memory wipe or OS peer attestation. New CI pending; no local Rust toolchain. Next qualify Engine bootstrap parser and actual host bridge, then bounded worker/rate/preview viewer. No Dashboard or release changes.

## PH2d.5.3c.1c — Pinned cross-repository Rust launcher / Engine Node gate (2026-12-09)
Engine 03b6562 feature-plan 48219424189 and native 48219424200 passed. Editor 12f2a1e verify 48219052271 Linux and host-tools passed; Windows still running at inspection and may be superseded by this push. Add explicitly invoked ignored integration test actual_engine_node_peer_roundtrip in launcher tests: require absolute Node executable and pinned Engine checkout, compare all three mirrored contract files (normalize CRLF only), use real OS-random PreparedDebugLaunch and private stdin to launch actual Engine physics-debug-node-probe.cjs at 03b6562031b08bc7d3db20601747f78fe425f55d. Probe loads real TS wire/stream codecs and Node peer, not copied Rust/JS mocks. Assert complete three-line golden frame roles/coordinates, sequence 1, EOF clearing, bounded wait for successful child exit. Wire explicit required steps into existing Windows and Linux Verify with pinned checkout, no fallback or skip if missing. Existing shader Engine pin unchanged. This is real cross-language transport acceptance of a fixture, not actual WASM simulation/production preview/JSB integration; CI pending, no local Rust execution. Next verify both OS gates then implement cancellable worker and latest-frame publication, rate policy and runtime view. No production changes, dependencies, Engine/Dashboard source changes, tag or release.

## PH2d.5.3c.2 — Cancellable debug worker and latest-frame mailbox (2026-12-09)
Editor 9b012d8 verify 48220452236 all passed including the explicitly pinned actual Engine Node gate on Windows/Linux; PH2d.5.3c.1c accepted (fixture transport, not actual simulation). Add opt-in PhysicsDebugWorker: worker thread owns trusted Command, fresh launcher, single-use listener/connection and direct child; cancellation checked during admission, handshake, header/payload reads and before/after decode; 25ms read poll slices preserve absolute existing 2s deadline, admission polls 5ms. Preserve public blocking APIs. Single latest-value mailbox with immutable Arc<[DebugLine]>, typed lifecycle/failure, try_lock snapshot polling, local stop suppresses geometry, terminal state clears frame after RAII transport/child cleanup. Drop only signals cancellation (does not join UI); explicit stop_and_join is blocking off-UI. Tests cover controlled admission/partial handshake/header/payload cancellation, real Rust subprocess worker latest-frame replacement/Arc sharing, stop before peer, EOF/protocol error, spawn error and nonblocking mailbox. No real-time OS scheduling or process-tree guarantee, no auto-launch/UI wiring, no sampling/rate limiter or hard total memory cap on caller-retained snapshots. Existing 2s idle disconnect retained; future sender must maintain cadence. New CI pending; no local Rust execution. Next qualify worker CI then sender/receiver rate policy and actual Engine Node worker integration, browser transport and runtime view. No dependencies, Engine/Dashboard changes, tag/release.

## PH2d.5.3c.3b — Receiver-side frame and byte admission (2026-12-09)
Editor 6e3843b verify 48224406727 passed; Engine 3c997ac feature-plan 48224762569/native 48224762543 passed including actual WASM sampler qualification. Add independent per-authenticated-connection monotonic integer-credit token buckets in LocalDebugConnection: 30 frame headers/s burst 8, 32 MiB framed bytes/s burst 4 MiB (length prefix included). Validate existing payload bounds first; charge both budgets atomically before allocating/reading payload or decoding JSON. RateLimited(Frames/Bytes) closes stream and clears session via existing receive/worker terminal path. No draining/drop/retry queue. Three tests cover exact/fractional refill, burst cap after idle, byte/header accounting, atomic denial and real TCP header-only denial clearing prior frame. Test socket cases use deterministic zero-refill exhausted buckets, production constants independently tested. New Editor-only receiver policy doc; existing shared wire/bootstrap/stream contracts unchanged. Limits are per-session burst-tolerant admission not hard network/process-wide bandwidth cap; max sampler 30Hz can exceed byte budget for large frames, no negotiation/adaptive pacing yet. No local Rust execution, new CI pending. Next actual Engine sampler/worker cross-repo integration, browser admission and runtime view; no dependencies, Engine/Dashboard changes, tag/release.

## PH2d.5.3c.3c.2 — Actual Engine sampled Node peer through Rust worker (2026-12-09)
Editor e82b6d2 verify 48226827298 all passed including Windows/Linux receiver admission; Engine 584dbd9 feature-plan 48227508449 passed both sampled probe tests, native 48227508409 still running at inspection (no production Engine change in that commit). Advance only physics-debug Engine CI checkout pin to 584dbd9b63e9f025fd2f157739ce50e5adc337a2; retain one-shot launcher/contract gate and independent shader pin. Add required explicit actual_engine_sampled_worker_roundtrip on Windows/Linux with real production Rust PhysicsDebugWorker, OS-random private stdin, actual Engine TS sampler/projection/codec and Node TCP peer, production admission/decoder/mailbox. Assert two observed advancing nonempty sequences with exact projected dynamic-origin geometry (not necessarily consecutive), distinct immutable Arc frames and prior frame stability; isolated temp marker requests clear, observe two advancing empty frames while Connected, request stop, terminal empty state and join. Test-only guard joins on failure before marker directory cleanup. No sleeps for selecting the clear phase, no fallback if Engine or Node missing. Source is synthetic moving body, not actual simulation; no production host/UI/browser changes, no process-tree or hard latency guarantee. New Editor CI pending, no local Rust execution. Next qualify both OS gates then browser-compatible transport and runtime view (Rendering V2 pass/physical clipping still pending). No dependencies, Engine/Dashboard changes, tag/release.

## PH2d.5.3c.4b.1 — Strict browser HTTP route admission and session receiver (2026-12-09)
Engine f6ca311 feature-plan 48230020496/native Chromium 48230020211 passed; Editor 9e04ee1 verify 48228257078 passed. Mirror Engine browser contract exactly (historical slice text retained). Add Infrastructure BrowserDebugReceiver for a trusted serialized HTTP parser/worker: explicit bound 127.0.0.1 nondefault port, actual IPv4 loopback peer, exact HTTP/1.1 POST target/Host/Origin, separate raw 32-byte token as bearer hex, duplicate case-insensitive header rejection, header count/metadata bound, reject encoded/chunked/Expect/cookie/referrer requests, canonical Content-Length 1..2 MiB. Share existing dual token bucket (HTTP charges payload bytes only, not CPD1 prefix); admission before payload allocation/read, deadline-aware exact-body callback, strict existing decoder and latest frame, typed errors/status mapping; success only after complete replacement. Pre-admission invalid requests do not revoke or refresh valid session; admitted failure closes and clears. Initial 10s and active 2s idle expiry, explicit close, poll on each host tick/read to clear state. Five unit tests cover binding/auth/route, duplicate/ambiguous headers and lengths, deterministic exhausted admission, replay, body failure, deadline and idle lifecycle. No raw HTTP parser/listener, server-side hard timeout on a misbehaving body adapter, actual preview endpoint, browser provisioning or UI. Host MUST enforce raw header/deadline/connection limits before invoking handler, preserve duplicate headers, read exactly declared body within deadline and close rejected connections without draining; handler cannot enforce that on arbitrary callbacks. Expiry is poll-driven, not autonomous. No dependency, wire/Engine/Dashboard changes, tag/release. New CI pending; no local Rust execution. Next qualify concrete bounded HTTP server adapter and secure bootstrap, then actual browser-to-Rust gate/view.

## PH2d.5.3c.4b.2 — Bounded debug-only HTTP listener adapter (2026-12-09)
Engine f6ca311 browser gates passed. Editor 682b0ff verify 48231306146 Linux and host-tools passed, Windows still running at inspection; this push may supersede it. Add opt-in BrowserDebugHttpServer binding IPv4 127.0.0.1:0, single accepted socket per poll, no application queue, no general asset serving. Strict narrow HTTP/1.1 request-head parser preserves duplicate headers and raw target, CRLF only, caps raw head at 16 KiB and header count at 64, rejects folding/invalid syntax. Read exactly through terminator (no prefetch before admission), reuse cancellable TCP read helper for header/body with absolute 2s from accept, receiver's shorter expiry deadline for body, bounded writes. One request/socket, close without draining on errors; response has no body, no CORS or reflected credentials, no Content-Length on 204. Failed 204 write closes admitted session, cancellation and terminal expiry stop listener. Five tests cover real loopback successive frames/clear, header-only denials preserving prior frame, strict parser, truncated body and bounded/cancellable reads. No dependency; deliberately narrow debug protocol parser, not general HTTP implementation, byte-at-a-time head read is bounded but not optimized; OS backlog/host scheduling not hard real-time. No preview asset route, secure browser bootstrap, actual Chromium-to-Rust gate, UI or worker owner yet. Caller polls off UI thread; listener binds actual port and cannot be a cross-origin production sidecar. New CI pending, no local Rust execution. Next integrate same-origin preview host/credential delivery then actual browser gate/view. No Engine/Dashboard changes, tag/release.

## PH2d.5.3c.4c.1 — Same-origin trusted preview assets and private browser-host launch (2026-12-09)
Editor c5393f5 verify 48232712204 passed; Engine f6ca311 browser gates passed. Existing preview opens file index.html/Canvas2D and explicitly does not activate physics; leave legacy preview unchanged. Add PreviewAssets exact-path bounded in-memory table (4096 entries, 32 MiB each, 128 MiB total), nonempty HTML root, caller-trusted bytes only, no filesystem resolution/query/path escapes/credential route. Extend opt-in BrowserDebugHttpServer with same-listener GET asset serving, exact Host/local peer/optional Origin + Fetch Metadata validation, reject body/encoding/duplicates/auth/cookie/range; fixed MIME/no-store/no-referrer/nosniff/frame denial, bounded writes; POST keeps receiver policy. Refactor shared OS CSPRNG credentials/CDB1 private pipe/direct-child RAII across native and browser launch. PreparedBrowserDebugLaunch consumes assets and credentials; LaunchedBrowserDebugHost owns server and direct trusted child, no token in URL/argv/env/assets/GET/logs. Test real Rust subprocess reading CDB1, GET root then authenticated POST through actual listener; asset budget/path, no credential GET, cross-site rejection and launch failure. New browser-host contract documents boundaries. No actual Chromium injection yet, no compiled player producer, no production browser/UI wiring or process-tree guarantee. Asset GET is not authentication for nonsecret assets; initial 10s expiry starts at prepare, no autonomous worker, one sequential socket/deadline may limit large assets. New CI pending; no local Rust execution. Next actual isolated browser host injection + compiled-player cross-repo gate; no new dependency, Engine/Dashboard changes, tag/release.

## PH2d.5.3c.4d.1 — Actual Chromium Engine browser peer through Rust same-origin host (2026-12-09)
Engine 6bb2fec feature-plan 48251810641/native 48251810654 passed including actual Chromium private-pipe qualification; Editor 1117211 verify 48250361303 passed. Advance only physics-debug CI Engine pin to 6bb2fec8298b509789df817efea232543296c2f9 on both OS; keep existing native Node gates and shader pin. Add required explicit Linux headless Chromium gate actual_engine_chromium_roundtrip. Trusted test fixture stages type-stripped actual Engine browser peer/wire TS modules (only import path adapted) into production Rust PreviewAssets; compares three mirrored contracts; uses real PreparedBrowserDebugLaunch with fresh CSPRNG CDB1 stdin, actual Engine Chromium host/private CDP injection and same-origin Rust listener/admission/decoder. Assert two HTTP 204 frames, exact three-line golden roles/coordinates, sequence 1 then empty sequence 2 while Active, idle expiry and clearing. Test-only stop marker and abort wrapper allow graceful direct Chromium host cleanup and require successful exit; marker carries no secret, not served or a production control path. RAII guard requests stop on failures; process-tree cleanup not guaranteed. Linux-only, explicit runner sandbox exception, no fallback or silent skip. No compiled WASM or production player in this fixture, no UI wiring, no new dependency, no Engine/Dashboard changes, no tag/release. New CI pending, no local Rust/Chromium execution. Next qualify actual gate and implement compiled WASM preview asset producer/real simulation interoperability, browser worker and runtime view.

## PH2d.5.3c.4d.1a — Nonblocking bounded HTTP head admission regression fix (2026-12-09)
Editor f71d45c verify 48262422886 failed Linux actual Chromium gate: Browser receiver ended before both frames: Expired. Windows/host-tools passed, Linux workspace tests 155 passed and earlier Node gates passed. Engine 6bb2fec CI passed. Existing failure lacks request outcome evidence; exact root cause not established. Address concrete head-of-line blocking risk of speculative/partial browser sockets: retain at most 16 accepted nonblocking incomplete heads, round-robin scan without reading payload, original 2s absolute accept deadline, 16KiB per raw head, discard expired/EOF sockets, at most one completed request body/response per poll. Terminal/cancel clears all pending sockets; unchanged token/Host/Origin validation, decoder, payload limits, rate/idle deadlines and no decoded queue. Add three actual loopback regressions for silent/partial preconnections, bounded pool/cancel, raw head limit; integration failure diagnostics aggregate only numeric HTTP statuses, accepted frame count and response loss count, no headers/URLs/credentials. No claim that this resolves Chromium gate until CI; no local Rust compiler. One admitted body/response can still occupy worker until deadline, and a full pending pool can delay new connections. Compiled WASM producer deferred until gate passes. No dependency, Engine/Dashboard changes, tag/release.


## PH2e.4a.3a — Explicit Editor Camera stage profile (2026-12-13)
Engine 0c5a45d Verify 49088587247 passed; native Windows/Linux and managed-game-stage job 150999687977 in 49088587264 passed (WASM still running at inspection). Editor main 42b43ea compared to reachable 56195f5: ahead 48, behind 0; fast-forward only from existing main through that previously pinned revision. Add ManagedGameProfile::SingleCamera explicit prepare_with_profile API, preserve default component-free prepare, require active enabled single built-in Camera with explicit projection, solid clear/RGBA, u32 visibility and finite clip range; reject other components, prefab and lossy/unsupported native export. Independently compare expected profile/design and receipted scene bytes; require exact bounded camera extension contract (mirrored from Engine, historical implementation status in its text describes producer checkpoint). Existing native scene exporter, no synthetic native camera records, no UI or runtime readiness changes. Add tests for deterministic export/owner backlink, rejection cases, contract and cross-profile reseal; ignored actual_managed_camera_stage_receipt requires Engine CI pin and explicit invocation next. No local Rust compiler or actual execution, new Editor CI pending. No dependency, production Play activation, tag or release. Next pin this revision in Engine managed-game-stage job, run actual camera receipt in addition to prior default receipt and boot gates, then authenticated readiness. Dashboard unchanged.


PH2e.4a.3a follow-up: static inspection confirms BuildSnapshot intentionally has no Clone implementation. Recreate an independent authored Camera fixture per invalid-setting case, preserving regression scope. No production change, local Rust execution or release; pin this follow-up rather than 15e7d02 for Engine qualification.


## PH2e.4a.4a — Actual detached Rust Camera artifact boot test (2026-12-13)
Editor 7678bfc Verify 49089829101 Windows/host-tools and Linux workspace passed (254 lib tests); independent credential-free Chromium asset smoke failed at create-target before TCP accept, actual Engine receiver and managed worker passed. Engine 0c5a45d both workflows fully passed; 8fb94d2 feature/native passed, managed-game-stage failed at component-free create-target before receipts, WASM running at inspection. Add ignored actual_managed_camera_artifact_boot: independent Rust-authored ManagedBoot/BootProbe/RenderCamera, trusted actual stage + verified receipt, copy exact detached assets to fresh private test tree (no receipt or modified native bytes), explicit bounded Node test child with expected scene SHA-256, capped diagnostics, no project publication. Engine must supply mandatory boot-authored.actual.test.mjs reusing unchanged actual Chromium/Director/render oracle and pin this revision. Not production transport, ready event, process-tree guarantee or GPU pixel proof. Existing tests/API unchanged; new local Rust/Chromium execution unavailable, CI pending. No dependencies, tag/release or Dashboard changes.


## PH2e.4b.1a — Private one-shot game readiness admission (2026-12-13)
Engine 4d93d3a Feature Plan 49091131035 and native Windows/Linux passed; managed-game-stage 151007668265 failed native Chromium step and continued default receipt, actual authored boot still pending at inspection. Editor 822db4b Verify 49091042218 Linux independent Chromium gate failed again, host-tools passed, Windows running. Do not promote Play or claim actual authored boot. Independent bounded protocol slice: game-specific GRC1/GRR1 fixed 172-byte private pipe frame, OS CSPRNG challenge, nonzero session u64 BE and exact receipt/scene SHA-256, five-second admission window, consume on any candidate or revoke; no automatic lifecycle promotion. Three Rust regressions cover matching one-shot, invalid/mismatch/size, deadline/revocation/replay. Transport still must own startup/I/O/EOF/liveness/cancellation and independently qualify actual boot before emitting ready; no signature, hostile-local security, renderer attestation or process-tree guarantee. Mirrored contract to Engine next, codec and cross-language qualification; no production integration or dependency. Local Rust tests not run, new CI pending, historical Chromium startup blocker unresolved. Dashboard unchanged, no tag/release.


## PH2e.4b.2a — Actual Rust-to-Node private readiness codec gate (2026-12-13)
Engine 4d93d3a managed-game-stage job 151007668265 in 49091131001: native Chromium step failed, independent component-free receipt, Camera receipt and detached Rust-authored Camera Chromium boot all passed. Engine 8e42153 feature/native passed and native boot/codec step passed in 49091686272, other gates running at inspection. Editor d8a72ac host-tools passed, Windows/Linux running in 49091649325. Add explicitly ignored actual_engine_readiness_private_pipe using pinned absolute Node/Engine, exact bounded mirrored readiness contract (CRLF normalized), real OS CSPRNG challenge through private stdin and capped stdout, EOF/direct child exit checked, existing 5s admission window and controlled child wait. Assert response admission, no lifecycle promotion, consumed replay/cross-launch rejection and actual malformed truncated/trailing/wrong-purpose inputs yielding nonzero exit/no response. Probe is codec-only, trusted no descendants; bounded response read after exit, fixed small writes, no production I/O cancellation/host liveness guarantee. Engine must supply readiness-wire.probe.mjs and pin this revision in independent required CI gate. No local Rust execution, dependency, production Play, Dashboard, tag or release change. Chromium startup instability remains unresolved.


## PH2e.4b.3b — Rust-owned actual live Camera qualification (2026-12-13)
Engine 7a8425f Verify 49092617946 passed; run 49092617913 native/WASM, private-pipe, live Camera readiness/post-ready frames, both Rust receipts and detached Rust Camera boot passed, independent native Chromium boot failed, aggregate remains failed. Editor 4c4210a Verify 49092049704 fully passed; Dashboard unchanged. Add test-only game_live_qualification adapter and explicit ignored actual_rust_owned_live_camera_host: real independently authored fixture, trusted compiled receipt, detached verified bytes copied into fresh private tree, exact bounded mirrored live/readiness contracts, owned Node child and capped stdout reader, boot-qualified marker, OS-random session-bound private challenge, admit only exact response plus live direct child, local ledger Starting -> Running, hold for post-ready frames, request Stop revokes readiness, busy reservation until process reap and reader join. No synthesized cooperative ACK or production terminal outcome; local qualification ledger discarded after successful reap. Best effort stop/kill cleanup, trusted no inherited stdout assumption, fixed small stdin write, no hard I/O/reap or process-tree guarantee. New CI pending, no local Rust/Chromium/ccbuild execution. Engine must pin this revision and invoke mandatory actual gate. Next generalize fixture-only host and design real cancellation/worker terminal semantics after qualification. No dependency, UI/Play routing, Dashboard, tag/release change.


## PH2e.4b.4b — Rust-authored generic live Camera qualification (2026-12-13)
Engine 42c86b9 both workflows 49095065052/49095065045 fully passed, confirming Rust-owned live readiness EOF fix. Engine 3d15110 Feature Plan/native/WASM, generic Camera expectation and live host tests, both Rust receipts, authored boot and Rust-owned live Camera all passed; run 49095565178 remains failed because separate component-free Chromium create-target failed. Editor 0e6727d Verify 49093965862 fully passed. Mirror exact generic Camera extension contract, explicit test-only CameraQualification::Fixture/Authored mode checks bounded extension only for Authored and appends --generic-camera; no auto-detection or fallback. Reuse existing private receipt/handshake/Stop/Join logic unchanged. Independently author nested duplicate-name Camera through Rust Scene::reparent, Workshop Level, 960x540, changed position and color; add native export regression, extension contract/argument regression and ignored actual_rust_owned_generic_camera_host. Existing fixture gate retained. New CI pending, no local Rust/Chromium/ccbuild run. Next pin this revision in Engine and require generic gate independently, then design production runtime worker/cancellation and terminal protocol. Still SingleCamera test qualification only, no generic production worker, framebuffer proof, cooperative ACK, Play, dependency, Dashboard, tag/release changes. Historical Chromium startup instability remains unresolved.


## PH2e.4c.1a — Managed runtime worker ownership foundation (2026-12-13)
Engine 170cb4a Feature Plan 49098477988/native Windows/Linux and OS-pipe/private readiness/native Chromium boot passed in 49098477965; later actual generic gate and WASM pending at inspection. Editor 42e7510 Verify 49098420568 host-tools passed, Linux failed independent Actual Chromium Engine browser peer through Rust preview host, Windows pending. Add crate-internal ManagedGameWorkerOwner and GameWorkerContext, one lifecycle reservation and owned JoinHandle, separate runtime cancellation flag plus shared BuildControl, fixed two-event queue (verified detached stage and admitted readiness only), session/identity checks, Stop immediately revokes eligibility and late events discarded, nonblocking poll with Join only after is_finished and final drain, spawn/panic/failure mapping. Adapter must own cleanup and truth of terminal outcome; synchronous Drop cancels/joins as safety net (not UI-safe), no hard I/O or cancellation guarantee. Three synthetic adapter regressions for build cancellation/reservation, Starting/Running stop and queued readiness, stale session, mismatch and panic. No actual browser adapter, worker publication to UI, Play, production shutdown ACK or process-tree proof. No local Rust execution; CI pending. Engine pin unchanged to avoid disrupting in-flight qualification; next connect trusted stage and actual host adapter with cancellation/cleanup result, then actual worker gate. No dependency, Dashboard, tag/release changes.


PH2e.4c.1a follow-up: publish runtime cancellation only after BuildControl.cancel (game staging does not enter Publishing), avoiding a race between worker observation and build cancellation. Share one bounded drain implementation for active poll and post-Join residual events so ArtifactMismatch and Protocol handling stay identical. Add fourth synthetic regression for owner Drop cancellation and Join. No local Rust test run, production adapter or UI routing; CI pending. Earlier Engine pin unchanged; no dependency/tag/release.


## PH2e.4c.2a — Actual trusted stage and live Camera worker qualification (2026-12-13)
Engine 170cb4a Feature Plan 49098477988 and native/WASM/managed-game-stage 49098477965 fully passed, including independent Rust-authored generic Camera host. Editor 0e17ea8 Verify 49099144246 Linux and host-tools passed, Windows running at inspection. Extract shared qualification host launch/readiness/stop ownership from existing local-ledger test adapter; retain both previous gates. Worker qualification now uses the actual GameWorkerContext session, real TrustedGameStage with shared BuildControl, verified artifact event, private admission with cancellation checks during detached copies, before spawn, marker polling and response polling, then real live host and owner Stop/Join. Successful qualification Stop is conservatively ImmediateStopped (never CooperativeConfirmed); early Stop can fail because existing host requires post-ready frames, and compiler string errors cannot prove cleanup, so preserve Build failure rather than masking it as cancellation. Host remains test-only and has 20s post-ready lifetime; no hard OS I/O/child-tree guarantee, best-effort Drop on error, no production worker or UI. Add ignored actual_managed_camera_worker_stop_join with exact independent scene hash, Running, Busy, Stop revocation and terminal after Join. Existing fixture/generic tests remain. No local Rust/Chromium/ccbuild run; new CI pending. Next Engine pin and mandatory actual worker gate, then explicit early cancellation and production shutdown semantics. No dependency, Dashboard, tag/release changes.


## PH2e.4c.3b — Actual Rust worker early Stop before private challenge (2026-12-13)
Engine ec9d938 49099863043 and 49099862977 all passed including actual managed worker; Editor fff4d75 Verify 49099811955 passed. Mirror exact Engine e4852cf52f4797c2ff8e9022a69e350ba660f637 early-stop extension. Worker alone selects CancellableAuthored, requires both generic and early-stop contracts and passes --generic-camera --cancellable; existing fixture and generic local-ledger qualification stay unchanged. Publish valid stop marker before closing unsent stdin, including best-effort Drop. Add test-only boot rendezvous after actual boot-qualified and before challenge; mandatory actual_managed_camera_worker_cancel_before_ready will assert Starting/no readiness, Stop/Busy reservation, ImmediateStopped only after reap/reader and worker Join. Existing actual running worker test uses opt-in and still holds one second; original independent generic test retains mandatory post-ready frames. No masking nonzero exit/cleanup/compile failure, no cooperative ACK, production lifetime or hard process-tree guarantee. Engine must pin new revision and require actual early-stop gate. New CI pending; no local Rust/Chromium/ccbuild run. No dependency, Dashboard, Play, tag/release changes.


## PH2e.4c.4b — Rust persistent qualification lease and shutdown binding (2026-12-13)
Engine 3911d65 Feature Plan 49101894166/native Windows/Linux and OS EOF passed; actual persistent and early Stop gates still pending in 49101894152/49101578871 at inspection. Editor d289258 Verify 49101474841 Linux and host-tools passed, Windows running. Mirror persistent host contract; add test-only LeaseWriter (400ms monotonic rate, atomic same-directory replace, safe integer exhaustion) and consuming ShutdownBinding (strict bounded JSON, exact session/receipt/scene/GRR1 digest). Admitted readiness retains only response digest for binding. Explicit PersistentAuthored mode checks all extension contracts and starts lease before publishing Ready. Stop and successful host reap/reader Join precede evidence verification; missing/mismatch -> Cleanup failure. Distinct PauseAndCloseConfirmed outcome is narrower than CooperativeConfirmed. Existing cancellable and fixture modes unchanged. Add two Rust policy regressions and ignored actual_managed_camera_persistent_worker_stop_join holds real runtime 23s then requires narrow confirmation after Join. No local Rust/ccbuild/Chromium execution, CI pending; no production UI, hard I/O, descendant guarantee or full engine shutdown. Engine pin not changed until previous long CI gates inspected. No dependency, Dashboard, tag/release change.


## PH2e.4c.5b — Early worker failure notification and actual lease loss (2026-12-13)
Engine 1daaaa5 49102257262 actual persistent worker, early cancellation, all other game receipt/live gates, native/WASM passed; aggregate failed separate Chromium create-target. Editor 506eeb1 G0 49102170080 Windows/host-tools passed, Linux separate Chromium asset preview create-target failed. Add bounded one-shot Failed event (capacity 3 for staged/ready/failure), report before host Drop cleanup, owner revokes readiness on poll and retains reservation until Join; failure recorded even after Stop. Synthetic regression holds cleanup, checks Busy, no terminal until Join, no successful Stop and new session after completion. Mirror persistent contract extension exit 23; Rust classifies only direct reaped persistent host code 23 plus reader Join/no shutdown ACK as OwnerLeaseExpired. Test-only LeasePolicy::AbandonAfterFirstPulse, actual ignored persistent worker lease loss gate verifies Running then typed failure without explicit owner Stop and replacement reservation. Existing maintain policy and positive/early gates unchanged. No local Rust/ccbuild/Chromium run; Engine must mirror extension and pin new test. Actual external crash injection, cleanup quarantine and production UI orchestration deferred; no process-tree guarantee, dependencies, Dashboard, tag/release.


## PH2e.4c.6a — Cleanup quarantine ownership policy (2026-12-13)
Editor c01c69e Verify 49104632172 passed. Engine 51302ac Feature Plan 49104690645 passed; native Windows/Linux and WASM passed in 49104690621, aggregate failed independent actual compiled managed game Chromium boot/Director frames. Add sticky GameCleanupQuarantine to the lifecycle and expose via worker owner: explicit Cleanup or WorkerPanicked (early report or final completion) blocks replacement even after Join, retains session/reason/initial failure, reports Quarantined separately from active Busy, rejects stale Stop/Join, never promotes later success. No reset API until independent cleanup evidence exists. Extend ledger and synthetic worker regressions (including panic and earlier failure followed by cleanup failure); existing lease-expiry/recoverable failures unchanged. This is in-memory ownership policy only, not production cleanup proof: existing qualification adapter still has best-effort Drop paths and does not classify all uncertain cleanup failures; next make those explicit, qualify external crash and cleanup before production UI. No local Rust toolchain, CI pending. Engine pin unchanged; no dependency, Dashboard, Play, tag or release change.


## PH2e.4c.6b — Explicit host failure cleanup admission (2026-12-13)
Prior Editor 46a6ddc Verify 49107326504 running at inspection. Engine 51302ac 49104690621 actual persistent owner lease loss and all other Camera worker/receipt gates passed; native/WASM passed; independent component-free Chromium boot failed, aggregate remains failed. Test-only QualificationHost now distinguishes pre-spawn Launch errors from post-spawn setup failures, explicitly reaps direct child and joins private reader before classifying runtime failure; valid existing Stop marker is idempotent, already-exited child is not signalled. Publish original failure before cleanup, always attempt explicit cleanup even if event notification fails. Clean exit preserves original failure; nonzero/signal/wait/reader uncertainty maps to Cleanup quarantine, exit 23 only preserves already validated OwnerLeaseExpired. Existing successful pause/close and early Stop paths remain, original Cleanup cannot be downgraded by retry. Add two regression tests with actual direct test-executable children and synthetic reader panic, no fake browser claim. No local Cargo/Rustc, new CI pending. Drop remains best-effort fallback; no hard OS wait/pipe or descendant guarantee, no verified recovery/reset, external Chromium crash and compiler cleanup classification deferred. Engine pin, Dashboard, dependencies, Play, tag/release unchanged.


## PH2e.4c.6c.2 — Rust-owned actual browser crash quarantine (2026-12-13)
Editor 7902b90 Verify 49121601293 Linux and host-tools passed, Windows pending at inspection. Engine 22d5491 Feature Plan 49121802006 passed; 49121802095 native Windows/Linux passed, separate component-free Chromium boot failed; live crash/worker/WASM gates pending. Mirror exact crash contract from Engine 22d5491. Add explicit Linux CrashProbeAuthored mode and test-only owner Arc/AtomicBool trigger after observing Running, maintain lease and bounded request deadline; require direct Node exit 1, exact crash-observed and absent Stop/ACK to classify UnexpectedExit, then existing explicit cleanup maps exit 1 to Cleanup quarantine. Actual ignored Rust gate independently stages authored scene, checks scene hash, Busy while active, readiness revoked and sticky quarantine with original UnexpectedExit after Join, rejects replacement and stale Stop. Contract/argument regression extended. No local Rust/Chromium/ccbuild execution; new CI pending. Engine pin/gate deferred until existing actual Engine crash qualification inspected. No spontaneous crash/descendant containment, quarantine recovery, compiler cleanup, UI/Play, dependency, Dashboard, tag/release changes.


## PH2e.4c.7a.3 — Rust admission of Linux scope cleanup evidence (2026-12-14)
Engine 1055320 Verify 49203225726 and Feature Plan 49203225769 passed, including actual scoped Chromium crash/subtree cleanup, native/WASM and all previous worker gates. Mirror exact Linux scope contract from 1055320. Add separate ScopeCleanupBinding consuming admitted GRR1 digest; strict 1KiB plain JSON, exact kind/version/session/receipt/scene/readiness and all three true cleanup facts, deny unknown/duplicate/missing/replayed/oversized/symlink evidence. ScopedCrashProbeAuthored is Linux-only, requires all previous contracts plus --linux-scope. Only after actual requested crash/exit 1/marker/no Stop or ACK and explicit Node reap/private reader Join, valid proof preserves UnexpectedExit without quarantine; invalid/missing proof yields Cleanup. No reset API, never successful Stop. Old unscoped crash quarantine unchanged. Add deterministic parser/contract tests and actual ignored scoped Rust gate reusing unscoped test fixture, asserts original failure and replacement reservation after Join. New Editor CI pending; actual cross-repo delegated gate/pin next. No local Rust/Chromium/cgroup execution, no host-death or hostile task migration proof, Windows/production UI deferred, no dependencies, Dashboard, tag/release changes.


## PH2e.4c.7a.6a — Rust-owned outer Linux scope foundation (2026-12-14)
Engine 6c4be60 49207447684 actual Rust scoped crash replacement admission passed; 5071d89 49207962882 actual Node host death outer scope and Rust scoped recovery passed; both native Windows/Linux and WASM passed, aggregate failed independent component-free Chromium boot. Feature Plan passed. Mirror exact outer scope contract from Engine 5071d89. Add Linux-only test infrastructure LinuxGameScope owning unique delegated cgroup v2 subtree, direct Child and 0700 private TMPDIR; validate unified mount/current domain/empty scope/kill capability before fixed positional shell admission. Explicit terminate/reap before cgroup.kill; bounded populated-0 check, rmdir, then temp deletion; failures no success evidence and best-effort Drop only. No external PID or cgroup path. Deterministic parser tests and actual ignored delegated Node fixture (real abrupt Node exit, detached descendants, sibling isolation, temp removal). New Editor CI pending; actual kernel Rust fixture and Chromium worker integration/gate next. No local Cargo/cgroup execution, no production worker integration, no owner-death or privileged migration guarantee, no arbitrary reset. No dependency, Engine pin, Dashboard, tag/release changes.


## PH2e.4c.7a.6b — Rust worker outer scope host-death integration (2026-12-14)
Editor 247da23 Verify 49210111696 Linux/Windows/host-tools all passed. Engine 5071d89 49207962882 actual Node host death and Rust scoped recovery passed; aggregate failed independent component-free Chromium boot, native/WASM passed. Add HostProcess ownership abstraction (direct Child or LinuxGameScope), outer-scope launch in trusted engine cwd and private TMPDIR. Explicit finish attempts scope cleanup even after Stop/wait error, verifies direct child and reader Join; scope must be closed before reader Join. New Linux-only OuterScopeHostDeath mode requires exact outer contract, ordinary persistent flags only; verifies Node+browser membership before readiness and again before requested owned Node SIGKILL; observes signal 9 and absence of all Stop/crash/ACK markers before publishing UnexpectedExit, then kernel cleanup and Join before allowing replacement. Other errors remain conservative; no generic reset or successful Stop from crash. Add actual ignored Rust host-death gate reusing shared scene/readiness/owner regression and exact mode/contract check. No local Cargo/delegated Chromium run; Editor CI pending; next pin and mandatory delegated Rust scope/host-death gates. Scope-owned temporary root cleanup is explicit; separate existing staged RunDirectory remains best-effort on Drop. Owner death, externally migrated/privileged tasks, Windows containment and production Play deferred. No dependencies, Engine pin, Dashboard, tag/release change.


## PH2e.4c.7a.7b — Actual Rust owner-death supervisor fixture (2026-12-14)
Engine 139b2a7 Verify 49219934412 actual systemd supervisor containment after Node owner death passed; remaining native/WASM/managed gates running at inspection. Prior Engine 532ecd5 and Editor de16ac1 all passed. Mirror exact base supervisor contract from 139b2a7 and add Rust extension contract (Engine mirror/driver next). Add Linux-only ignored destructive fixture actual_managed_camera_worker_supervisor_owner_death: requires explicit private fresh sibling control/TMPDIR and both contracts, actual authored Camera stage, outer Rust scope and persistent Node/Chromium with maintained lease, Running/session/scene/Busy checks. Create-new owner-ready, poll actual worker until private valid terminate-owner, then fixed /bin/kill SIGKILL to own PID only. No arbitrary PID, no normal success or cleanup/Drop, external service evidence required. No default mode or production change. CI pending; actual fixture cannot be qualified until Engine mirrors extension and runs exact Rust test as systemd main with bounded 450s runtime and independent empty-scope verification. No local Rust/systemd execution, no dependencies, Dashboard, tag/release change. Supervisor death/migration/privileged tasks remain out of scope.


## PH2e.4c.7b.1 — Windows Job Object foundation (2026-12-14)
Engine 81bcaab Verify 49234333955 native Windows/Linux and Node supervisor gate passed; independent component-free Chromium boot failed; actual Rust owner-death and remaining gates pending at inspection. Add Windows-only qualification adapter WindowsGameJob with unnamed non-inheritable kill-on-close Job, creation-time PROC_THREAD_ATTRIBUTE_JOB_LIST via STARTUPINFOEXW and CREATE_SUSPENDED, membership verification before ResumeThread; no breakaway, no post-spawn assignment fallback or arbitrary PID. Explicit TerminateJobObject, ActiveProcesses=0, direct handle signaled, then close; RAII fallback not evidence. Windows CRT argv quoting and real test-executable fixtures (parent death with surviving child, sibling isolation, last Job handle close). Existing transitive windows-sys 0.61.2 becomes Windows-only dev-dependency with JobObjects/Threading/Security/Foundation features; lock root dependency updated, no new package version. New contract; tests run in ordinary Windows workspace CI (internal helper tests ignored). No local Windows compiler/kernel run; new CI pending. Actual owner-process death and private stdio/readiness transport, runtime integration and cross-repo gate next; incompatible parent Job policies fail closed. No Engine/Dashboard/tag/release change.


## PH2e.4c.7b.2a — Windows Job private pipe transport (2026-12-14)
Editor e8438c6 Verify 49236103341 Windows compilation, command quoting and actual last handle close passed; orphan/sibling regression failed only exact sibling count (2 vs 1). Replace incidental count equality with nonempty sibling plus live retained direct handle; do not weaken owned Job zero-process cleanup. Linux independent physics preview failed create-target debug pipe closed; host-tools passed. Engine 81bcaab 49234333955 native/WASM and Node supervisor passed, component-free Chromium boot and actual Rust supervisor owner-death failed (before readiness Failed(Cleanup), root cause unresolved). Add creation-time explicit stdio HANDLE_LIST alongside JOB_LIST, non-inheritable parent endpoints, independent stdin/stdout/stderr, close local child endpoints before resume. Add Windows-only existing windows-sys Pipes feature, no lock change. Actual ignored Node fixture verifies exact binary GRC1/GRR1 EOF while peer alive, stderr isolation and explicit Job cleanup; mandatory Windows workflow with exact list check. No local Windows execution; CI pending. Concurrent broad-inheritance launchers remain a production constraint; no runtime integration or actual owner death claim. Next validate Windows pipe gate and integrate worker; diagnose Linux supervisor startup separately. No Engine/Dashboard/tag/release changes.


## PH2e.4c.7b.2b — Windows Job persistent worker qualification integration (2026-12-14)
Editor 774ab7d Verify 49237664019 host-tools passed; Windows private pipe and Linux jobs still pending at inspection. Engine 81bcaab actual Rust supervisor owner-death failed before readiness Failed(Cleanup); independent Chromium boot failed; native/WASM/Node supervisor passed. Add WindowsJobPersistent test-only mode requiring exact Windows Job/pipe contracts and ordinary persistent host flags. Native Job launch with trusted engine cwd, explicit Unicode environment filtering NODE_OPTIONS/NODE_PATH and private TEMP/TMP/TMPDIR. Refactor HostProcess into ownership-based wait/stdin/stdout/cleanup operations, preserving direct/Linux paths; Windows retained process exit code, explicit Job zero-member cleanup, temp removal, bounded reader/diagnostic Join; stream stderr to sink without retaining output. Require additional Job member before readiness and existing session/artifact/GRR1 shutdown binding for successful Stop. Reuse actual persistent worker Stop fixture for ignored Windows Job test. No local Windows or cross-repo actual test, CI pending; Engine contract mirror and actual Windows gate next, followed by host/owner death. Existing staging RunDirectory best effort; concurrent broad handle inheritance not solved, no production Play or arbitrary reset. No dependency changes, Engine/Dashboard/tag/release changes.


## PH2e.4c.7b.2c.1 — Correct Windows live readiness EOF transport (2026-12-14)
Editor d0e1f2e Verify 49238355376 Linux and host-tools passed; Windows workspace passed (including corrected sibling isolation) but actual Node private pipe EOF timed out after 10s. Root cause identified in pinned Node v22.16.0 deps/uv/src/win/fs.c fs__close: fd<=2 deliberately skips _close, so fs.closeSync(1) cannot provide Windows OS EOF. No timeout increase or weakened frame admission. Introduce WindowsReadinessPipe: owner-created unique local one-instance noninheritable named pipe, first-instance/remote rejection, bounded NOWAIT connection/read, direct owned Node client PID verification, one-byte R handshake, exact GRR1/EOF bounded to 173 bytes. Explicit Windows runtime flag and exact new contract required; original stdout EOF unchanged on other platforms. Update Windows actual Node fixture to dedicated named connection, preserve exact CI test name; cancellation terminates named reader after cleanup. Default DACL not hostile-local isolation. Add windows-sys existing-version FileSystem/IO features, no lock change. Engine must mirror corrected pipe and new readiness contracts and implement named response mode before actual Chromium gate. No local Windows run, CI pending; Linux owner-death supervisor earlier failed before readiness, root cause unresolved. No production Play, arbitrary reset, Dashboard/tag/release changes.


## PH2e.4c.7b.2d.2 — Bounded Rust runtime failure diagnostics (2026-12-14)
Engine 4a83773 CI 49247460899 Windows kernel/named readiness passed; actual Windows persistent Camera worker and Linux actual Rust supervisor both failed before readiness with Failed(Cleanup), other native/WASM/feature gates passed. Add test-only fixed-token parser for private qualification-failure.txt (256 bytes, exact v1 phase/first CDP close reason/direct child state/cleanup flag), rejects arbitrary path/message/extra/truncated data. Log sanitized readiness phase, membership, explicit scope/reader/wait failures, initial/final GameFailure and original quarantine state. No raw protocol bytes, private paths, host stderr or arbitrary errors. Diagnostics never change admission, failure classification, or cleanup evidence. Engine writer counterpart commit 21be8d4 (before final CI pin) records actual boot failure before teardown. Chromium Windows CDP native handle launch is distinct from POSIX descriptor 3/4, plan native helper separately; Linux supervisor root cause still unknown. No local Rust compile, new CI pending, actual Windows/Linux gates remain mandatory; no production routing, dependencies, Dashboard/tag/release changes.


## PH2e.4c.7b.3a — Windows direct host-death recovery qualification (2026-12-14)
Editor 48fc110 Verify 49262064679 all jobs passed. Engine 7e2069c Verify 49262167764 Windows actual authored Camera persistent Stop/Join, named readiness, kernel containment, native/WASM all passed. Do not replace working Windows CDP launcher without reproducible evidence; native launcher is deferred. Linux supervisor still failed before readiness, exact diagnostic initial=Protocol final=Cleanup phase=create-target cdp=output-eof child=signal cleanup=cleanup-not-failed; root cause not yet established. Add WindowsJobHostDeath qualification mode, exact new contract, same named readiness/persistent Engine flags and lease; explicit owned direct TerminateProcess fixed 0x43574844 only after request/membership, observe exact signaled handle exit, absent Stop/crash/ACK markers. Reuse explicit Job cleanup (zero active, direct exit, Job close, private temp removal, bounded reader Join), preserve UnexpectedExit only after verified cleanup; quarantine otherwise. Reuse actual worker failure fixture for Windows and add ordinary real kernel injection/exit test plus deterministic marker/request/exit parser test. Replacement admission only, not a second Chromium launch. No local Windows run; CI pending. Engine mirror/pin/mandatory gate next. Linux supervisor root cause unresolved; no production routing, owner-death proof, arbitrary reset, dependencies, Dashboard/tag/release changes.


## PH2e.4c.7b.3a.2 — Windows host-death cleanup isolation (2026-12-15)
Editor c843aef Verify 49269116361 Windows and host-tools passed; Linux workspace/managed roundtrip passed but independent Chromium asset preview failed create-target/CDP pipe closed. Engine ab88826 Verify 49270107366 native/WASM and Windows persistent Stop/Join plus kernel/named readiness passed; actual Windows Node host-death observed UnexpectedExit, then scope cleanup failed and correctly quarantined as Cleanup. Exact kernel-versus-temp cause not established. Linux actual Rust supervisor still fails before readiness (initial Protocol, final Cleanup, create-target/output-eof/child signal); other delegated host-death gates passed. Dashboard 911c89b Verify 48280894918 both platforms passed. Add fixed-stage Windows Job termination/query/direct-wait/deadline diagnostics, distinguish private temp removal/absence verification, report only numeric OS code or fixed booleans. After independently confirmed empty/closed Job, allow bounded 2-second private temp retry solely for Win32 sharing/lock/directory-not-empty errors (32/33/145), require explicit root absence; other errors and remaining root fail closed. No Job deadline extension or CI gate retry; no evidence yet that filesystem contention caused failure. Add Windows error policy and actual private root/sibling tests; ordinary Windows workspace CI must pass. No local Cargo/Windows kernel execution. Next inspect new Editor CI, pin Engine Windows gate to verified Editor revision and rerun actual host-death; use exact failing phase to decide further repair, then actual Rust owner-death and Linux supervisor diagnosis. No protocol/contract change, production Play, dependencies, Dashboard, tag or release.

## PH2e.4c.7a.7e — Linux scoped Chromium socket paths (2026-12-15)

Editor 57f3c0a passed Verify 49343447594. Engine 89de80c passed Windows worker Stop/Join and direct Node death on the old pin in job 151848450756. Engine 8982c77 now verifies the Windows cleanup revision. Linux asynchronous supervisor boot remains under investigation.

The external supervisor adds a private parent to TMPDIR. With a maximum decimal scope nonce, a representative Chrome SingletonSocket path under /tmp/tmp.XXXXXXXXXX/temporary reaches 131 bytes, beyond Linux's 107 pathname bytes. Keep the descriptive cgroup name and use 32 fixed hexadecimal digits for the private temp leaf. Keep the full nonce, exclusive 0700 creation, inherited TMPDIR, and cleanup order. The new SocketAddr::from_pathname regression checks both Chrome and Chromium suffixes against the planned Engine /tmp/tmp.XXXXXXXXXX/tmp layout (98 and 102 bytes) and rejects the previous layout. No host path or control directory is shared.

Local path arithmetic and diff checks passed. Rust and actual Chrome require CI. After Verify, update the Engine Linux pin and supervisor parent, check the independent normal-exit preflight and then the actual owner SIGKILL and empty cgroup. Path overflow alone does not establish the cause of other Chrome launch failures. No production Play, protocol, dependency, Dashboard, tag or release change.

## Windows owner-death observer (2026-12-15)

[Lifecycle diagram](diagrams/windows-game-owner-death.svg) · [Qualification contract](contracts/managed-game-windows-owner-death-v1.md)

The test-only game_windows_job/owner_death.rs observer owns the outer Job and the Rust child's process handle. The child alone holds the inner Job. It signals through a private empty file after kernel membership or actual managed Camera admission. The observer verifies the exact direct exit and zero members while the outer Job is open. Its cleanup cannot provide the evidence for a passing test. The independent sibling must still be alive after private directory removal. The Camera fixture shares start_persistent_worker with the existing cooperative Stop/Join test.

## Surviving Rust owner restart (2026-12-15)

[Session diagram](diagrams/managed-game-restart.svg) · [Restart contract](contracts/managed-game-host-restart-v1.md)

The restart qualification keeps one ManagedGameWorkerOwner and uses two independent trusted Camera stages. The failure path must finish verified cleanup and Join before starting the second stage. OuterScopePersistent creates a new Linux scope and maintains the lease without accepting a fault injection policy. Windows uses WindowsJobPersistent. No reservation or cleanup proof can be reused across sessions.

## Managed Game inside EditorApp (PH2e.4d.1)

The composition root owns one ManagedGameWorkerOwner for the app lifetime. The internal start method in src/presentation/app/managed_game.rs accepts a trusted worker function and passes it the snapshot captured at admission. It cannot be selected by project data, the message router or a panel. The application context mirrors one exclusive RuntimeReservation. Only Physics enables physics overlays. Game and GameQuarantined block the same runtime operations as Physics, including direct calls and routed browser previews. Physics polling cannot clear either Game state.

Window close runs before message processing. An idle close skips the last command pump. With active work, the first request asks for cancellation, each request vetoes close, and subsequent frames poll every owner until Join. A frame without a close request can then send Close. The admission lock stays closed through platform exit. Quarantine blocks reuse but has no worker to wait for. Forced teardown can still block on the worker Drop safety net. No OS I/O latency guarantee or production Game launcher. See [close flow](diagrams/managed-game-close.svg).

## Prefab documents and Camera verification (2026-12-16)

Assets double-click and Inspector Edit Prefab both post edit-prefab. The application opens a separate graph, history and selection in context/prefab_edit.rs. The document keeps its original text and the resolved immediate base for a variant. Saving verifies these inputs, serializes the override diff, then replays it and compares the complete graph by stable node ID before writing. Reparenting an inherited node can be unrepresentable. An error keeps the dirty graph open on save-and-exit. Explicit Exit discards unsaved edits. [Interaction diagram](diagrams/prefab-double-click.svg).

The test-only EditorApp Camera adapter selects persistent delegated scope or Windows Job internally. The presentation tests independently export and hash the scene, edit the live Camera by command during the build, and require the admitted original and preserved edited graph through shutdown. See docs/contracts/managed-game-editor-camera-v1.md.

## PH2e.4e.1 — Camera V2 presentation (2026-12-16)

EditorApp selects a fixed managed Camera adapter on Windows and Linux. The
UI checks admission, validates one immutable snapshot and reserves the worker.
TrustedGameStage checks the paired contracts and compiles on the worker.
The host requires a Windows Job or delegated Linux scope and the maintained
lease. Normal editor builds cannot launch fault probes. Browser selection is
host-only. The ordinary Preview message cannot start this adapter.

The [frame contract](contracts/managed-game-camera-frame-v1.md) adds a
private PNG alongside existing control files. The same worker checks
readiness, decodes the bounded image and sets a session-local OnceLock.
Only Running exposes a frame to the context. GamePanel caches one texture
by session and draws it aspect-fitted. The active session clears its public
image on Stop, close or failure regardless of queued events. Cleanup and
quarantine still govern admission. See [flow](diagrams/camera-v2-play.svg).

## PH2e.4e.2 — Live Camera updates (2026-12-16)

The [stream extension](contracts/managed-game-camera-stream-v1.md) replaces
the OnceLock and single-capture limit above. After readiness the worker
acknowledges the initial PNG. The serial host loop skips capture while a
packet is pending. The worker checks the admitted session ID and strictly
increasing Director sample, decodes a bounded PNG, then unlinks the file.
A ten-second gap fails the stream through the normal cleanup path.

Only Arc replacement and cloning use a short mutex. The UI never queues
frames. The lifecycle channel is independent of images. GamePanel updates
the same texture on new samples and keeps its aspect ratio. The Director
value is sampled before capture. It is neither a measured FPS nor an exact
presentation timestamp. A new session starts with an empty slot.

## PH2e.4e.3 — Camera input (2026-12-16)

[Input contract](contracts/managed-game-camera-input-v1.md) extends the
single-Camera view. The Game panel normalizes pointer coordinates against
the displayed image. EditorApp covers hidden panels and suspends shortcut
routing for the duration of capture. The application queue coalesces
adjacent moves and preserves button and key edges up to its 16-event limit.
Overflow emits a reset. Each worker owns a new queue and one file slot.

The worker writes one complete session-bound packet off the UI thread.
The Engine validates the full batch and dispatches only allowlisted
events on the captured Chromium target. Bounds are shared with capture.
The host releases held state before pause. The input test observes Cocos
callbacks before this teardown to distinguish blur from Stop.

## PH2e.4e.4 — Temporary Camera pilot (2026-12-16)

The [pilot contract](contracts/managed-game-camera-pilot-v1.md) adds an
explicit boolean toggle to the bounded input queue. The latest requested
state survives overflow after a reset. The Game panel exposes it only when
the admitted frame and input handle exist. Revocation clears it. No project
command or undoable edit creates a pilot.

Only the Camera stage contains the fixed module. The host uses the current
browser target to toggle a transient Cocos node. Its Director callbacks
update movement in visible canvas coordinates and paint pixel art via WebGL
before presentation. Disabling removes the listeners and destroys the node.
The editor receives ordinary live PNGs. The paired tests locate orange
pixels in these captures and measure time from synthetic input to the
observed Game image, including polling. No monitor latency claim.

## Camera V2 frame delivery (PH2e.4e.5)
The input queue signals a non-empty transition outside its mutex. The worker
can park for 8 ms during streaming and wakes on input or cancellation. The
Engine serializes supervision, input dispatch and capture, deducting elapsed
work from each interval. The initial screenshot is independent of live WebGL
readback. Only a byte-identical previous live PNG from the same stream may
reuse its decoded Arc. The Game panel keeps a Weak identity for the uploaded
pixels. New Director counts remain observable even on a static image. The
worker requests an egui repaint after releasing the slot lock. Lifecycle
polling stays available during startup, shutdown or missing notifications.

## PH2e.4f.1 — Single Sprite (2026-12-17)
The Camera action explicitly requests the Sprite stage for a Sprite snapshot.
game_sprite resolves the single texture from AssetInfo, limits decoding on
the worker and creates a one-entry export registry. The private producer
receives a fixed UUID/size/RGBA packet, never the project path. Verify the
sealed packet against the original. The Engine owns projection, WebGL2
drawing and the SpriteFrame. Game paints the regular Camera stream.

## PH2e.4f.2 — Sprite layers (2026-12-17)
The built-in Sorting2D schema exports native sortingLayer and sortingOrder
fields. SpriteStack uses the same private stage with a separate profile and
contract. The asset registry includes only referenced texture UUIDs. An
ordered map gives the worker one decode per texture and a stable byte order.
The Engine sorts the draws by layer rank, signed order and actual sibling
index. Texture order in the packet is independent of draw order.

## PH2e.4f.3 · Render Objects
The built-in data schema owns v2.RenderObjects. game_render_objects.rs
validates the single Camera association and projects the feature onto
SceneAsset metadata in the managed snapshot only. Native tables are
exported from a temporary scene copy. Engine owns filtering, pass
scheduling, stencil state and shader behavior. See R13 in
[Render Objects](RENDER_OBJECTS_ROADMAP.md).

## PH2e.4f.4 · Project Material
game_render_objects.rs validates the mode and selects a zero-based
pass. game_material.rs captures only indexed paths on the UI side,
then reuses shader_catalog path and metadata checks on the worker.
The scene identifies the selection. The sealed receipt separately
binds the material sources and derived Sprite pass. Engine selects
and compiles the GLSL. Source assets and native serialization stay
unchanged.

## PH2e.4f.5 · Sprite dependencies
game_chunks captures bounded include sources through shader_catalog.
game_material identifies the selected detail UUID on the worker.
game_sprite includes its indexed PNG once in the existing sorted packet.
Engine owns macro expansion and GL state.

## PH2e.4f.5 · Assets drag regression (2026-12-17)
The Prism chunks directory shifted the sample tree. Run 50015465347
exposed an obsolete hardcoded drag origin. The UI test now locates
the painted Coin.prefab label with the same helper as double-click.
Runtime and the Engine pin 7d5be00 are unchanged. Verify the full drag
suite including real pointer movement, placement and prefab edit mode.

## PH2e.4f.6 · RO2c.1
domain/material.rs projects cc.Material JSON into pass fields and patches
one typed value. Inspector caches one document by URL and history version.
EditorContext checks texture identity and EditMaterial compares the exact
source before write, undo or redo. History retains failed commands on the
original stack. The read and write are separate file operations.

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

## RO3b · Camera feature authoring

Component order is the source of truth. The Inspector delegates neighbor
moves and duplication to application/render_features. A duplicate
allocates a new ID and inserts after the source in one history batch.
domain/render_objects owns names, injection points and the count limit.
game_render_objects validates the full list, resolves a shared active
Material/pass and strips descriptors on a clone. An enabled singleton
without either new property keeps the V1 wire format. Other lists emit
V2 in component order, omitting disabled drafts. An empty V2 list keeps
the stack profile valid for one unsorted Sprite. Engine 12bfad0 groups
entries by event. The paired contract's V1-only Editor note describes
the earlier RO3a milestone.

## RO3c · Camera project Material packets

game_render_objects::selection returns unique enabled (UUID, pass)
pairs in first-use order before event sorting. MaterialSource snapshots
the identities, indexes Effect metadata once on the worker and captures
each selected Material once. A changed selection invalidates the capture.
Single pairs retain the original object format. Multiple pairs form one
array with a combined byte limit. game_sprite consumes the union of
selected sampler IDs. Engine verifies all derived passes and binds draws
by identity. The paired contract defines the wire shapes.

The Camera stack qualification lives in the managed-game EditorApp tests.
Its mixed-material pixel oracle operates only on displayed RGBA frames, not
on renderer-reported state, and is independently tested with synthetic input.

### Reusable Renderer Assets (managed Camera V2)
`domain::renderer_asset` defines the versioned document and cap.
The Camera selection is a history command; the Assets Inspector uses the
same optimistic text-edit history as Material. The stage worker resolves the
selected project UUID once and lowers its features into a private scene
snapshot before resolving Material and texture inputs. No Engine schema change.

EV8 boundary: domain/signals contains typed events, explicit offline legacy_offline and event_migration, and rejection-only retired_admission. Normal scene/asset publication checks admission before generating native tables. The only legacy parsing/writing of candidate migrated data is through the project-wide offline migration journal.
