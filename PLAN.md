# Project plan — Cocos-style editor in Rust

## 2026-12-31 · GD19 · Production readiness (Windows-first)

New follow-on requested after GD18; read-only [Production Readiness](docs/GD19_PRODUCTION_READINESS_PLAN.md) panel audits project, validates GD15 saved export source/settings and exact artifact inventory, distinguishes missing/invalid/stale/unanchored/session-matched. No automatic build, release, or device pass claims. Native Windows qualification pending.


## 2026-12-31 · GD18 · Advanced authoring

Native mesh GridMap XZ paint/erase/rotate, bounded terrain and slope-connected triangle routes, Catmull–Rom ribbon, exact mesh weld, directional vertex lighting and local ray probe, reviewable planar static IK with one Undo. New exclusive .mesh publication, then explicit typed root MeshRenderer placement, existing real V2 Scene3D. Tile terrain / Graph / Particle links reuse existing panels. Recast, native UV lightmaps/GI/culling, skinned or runtime IK, glTF conversion and GPU VFX remain gated. [Plan](docs/GD18_ADVANCED_TOOLS_PLAN.md). Windows native qualification pending.


## 2026-12-30 · GD11B · Managed responsive groups and nine-slice (source implemented; Windows qualification pending)

Save/clear root Sprite responsive groups from Layout Lab (managed orthographic Camera visible world rect, clamp small viewport, preserve authored graph, native UITransform/local position on Director update). Native SpriteFrame insets from bounded PNG, SLICED type/metadata one Undo; existing Sprite pass renders nine distinct UV patches, collapses center on small destination, keeps batching/order/tint/stencil. Exact UUID packet validation and native export refusal. Actual Windows two-aspect cropped nine-color pixel/position gate. GD11 test fix: locate visible Assets search field/row before real prefab drag/double-click, preserve assertions. Control Canvas, focus/clipping and flipbook still unqualified. [Plan](docs/GD11B_RUNTIME_UI_PLAN.md).


## 2026-12-30 · GD11 · Canvas UI authoring (source implemented; Windows qualification pending)

UI Authoring panel: selected sibling anchor/stretch/offset margins, horizontal/vertical/grid container and aspect previews, detached reviewed geometry and one Undo Bake to UITransform/local position; explicit Save. Sprite Editor crops PNG/JPEG, grid cell, pivot, exclusive PNG export + one Undo assignment to SIMPLE Sprite. Typed .uitheme and .uilocale resources, validated explicit apply to Sprite/Label/RichText properties and basic authoring audit. Native Camera V2 actual cropped Sprite/anchor pixel gate. No runtime dynamic Widget/Canvas/container, nine-slicing/flipbook/atlas metadata, locale switching/font fallback/focus/clipping qualification; remain tracked. Fixed GD10B missing no-thumbnail catalog type. [Plan](docs/GD11_UI_AUTHORING_PLAN.md).


## 2026-12-30 · GD10B · Reusable clips and native Curve evaluation (source implemented; Windows qualification pending)

Create exclusive .animclip resources from a draft, exact source UUID/bytes preview, explicit one-to-one slot → NodeId retarget, copy to detached scene draft then one Undo and explicit Save. Import lossless Creator VectorTrack subset for local XYZ Position/Euler/Scale from inline/native object tables, synchronized channels and supported interpolation; reject quaternion, weighted/asynchronous/unsupported curves, native events, proxies, external or exotic data. Managed animation feature uses real AnimationClip/VectorTrack/RealCurve evaluate into detached Vec3; no custom curve fallback, fixed property only, runtime UUID-bound local TRS, transition/crossfade preserved. Sample NativeMove.anim / ReusableMove.animclip. Audio tracks require GD14 audio playback and skinned skeletal/Quaternion import and retarget remain unqualified. [Plan](docs/GD10B_REUSABLE_CLIPS_PLAN.md).


## 2026-12-30 · GD10 · Animation Timeline (source implemented; Windows qualification pending)

Owner removed GD9 embedded Script Editor and standalone debugger; external IDE and TS semantic/module tooling remain. GD10 Scene-owned clips, timeline key CRUD/capture/auto-key values, XYZ curves, step/linear/smooth, detached scrub/preview, event markers, numeric-conditioned transitions with crossfade, and checked one Undo/explicit Scene Save. Managed V2 exact native UUID packet plays through Director System on actual Cocos Nodes, pause/step follows native dt; Remote Inspector animated nodes read-only. Native .anim asset conversion, audio tracks and skeletal import/retarget are not qualified and remain outstanding (no fake fallback). Sample scene runtime-animation.scene. [Plan](docs/GD10_ANIMATION_PLAN.md).


## 2026-12-30 · GD9 · Script Editor

GD9 integrated Script Editor: exact asset UUID/URL tabs with unsaved buffers, conflict-checked Save/reload/close, quit guard, gutter and TS-like highlighting, go-to-line, outline/diagnostics, literal replace and pinned TypeScript completion/hover/definitions/references/rename; detached checked draft transaction, undo, explicit save, no automatic npm or code evaluation. Real standalone TS source-map debugger (owned Node Inspector worker, breakpoint/step/continue/locals) only; Cocos game component debugging awaits module runtime/source-map activation. Generated Cocos declarations read-only. Windows actual UI/adapter and packaging gates pending. Next GD10 Animation. [Plan](docs/GD9_COMPLETE_SCRIPT_EDITOR_PLAN.md)


## 2026-12-30 · GD8 · Full managed Game Debug

GD7d Windows ZIP 52677016074 artifact 18211170490 / 563 Rust passed, actual placement paired pending at source launch. GD8 one phase: F5 configured stable startup scene, F6 current snapshot, F8 Stop; explicit managed GameDebug host with bounded private request/report and owned lifecycle. True native Pause and exact Director.tick(1/60) step with after-render PNG; paused report heartbeat and release/discard input. Remote hierarchy+component read-only default, opt-in paused typed local TRS/active on non-camera-critical nodes, explicit authored diff/checked one Undo batch and conflict validation. Native CPU frame/update/render timings, draw/triangles/instances/GFX memory, optional JS heap/GPU elapsed query, bounded actual command trace, frame breakpoint/errors. No arbitrary script debugging or unsupported GPU statistics; managed static profile still scoped. [Plan](docs/GD8_COMPLETE_GAME_DEBUG_PLAN.md); Windows actual full native gate pending. Next GD9 TypeScript editor and debugger.


## 2026-12-30 · GD7d · Scene 3D gizmos and mesh placement

GD7c.3 Windows 559 Rust, ZIP 52673080513 artifact 18207928410, actual camera/root live/nested live all passed. GD7d editor-only extensible SceneDrawer3d registry, camera frustum, directional light, authored 2D collider and Line/vector-path overlays, Off/Selected/All, independent indexed x-ray selection silhouette, acknowledged-pose projection/depth clip. Empty camera-only scene supported. Mesh asset drop on actual surface or XZ plane, optional snap, explicit opaque Material, raw indexed ghost, exact source/ACK/lock/budget revalidation, one subtree command; topology restart iff confirmed Stop/Join and post-edit stamp current/panel open, no disk writes before Save. Existing transform live protocol unchanged. [Plan](docs/GD7D_SCENE_GIZMOS_PLAN.md); Windows native empty/drop/restart qualification pending. Next GD8 Game View pause/step/remote Inspector/profiler.


## 2026-12-30 · GD7c.3 · Hierarchical Scene 3D mesh

GD7c.2 Windows ZIP 52671230112 artifact 18209005169 / 555 Rust passed; paired 52671324883 failed old Perspective Stop/Join Cleanup after successful initial and pose-2 pixel picks (236/236 and 255/255); live root step was not reached. Separate exact Windows root-live and nested-live steps now run independently of legacy Camera cleanup, retaining exact Stop/Join assertions. GD7c.3 adds canonical meshV3 child paths for nested owners with table/native backlinks, shared asset inventory, stage and binding ordinal Scene-only TRS, old V1/V2 unchanged. Full parent affine indexed world picking/marquee/fit; world Move inverse parent, Local Rotate/Scale native TRS, World Rotate uniform proper parent only, World Scale aligned orthogonal axes only, shear rejected. Descendants recomputed on admitted edit and ACK rebase. Identity scene root, bounded 16-level parent, static subset. [Plan](docs/GD7C3_HIERARCHY_PLAN.md); Windows qualification pending. Next GD7d extensible component gizmos/outlines/drag-drop.


## 2026-12-30 · GD7c.2 · Live Scene transform and marquee

GD7c.1 qualified 552 Rust, 1092/1092 actual pixel picks, Windows ZIP 52663248066 artifact 18203493905, G0/V2/paired passed. GD7c.2 adds typed native absolute root-mesh TRS / verified child binding, shared state revision (24-byte Scene header unchanged, Game 16-byte unchanged), same-session preview, coalesced samples, cancel restores original; one authored history command only after exact native frame ACK, guarded rebase only that change, Save explicit; Undo/unrelated edits stop stale capture. Marquee selection clips actual triangle projections; Ctrl additive, root constraints remain. [Plan](docs/GD7C2_LIVE_TRANSFORM_PLAN.md); Windows tests pending. GD7c.3 nested mesh binding and hierarchy-space transforms (not this root protocol).


## 2026-12-30 · GD7c.1 · Static mesh picking and transform draft

GD7b qualified: 547 Rust, Windows G0 and exact paired render/Stop passed (rerun); Linux Engine legacy frustum wheel still separate. GD7c.1 complete-source scope: frame-aligned triangle depth picking on full native scene-only surface, pending pose/letterbox blocked, Ctrl selection, indexed root geometry, XYZ Move/Rotate/Scale in local/world, snap, detached wireframe drag, one authored command on release and normal stale Stop/Join; no runtime writeback; restart to refresh. World shear-producing scale and nested roots unsupported. [Plan](docs/GD7C1_SCENE_PICKING_PLAN.md). GD7c.2: actual live mesh pose IPC, hierarchy and marquee. Windows qualification pending.


## 2026-12-29 · GD7b · Live Scene 3D camera navigation

Orbit (Alt+LMB), pan (MMB), fly-look / WASD QE (RMB, Shift speed), scroll zoom, six axis views, live projection toggle preserving center-plane scale, frame selected authored mesh bounds (F), Frame All and Reset. Separate editor-only absolute bounded numeric pose command, monotonic revision, coalesces latest in one existing private input slot, scene-only host flags/validation; Game key/mouse/Pilot remains original. Verified generated camera path/name in Engine, set native position/euler/projection/clip and wait after actual render, validate applied properties. Scene stream 24-byte header session/Director/applied pose rev, Game unchanged 16-byte; strict monotonic parse, displayed acknowledgement / requested revision; no same-session rebuild or authored mutation. Source visibility/history/document/graph stale invalidation remains. Tests math, input coalescing/replay/cross-mode, header monotonicity and paired existing actual Scene 3D gate extended with two poses, changed pixels, painted panel, same runtime session and clean Stop/Join. Node 38 tests and static scene format passed; Windows Rust and live navigation runtime gate pending. GD7a ZIP 52507562127 artifact 18137778854 passed 541 Rust tests, paired ongoing at launch; GD6d repaired paired passed. [GD7b plan](docs/GD7B_SCENE_NAVIGATION_PLAN.md). Next GD7c XYZ move/rotate/scale, local/world snapping and actual picking, not part of this navigation phase.


## 2026-12-29 · GD7a · Actual Scene 3D snapshot session

Panel > Scene 3D starts Perspective or Orthographic through existing authenticated Camera V2 Engine/Chromium stream and Windows Job owner, exclusive runtime reservation but separate purpose, frame and texture from Game View, no game input/Pilot. Detached authored snapshot, generated angled Editor camera fit to referenced mesh vertex conservative bounds, fixed reference viewport 1280×720. Preserve authored node identities, transform, scene URL, original camera, selection/history/disk; editor-visible active root static meshes only (max 64 owners/16 mesh assets, source <=1024 nodes/4 MiB), strip other components and prefab links in snapshot, normalize unlit profile layer/shadow; report omitted components; reject nested/duplicate mesh or incompatible material. No game scripts, physics, 3D live editing/picking, disk staging per pointer or runtime viewport override. Source document/history/graph/visibility change hides old frame and stops, panel close stops, shared close/cleanup quarantine preserved. Separate test-only host flag --editor-camera-ci for read-only scene capture while existing Game --editor-input-ci remains unchanged. Actual paired Windows gate tests both projection types with mesh pixels including off-game-camera owner, separate panel/no Game frame, explicit Stop and stale edit Stop/Join, owned cleanup. 32 local Node tests and static scene format passed; Windows Rust and real perspective/ortho gate pending, no runtime acceptance claim. GD6d UI drag test repair dfdfdf5980d6262b20215adb298cb829b10986c2 Windows ZIP 52505959509 artifact 18138861698 passed 538 Rust tests including three prefab drops and new helpers; GD6c corrected paired 52502793886 passed. [GD7a plan](docs/GD7A_SCENE_3D_PLAN.md). Next GD7b camera orbit/pan/fly, F and axis views; live camera commands without per-drag rebuild.


## 2026-12-29 · GD6d · Camera 2D and Sprite helpers

Scene View Camera 2D menu: rotated orthographic reference frame, reference resolution presets/custom aspect, 90% safe frame and thirds overlay, editor-only Frame Camera, Fit selected actual anchored UITransform rectangles / parent Canvas in camera axes with margin, reference pixel density and optional world pixel grid snap. Native orthoHeight is half vertical extent, scale magnitude not camera extent; reject unsupported nonplanar/mirrored/sheared/singular camera, fit to its own descendants and invalid coordinates. Explicit checked history Batch preserves Z/rotation. Sprite menu: actual full PNG/JPEG texture dimensions (bounded unique runtime texture UUID), Native Size / preserve width or height and ratio, CUSTOM sizeMode, leaf Center Pivot keeps geometry with local TRS compensation even reflected, leaf Flip X/Y via scale and world pixel grid snap; anchor and dimensions overlays. Ordinary built-in properties/native exporter, no new renderer or runtime viewport override; camera/sprite helper-specific actual Game View pixels not yet qualified. Pure geometry, checked history, native structural export and actual egui Frame Camera menu tests added. GD6c fixture repair 14bff09220bf88bb96163095805577c2146d8ca3 Windows ZIP 52502719380 artifact 18136753353 passed 530 workspace Rust tests; GD6b corrected paired 52499830470 passed. GD6d 30 Node tests/static scene format passed; Windows Rust/ZIP pending. [GD6d plan](docs/GD6D_CAMERA_SPRITE_PLAN.md). Next GD7a real 3D Scene View session on existing V2 bridge with separate Editor camera.


## 2026-12-29 · GD6c · Orthogonal TileSet / TileMap authoring

Panel > TileSet / TileMap: reusable versioned editor-only assets in assets/Editor; stable texture/tileset UUID, actual PNG/JPEG atlas crop via margin/spacing and row-major IDs. Grid max 128×128, max 8 layers/18,000 total cells (checked 512 KiB text bound). Layer add/remove/reorder/rename/visibility/lock; Brush, Erase, contiguous Fill, rectangular Pattern stamp, N/E/S/W terrain rules (up to 8 terrain groups) with adjacency retiling and atomic rejection of missing variants. Logical-pixel hit testing, zoom, fast drag rasterization, detached map preview, one checked asset history write on release; Escape/lost focus/pointer/stale stage/history/asset/texture reject, exact Undo/Redo. TileSet changes check all bounded saved dependent maps. Real texture authoring preview only; editor-only folder excluded from build; misplaced authoring file rejected. Engine upstream TiledMap exists but V2 native scene/runtime mapping and TMX export remain unqualified, no synthetic Game View. GD6b compile repair 65a2e87b8f03bb6265fb125ed820f19fd2de0eb1 (egui ModifiersChanged event) Windows ZIP 52499748646 passed 522 Rust tests; G0/paired in progress. GD6c local 30 Node tests and static scene format passed; Windows Rust/ZIP qualification pending. [GD6c plan](docs/GD6C_TILE_AUTHORING_PLAN.md). Next GD6d 2D camera and sprite helpers.


## 2026-12-29 · GD6b · Polygon, Line and Path authoring

Scene View Edit Shape uses explicit typed Vec2/Vec3 array properties on a single selected component, supports open/closed custom paths, PolygonCollider2D points with offset and Line positions with world-space option. Two native schemas are clearly authoring-only; current V2 exporter still rejects them (no fabricated runtime rendering/collision). Drag previews detached, release one checked history step; Ctrl/grid snap, Shift-click edge insertion with interpolated Z, Shift-click empty to append open paths, Initialize empty, Remove point. Finite bounded geometry with concave polygons allowed, duplicate/degenerate/self-intersecting closed shapes rejected, Z retained, local affine and prefab root projection; stale schema/scene/selection/epoch/revision/view/readonly protection. Existing scalar collision handles guard scene/epoch/revision. Custom script array native mapping roundtrip test and unsupported builtin regression added. GD6a Windows ZIP 52494956861 passed 514 workspace Rust tests and G0; paired 52495088110 Cold Reopen failed, later saved-layout checks passed so far, not fully green. GD5d paired 52493124837 passed. New 29 Node tests and static scene contract passed; Windows Rust/ZIP pending. [GD6b plan](docs/GD6B_SHAPE_EDIT_PLAN.md). Next GD6c TileSet/TileMap authoring, actual runtime capability separately qualified.


## 2026-12-29 · GD6a · 2D authoring rulers, guides, snapping and detached transform

Scene View session-local rulers and stable vertical/horizontal guides parked with document/prefab editor state, ruler pull / Alt-drag / explicit remove. Configurable grid, vertex, segment edge, guide and smart min/center/max bounds snapping with fixed source world geometry, axis-constrained segment intersections, zoom-correct logical point radius and drawn snap indicators; Ctrl/V shortcuts retained. Aggregate selection bounds/dimensions/pivot. Actual rotated quad hit test; rectangular resize holds opposite corner with arbitrary anchor, rotated/reflected transforms and same snapped size/position. Transform previews render the detached graph through existing drawers, no scene write until release; one history Batch, cancel/stale/locked/singular/no-op rejected. Windows-only Editor. No Engine wire change. GD5d Windows ZIP 52493031875 passed 507 workspace Rust tests, G0/paired pending at start. GD6a Windows qualification pending. [GD6a plan](docs/GD6A_SCENE_VIEW_PLAN.md). Next GD6b polygon/line/path and collision handles.


## 2026-12-29 · GD5d · Authored schema diagnostics and safe migration

On-demand Inspector report for single/common selected components and ScriptableObject. Missing schema/fields, unknown fields, exact typed mismatch and nested record/array diagnostics, reference and curve/gradient validity. Explicit checked row repairs only: lossless numeric conversions, known enum ids and strictly validated explicit scalar defaults for absent fields. Preserve explicit Null, unknown and protected fields, unsupported values and raw asset envelope; no guessed rename/clamp/delete. Preview/Cancel inert, recapture exact stage/selection/history/schema/targets and raw asset before one Batch or checked text history. Ordinary ScriptableObject Inspector edits reject external changes and retain unrelated raw fields. Windows ZIP/G0 and paired runtime pending; no runtime wire change. [GD5d plan](docs/GD5D_SCHEMA_MIGRATION_PLAN.md). Next GD6a 2D selection overlay, rulers/guides and snapping.

GD5c exact corrected Windows ZIP 52489982015 passed 503 workspace Rust tests; all paired runtime steps passed 52490071288.


## 2026-12-29 · GD5c · Complex Inspector drafts and curve/gradient drawers

Detached array/record draft for single/multi Component and ScriptableObject, explicit Apply/Cancel with stale stage/selection/history/raw-source validation, mixed replacement consent, recursive typed changed-value checks and opaque record preservation. Typed Add/Duplicate/Remove/Reorder and nested drawer dispatch, record visibility/readonly, exact RGBA8 and editable HEX. Named curve/gradient drawers reuse existing Vec2 array and typed stop record Value wire format with normalized strictly ordered positions and linear preview. No new runtime curve serializer/evaluation. Fixed GD5b compile error in missing UUID branch. Windows ZIP/G0 and paired runtime pending. [GD5c plan](docs/GD5C_COMPLEX_INSPECTOR_PLAN.md). Next GD5d schema errors and migrations.

## 2026-12-29 · GD5b · Typed resource reference management

Inspector Resource… window for Component fields (single/multi), ScriptableObject and Camera Renderer. Type/name/path/UUID picker, explicit repair/clear, unique current identity re-scan, stale selection/stage/history/source checks. Create Data, Material from a unique project native Effect, Renderer from inline Camera stack; Duplicate supported self-contained authored resources and Make Unique for one target, exclusive new stable ID, Undo rebinds but retains explicit new files. Ordinary drawer also rejects invalid/ambiguous/editor-only/stale assignments. No deep dependency copy or prefab/glTF clone. GD5a first Windows ZIP failed on a folding animation timing assertion; deterministic settled-state test retained in GD5b. Initial GD5b ZIP failed E0308 in ResourceDialog missing UUID branch; corrected in GD5c. [GD5b plan](docs/GD5B_RESOURCE_PICKER_PLAN.md). Next GD5c nested arrays/records and drawers.

## 2026-12-29 · GD5a · Inspector search, fold, reset, mixed selection

Inspector property filter matches name/label/component/group/header/tooltip; Expand/Collapse All; filtered single and multi common type+occurrence schema view with explicit Mixed/Use First, per-property Reset Default separate from prefab revert, visibility intersection, typed validation, partial vector axes, stale/locked/busy guard and one atomic Batch. Explicit continuous Inspector gesture merges until release/save; preserve authored absence vs explicit Null on Undo. Normal single custom inspectors retained; nested arrays/objects read-only in schema view until GD5c. ScriptableObject search and scalar reset. Initial Windows ZIP 52483874189 failed one egui fold assertion during collapse animation; corrected test settles animation in GD5b. [GD5a plan](docs/GD5A_INSPECTOR_PLAN.md). Next GD5b typed resource picker.

## 2026-12-29 · GD4e · Asset bundle definitions and dependency reports

Assets > Bundles: explicit versioned bundle metadata under settings, stable folder UUID, implicit main, no overlapping roots or declared cycles, editable dependency declarations and checked atomic Save. Saved-file typed graph reuses GD4b traversal, native material Effect and glTF local URI, animation external native refs marked unresolved. Source-byte sizes, direct asset and bundle edges, transitive declared access/asset closure, missing/ambiguous/truncated refs, editor-only leakage, observed cycles and skipped-file visibility. Audit Draft, Locate, Copy JSON and exclusive Windows export outside assets. This is authoring/planning metadata: no runtime bundle packing, script analysis, unsaved edits, or safe-delete claim (GD15b shipping). Windows ZIP and 490 Rust tests passed (52482416665); G0/paired status verified separately. [GD4e plan](docs/GD4E_BUNDLE_REPORT_PLAN.md). Next GD5 per roadmap.

## 2026-12-29 · GD4d · Multi-format source/subasset preview

Import Queue v2 catalogs deterministic local subasset slots from stable source UUID: PNG/JPEG dimensions + texture/SpriteFrame descriptors, PCM16 WAV waveform/duration, TTF/OTF SFNT metrics, native indexed mesh XY wireframe, material pass color swatches with native Effect and texture dependency fingerprints, glTF/GLB structural catalog and safe project-relative URI dependencies, native AnimationClip header/track metadata without external native refs. Inspect each imported source and derived slot UUID. Atomic validated cache, source unchanged; preview descriptors are not runtime resources, no remote/data URI, MP3/Ogg/FBX/FNT, glTF mesh conversion or animation playback. Windows ZIP (483 Rust tests) and G0 passed (52480689182/52480689125); paired gate separately verified. [GD4d plan](docs/GD4D_ASSET_PREVIEW_PLAN.md). Next GD4e dependency/bundle reports.

## 2026-12-29 · GD4c · Versioned import worker and artifact cache

Assets > Import Queue imports selected/all supported PNG/JPEG and .renderer via a bounded off-UI worker. Small/Standard/Large thumbnail presets, Import Changed, force Reimport, cooperative Cancel, per-source status and actual thumbnail. Cache v1 under temp, one atomic digest-verified record keyed by stable UUID and source/settings/sorted direct dependency content fingerprints. Rechecks current sources before publication; error/cancel leaves previous record; never modifies source or runtime input. Other formats, transitive dependency import policy and runtime subassets are GD4d/e. Windows ZIP, 478 Rust tests, G0 and all actual paired runtime gates passed (52476968886/52476968919; Engine 52477047634). [GD4c plan](docs/GD4C_IMPORT_QUEUE_PLAN.md).

## 2026-12-29 · GD4b · FileSystem navigation and owners

Assets All/Favorites/Recent, user/project-scoped pins, stable UUID resolution after migration, path/name/type/UUID search, exact Quick Open confirmation, explicit saved-file direct typed dependency audit with incomplete-result diagnostics and Locate. Scene, prefab/variant, ScriptableObject, renderer and supported material, Effect native metadata included. No inferred strings, script analysis, transitive graph, unsaved document edits, or reimport. Windows ZIP and 471 Rust tests passed (52475254116); G0/paired status checked separately. [GD4b plan](docs/GD4B_FILESYSTEM_PLAN.md). Next GD4c import queue.

## 2026-12-29 · GD4a · Stable Asset UUID and metadata

Project-local versioned settings/asset-identities.json; read-only scans, explicit migration preserving legacy IDs, registered creation, external missing/untracked fail-closed, explicit reattach/retire and duplicate survivor repair, stable descendants across rename/move and opaque Cocos .meta transfer. Runtime asset lookup, native prefab catalog and build URL map honor stable IDs; existing scene-node UUIDs and Cocos Effect native UUIDs unchanged. File > Asset Identity or Assets IDs toolbar. Windows ZIP/G0 and actual migrated-and-moved mesh saved/reopened Chromium gate passed (Editor runs 52458384210/52458384189, Engine 52458523169); all previous seven and GD3d actual signals passed. Next GD4b filesystem favorites/recent/search/dependency owners. [GD4a plan](docs/GD4A_ASSET_IDENTITY_PLAN.md).

## 2026-12-29 · GD3d · Signals-style typed Button Click

Node > Signals / Inspector opens a detached exact Button draft with ordered stable listener IDs, enabled state, same-stage class-qualified unique targets, five explicit built-in methods and typed constant arguments. Apply is one Undo, stale/locked/runtime edits rejected. Native export emits direct component refs and Engine Button dispatches explicit adapters (not reflection or legacy ClickEvent). Disabled unresolved refs remain inert. No custom/static/dynamic tuple methods, arbitrary script discovery, or legacy removal; separate EV0–EV9 roadmap retained. Windows ZIP/G0 and actual Chromium prefab dispatch gate pending; GD3c corrected ZIP 452 tests and G0 passed. [GD3d plan](docs/GD3D_SIGNALS_PLAN.md).

## 2026-12-29 · GD3c · Group, reusable scenes/prefabs, inheritance

- [~] Group/Ungroup identity wrapper with one Undo, reusable browser and scene copy, canonical bounded dependency graph/cycle admission, file/instance typed refs, inherited variant draft override rows/revert, nested links and identity validation. Full phase Windows CI pending. No runtime additive loading or groups schema. GD3d Signals-style serialized events next.

## 2026-12-29 · GD3b · Batch Rename, Duplicate, Reparent

- [~] Detached stage-stamped batch preview; stable sibling/name validation, forest-wide typed reference remap and unique copy IDs, exact ordered structural reparent with local TRS retained, one-step Undo/Redo. Ctrl+D/Paste/DnD share planner. Native export and egui tests; Windows verification pending. GD3a all 3 gates passed. Next GD3c groups and prefab browser.

## 2026-12-29 · GD3a · Editor visibility, lock, isolate, selection filters

- [~] Stage-scoped nonserialized flags, inherited visibility/locking, isolated view and filter controls; draw, select, transform and command preflight gates; real pointer and stage tests. Actual saved-layout Game View must still render hidden/locked/isolated-out meshes. Windows verification pending. GD2d 3/3 passed. Next GD3b batch hierarchy operations.

## 2026-12-29 · GD2d · Isolated prefab stage and additive references

- [~] Prefab stage identity, dirty-owner park/restore, token-bound Save/Discard/Cancel and quit, atomic guarded save/variant delta, root authoring, stale interaction guard; optional live read-only staged scene references across documents without runtime union. Full phase Windows verification pending. GD2c all 3 Windows gates passed. Next GD3a editor visibility/locking/isolate.

## 2026-12-29 · GD2c · Atomic Save, External Change, Recovery

- [~] Versioned source fingerprints, staged sync/atomic publish, non-overwriting checked Save, conflict badges, compare/confirmed reload or copy, 30-second bounded project-specific recovery with explicit restore/delete; Windows verification after full phase code. No automatic merge or CAS guarantees. Next GD2d prefab stages.

## 2026-12-29 · GD2b · Native scene tabs, save all, close decisions

- [~] Entire GD2b phase implemented (tabs/New, exact Open, Save All, Save As exclusive creation, Close/Close Others/Reopen, explicit Save/Discard/Cancel and OS close). Verify full phase once after coding. GD2c atomic named saves, external conflict detection/recovery next.

## 2026-12-29 · GD2a.1 · Independent scene documents

- [~] Scene document ID, move-only detached Scene/History/Selection/CameraView, explicit open/switch/close inactive clean, safe Save As and OS-close guard, reset stale gestures. File > Scene Documents panel; native Windows actual route test pending. GD2b tabs/New/Save All/close decisions, GD2c external change recovery.

## 2026-12-29 · GD1c.2 · DPI and keyboard navigation

- [~] UI Scale presets and Preferences, relative to native DPI; compact palette and PgUp/PgDn; dock tab focus cycle through keymap. Windows egui injected DPI and persist/restore tests added, native CI pending. Physical multi-monitor QA remains. Next GD2a document identity/history.

## 2026-12-28 · GD1c.1 · Workspace presets and Scene Focus

- [~] Data-defined scene/game layouts, custom backup/restore, nonpersistent Scene Focus with keyboard toggle, explicit restore, no repeat; native egui regression added. Windows ZIP and paired qualification pending. GD1c.2 DPI/keyboard next.

## 2026-12-28 · GD1b · Searchable creation and Recent Assets

- [~] GD1b — Ctrl+Shift+N Create Node, Ctrl+Shift+A Add Component
  from registered templates/schema. Explicit confirmation and target/history
  preflight; no component/asset creation during search. Multi-selection
  component additions with required components in one Batch. Quick Open
  recent 20 successful resource opens, project-scoped user-local persistence,
  fresh identity validation, Clear Recent. Windows qualification pending.
  Next GD1c workspaces/DPI and keyboard polish.

## 2026-12-28 · GD1a · Command Palette and Quick Open

- [x] GD1a — Ctrl+Shift+P searches registered menu commands and effective
  shortcuts; Ctrl+O opens typed asset finder (t:scene/prefab/script/model).
  Native modal, deterministic ranking, arrows/Enter/Escape, single router
  dispatch, disabled reasons, exact asset identity and unsaved-scene guard.
  Scene opens; prefab edit never instantiates; other asset selects Inspector.
  Windows ZIP (427 tests), G0 and seven paired regressions passed.

## 2026-12-28 · GD0 / CRP2av native Group Center

- [x] CRP2av — Scene View Layout Group Center X/Y, absolute numerical
  target for union of indexed mesh bounds; translate selection as a group,
  preserve internal spacing/other transforms, ghost/Frame/Apply/Cancel,
  one Undo and explicit Save. Reject stale/invalid geometry and numerically
  unrepresentable placement. Windows ZIP/G0 and all seven actual Game View cases passed.
  GD1a Command Palette + typed Quick Open follows acceptance.

## 2026-12-28 · Godot-inspired Editor expansion

[Godot-inspired Editor roadmap](docs/GODOT_EDITOR_ROADMAP.md) (GD0–GD18) adds
a pinned upstream source and gap study, plus Windows-first staged authoring,
asset identity/import, 2D/3D tools, real Game View/debugging, scripting,
animation/UI, rendering, input/audio, export and extensions. Adapt workflows
to Rust/egui and Cocos V2 TypeScript; preserve Unity-style functionality and
existing phase IDs, not a Godot port. Planning only. Next GD0/CRP2av native
group-center placement, then GD1a command palette and typed Quick Open.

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

## 2026-12-21 · Managed Camera V2

- [x] CRP2b — execute world Sprite groups in Builtin WebGL2 queues with layer filters, Material overrides and stencil.
- [x] CRP2c — verified Sprite redraws before and after opaque/mask against real meshes. Exposed IDs 2 and 3.
- [x] CRP2d — bind one authored DEFAULT MeshRenderer with indexed .mesh and .mtl assets in Camera V2.
- [x] CRP2e — mixed authored scene, Before/After Opaque and stencil in initial and streamed captures.
- [x] CRP2f — shared static meshes and materials, per-owner release and rollback in managed Camera Play.
- [x] CRP2g — [opaque depth and reversed submissions](docs/OPAQUE_DEPTH.md) on overlapping shared meshes (2026-12-22).
- [x] CRP2h — [shared Mesh frustum culling and re-entry](docs/SHARED_FRUSTUM.md) with stable WebGL buffers (2026-12-22).
- [x] CRP2i — [orthographic Camera movement](docs/SHARED_FRUSTUM.md) across stationary shared meshes with verified return (2026-12-22).
- [x] CRP2j — [orthographic zoom](docs/SHARED_FRUSTUM.md) with fixed transforms, pixel width checks and restoration (2026-12-22).
- [x] CRP2k — [bounded wheel zoom](docs/SHARED_FRUSTUM.md) with culling, viewport change and reset checks (2026-12-22).
- [x] CRP2l — [drag panning with wheel zoom](docs/SHARED_FRUSTUM.md), capture cancellation and reset (2026-12-22).
- [x] CRP2m — [zoom at the pointer](docs/SHARED_FRUSTUM.md) with high-DPI pixel and world-point checks (2026-12-22).
- [x] CRP2n — [triangle picking after pan and zoom](docs/SHARED_FRUSTUM.md), owner highlight, drag suppression and deselection (2026-12-22).
- [x] CRP2o — [frame selection](docs/SHARED_FRUSTUM.md) with F or a button, recover culled owners and refit on resize (2026-12-22).
- [x] CRP2p — [Shift-click multi-selection](docs/SHARED_FRUSTUM.md) and combined bounds framing (2026-12-22).
- [x] CRP2q — [rectangle selection](docs/SHARED_FRUSTUM.md) with live preview and cancellation after pan, zoom and resize (2026-12-22).
- [x] CRP2r — [move a selection](docs/SHARED_FRUSTUM.md) with preserved offsets, focus and Escape rollback (2026-12-22).
- [x] CRP2s — [optional grid snapping](docs/SHARED_FRUSTUM.md) for group translation, with a live displacement guide (2026-12-23).
- [x] CRP2t — [X and Y movement constraints](docs/SHARED_FRUSTUM.md) with shortcuts, drag guides, grid snapping and cancellation (2026-12-23).
- [x] CRP2u — [arrow-key nudging](docs/SHARED_FRUSTUM.md) with axis constraints and grid steps (2026-12-23).
- [x] CRP2v — [undo and redo movement](docs/SHARED_FRUSTUM.md) with one step per drag or held arrow (2026-12-23).
- [x] CRP2w — [numeric XY offsets](docs/SHARED_FRUSTUM.md) with decimal validation, axis locks and one undo step per application (2026-12-23).
- [x] CRP2x — [world position](docs/SHARED_FRUSTUM.md) for one selected owner, absolute XY input, axis locks and undo (2026-12-23).
- [x] CRP2y — [group center](docs/SHARED_FRUSTUM.md) with a projected marker and absolute XY placement of the combined bounds in one undo step (2026-12-23).
- [x] CRP2z — [align selected owners](docs/SHARED_FRUSTUM.md) by world bounds on X or Y in one undo step (2026-12-23).
- [x] CRP2aa — [distribute selected owners](docs/SHARED_FRUSTUM.md) with equal gaps on X or Y, fixed outer edges and one undo step (2026-12-23).
- [x] CRP2ab — [set an explicit edge gap](docs/SHARED_FRUSTUM.md) on X or Y with a fixed edge or center for two or more owners (2026-12-24).
- [x] CRP2ac — [preview spacing and the fixed anchor](docs/SHARED_FRUSTUM.md) with projected mesh outlines. Escape cancels without changing history (2026-12-24).
- [x] CRP2ad — [frame the current and proposed layouts](docs/SHARED_FRUSTUM.md) on overflow with draft and history preserved (2026-12-24).
- [x] CRP2ae — [choose automatic or manual preview framing](docs/SHARED_FRUSTUM.md) per tab with explicit framing available in both modes (2026-12-24).
- [x] CRP2af — [export committed positions](docs/SHARED_FRUSTUM.md) for every viewer mesh owner as JSON v1 (2026-12-24).
- [x] CRP2ag — [import committed positions](docs/SHARED_FRUSTUM.md) from validated JSON v1 as one undoable viewer edit (2026-12-24).
- [x] CRP2ah — [native Editor layout preflight and one undoable import command](docs/SHARED_FRUSTUM.md) for identity-root static leaf mesh owners (2026-12-24).
- [x] CRP2ai — [native JSON chooser, path and drop input](docs/SHARED_FRUSTUM.md) with bounded read-only preflight (2026-12-24).
- [x] CRP2aj — [read-only Scene View layout ghost and explicit Frame Preview](docs/SHARED_FRUSTUM.md) (2026-12-24).
- [x] CRP2ak — [native Editor export of current authored layout JSON v1](docs/SHARED_FRUSTUM.md) with exclusive new-file output (2026-12-24).
- [x] CRP2al — [disk-backed Save Scene, cold reopen and managed artifact pixel qualification](docs/SHARED_FRUSTUM.md); OS-contained Play/Stop regression added (2026-12-25).
- [x] CRP2am — Windows-only Editor and saved-layout Play/Stop; preview packaging qualified by CRP2an (2026-12-25).
- [x] CRP2an — exact Windows Job descendant readiness, native Windows ZIP and G0/Camera V2 passed (2026-12-25).
- [x] CRP2ao — direct authored-scene launch, verified Windows packaged EXE/ZIP, G0 and Camera V2 passed (2026-12-25).
- [x] CRP2ap — native pivot Align/Distribute; Windows ZIP/G0 passed, native Align Y passed after CRP2aq dispatch repair (2026-12-25).
- [x] CRP2aq — explicit Gap X/Y, fixed anchors and dispatch repair; Windows ZIP/G0/actual Align and Gap passed (2026-12-25).
- [x] CRP2ar — indexed mesh Bounds X/Y, Windows ZIP (412 tests), G0 and actual saved silhouette gate passed (2026-12-25).
- [x] CRP2as — native indexed mesh Edge Gap X/Y; actual Windows silhouette gate passed in CRP2au (2026-12-28).
- [x] CRP2at — native Distribute Edges X/Y; asymmetric three-owner actual Windows silhouette gate passed in CRP2au (2026-12-28).
- [x] CRP2au — measured Camera viewport/crop projection, palette XY and asymmetric three-owner fixture; Windows ZIP (420 tests), G0 and six actual saved-layout replay cases passed (2026-12-28).

## CURRENT POLICY — 2026-12-05: new runtime only

[UNIFIED_RENDERING_CANVAS_VFX_ROADMAP.md](UNIFIED_RENDERING_CANVAS_VFX_ROADMAP.md) supersedes all earlier legacy-default/opt-in/dual-renderer/legacy-fallback and separate legacy Build/Preview requirements below. V2 only; no Legacy selector or runtime adapter. M4b's module-only build is an internal stage/diagnostic in target architecture, not a parallel user-facing mode. Replace synthetic game preview and old source-copy pipeline with real engine V2 host. N0–N6/P0–P9 engine and Editor 10.4/11.13–11.14/13.16–13.20/15.7/8.5/4.1 cover world SpriteRenderer, three Canvas modes (Overlay no camera), new CPU ParticleSystem and GPU VFX Graph with collision. Old code is reference until replacement tests pass, then remove obsolete paths; optional offline migration/backup, preserve new staged build rollback. WebGL2 CPU simulation explicit, GPU compute targets separately qualified; no silent fallback. Do not delete unrelated working APIs. Planning only, no new runtime/UI acceptance.


Feature log and plan. New here? Read `AGENTS.md`, then `docs/HANDOFF.md` (current state) and
`docs/ARCHITECTURE.md`. Keep this file current: tick items, add dates.

## Goal (from the person)
- An editor like Cocos Creator 3.8, written in **Rust** (eframe/egui), with **very strong
  custom-editor support**.
- Code must be SOLID, use patterns, clean architecture, data driven.
- **The editor is Rust; the game's core engine stays TypeScript** (Cocos engine). The editor
  reads TypeScript scripts (`@ccclass` / `@property`) and never re-implements game logic.
- Add **ScriptableObject (like Unity)** and bring in **Unity editor features**.

## Planned scope update — 2026-12-03
- [~] Phase 4.0 / Engine E5: M1 initial npm package management implemented 2026-12-03 (manifest, lock, restore, exact add/update/remove, background worker and Build panel); Rust tests not run. M2 resolver, M3 bundler and runtime parity pending.
- [ ] Phase 8 / Engine E6: real multi-platform game builds (Web, desktop, mobile, selected mini-game/HarmonyOS targets), target profiles, toolchain checks and packaging.
- Detailed roadmap: [docs/MODULE_AND_PLATFORM_BUILD_PLAN.md](docs/MODULE_AND_PLATFORM_BUILD_PLAN.md). Execution priority: E2 acceptance, module pipeline, real preview, asset import, platform build, then animation/extensions. This is plan-only; no new implementation or acceptance yet.

## Architecture rules (don't break these)
- Layers, dependencies point inwards: `domain` (pure data) ← `application` (commands/undo,
  selection, messages, use cases, ports) ← `infrastructure` (files, manifests, TS reader)
  and `extension` (custom-editor API) ← `presentation` (egui).
- Every scene edit is a `Command` through `EditorContext::execute` (undoable, mergeable drags).
- Features talk by **message name** (`ctx.post`), never by calling panels directly.
- Built-in features use the same extension API as third parties (`CoreExtension`).
- Data first: components, node templates, menus, shortcuts, asset types, layout, profile are
  JSON (`data/`, `extensions/*/package.json`). Rust only for behaviour that can't be data.
- See `EXTENSIONS.md` (how to write custom editors) and `MECHANICS.md` (values and sources).

## Toolchain
- See [docs/CI_AND_TOOLCHAIN.md](docs/CI_AND_TOOLCHAIN.md) for MSVC verification, Linux/X11 probe and machine-local GNU dlltool setup. No committed absolute path.
- Build: `cargo build --locked`. Tests: `cargo test --locked --workspace`.
- Check picture: `cargo run -- --screenshot shots/now.png [--select <node name | db://url>]`.
- CI baseline is not target acceptance until actual green runs. G0/E2 remain open.

## Done
- [x] 2026-11-30 Dock layout from data (original's layout-web.json format), resizable, tabs.
- [x] Hierarchy: tree, multi-select, rename, drag reparent/reorder, context menu, search.
- [x] Scene view (2D): grid, origin axes, pan/zoom, click/box select, Move/Rotate/Scale/Rect
      tools, snap with Ctrl, frame selection, drop images to create sprites.
- [x] Inspector: node transform, components with enable/menu (remove, reset, move, copy/paste
      values, paste as new), Add Component by category, multi-edit, pin, back/forward,
      asset inspectors (image preview, text preview, scene open).
- [x] Assets: tree, create folder/scene/script, rename, delete, drag to fields/scene.
- [x] Console (levels, search, collapse), History panel, Extension Manager.
- [x] Undo/redo for everything in the scene, save/open scenes (JSON).
- [x] Extension system: Rust traits (Panel, PropertyDrawer, ComponentEditor header/body/footer,
      AssetInspector, SceneDrawer, messages) + JSON-only extensions (components, templates,
      inspector layouts, simple-json panels, message actions, menus, shortcuts, store).
- [x] Sample JSON extension `extensions/enemy-editor`.
- [x] TypeScript script import: `@ccclass` components and `@property` fields (types, enums,
      min/max/range/slide/tooltip, arrays, asset/node refs, requireComponent, disallowMultiple).
- [x] ScriptableObject: TS classes `extends ScriptableObject` (or JSON `scriptable_objects`)
      become data-asset types; Assets > Create > ScriptableObject; Inspector edits save to
      `.asset` JSON; fields can reference them (`asset_type: "so:<Type>"`); TS runtime base
      `ScriptableObject.ts` loads them in the game.
- [x] Unity-style search filters `t:<type>` in Hierarchy and Assets.
- [x] Decompile pass: editor logic is not in the native exe (see MECHANICS.md, 0x140e61550).
- [x] `.gitignore`.
- [x] 2026-12-01 Dock: drag tabs to another group (tab or split left/right/top/bottom) or out to float;
      × close on every tab, middle-click close; long/many tabs shrink + ellipsize; ⋮ menu per group
      (Close Panel, Close Others, Float, Tabs in this group, Choose Panel, Reset Layout); layout saved per user.
- [x] Settings: Preferences + Project Settings windows built from data (`contributions.settings`
      pages/sections, extensible), Shortcuts window (rebind by pressing keys, unbind, reset, conflicts);
      saved to %APPDATA%/cocos-editor-rs (prefs, shortcuts, layout) and <project>/settings/project.json.
      Layers & tags live in Project Settings; the Inspector layer list uses them.
- [x] 2026-12-02 Engine lives OUTSIDE the editor: a folder `engine` beside the editor/project (own git repo),
      created by Developer > Set Up Custom Engine… (copies the installed Creator's engine sources without
      native/node_modules/caches + `editor-bridge/`). Bridge sources' single copy: `app/data/engine-bridge/`.
      Without a custom engine the installed Creator's built-in engine is used (read-only).
- [x] Engine button on the toolbar (Compile Engine): npm install + `npm run build:declaration` (or `build`) in the
      background, output in Console; warns when engine sources changed (fingerprint vs <project>/temp/engine-build.json).
- [x] Open Project in VS Code / WebStorm / custom (Preferences > Programs); double-click a .ts opens it.
      IDE API: <project>/tsconfig.json extends temp/tsconfig.cocos.json; temp/declarations/cc.d.ts references the
      engine's .d.ts (cc/env declared if missing); `engine-bridge/*` and `db://assets/*` path aliases.
- [x] Web preview opens the system default browser (Windows: https/http UserChoice ProgId → its open command),
      or Preferences > Programs > Browser path + args. (Before: `explorer page.html` used the .html association = Edge.)
- [x] ⋮ group menu is a drawn button sized to the tab bar (egui Popup::menu).
- [x] Build/preview pipeline (Build window, Ctrl+Shift+B): copies assets, transforms scripts, writes
      `build/web[-preview]/` with index.html + preview runtime; toolbar preview target Editor/Browser + ▶ (Ctrl+P).
- [x] Game panel (Unity Game view): design resolution, aspect presets, stats, play-in-editor with clickable buttons.
- [x] Build strips editor code: `// #if EDITOR … #elif/#else … #endif` (defines BUILD, WEB, DEBUG, PREVIEW + custom)
      and `if (EDITOR) {…} else {…}` / `if (!EDITOR)` blocks; line numbers kept.
- [x] `getComponent<T>()` (+ getComponents / InChildren): classes → `getComponent(T)`, interfaces →
      `getComponentByInterface(target, "T")` with a generated interface → classes registry.
- [x] Custom serialization: TS `@ccclass` classes `implements ISerializable` are nested object fields
      (also arrays) edited inline; engine side `deserializeValue` + `ISerializationCallbackReceiver`.

## Next — Unity editor features (in priority order)
1. [x] Undo/redo for ScriptableObject edits (`EditDataAsset` command in the shared history).
2. [x] Prefabs (2026-12-03): drag a node onto Assets (or Hierarchy menu > Create Prefab) -> `.prefab`; drag to
       instantiate (Hierarchy, Scene, Inspector button); blue instances; Inspector bar with override count, Select / Apply
       (updates other instances) / Revert / Unlink; all undoable. Prefab edit mode (2026-12-03): double-click a prefab or variant
       (or Inspector > Edit Prefab) opens it alone; Save writes the file; Exit restores the scene and its undo
       stack. A variant saves only changes against its immediate base. Nested prefabs (2026-12-03): saving or instantiating
       keeps an inner prefab link, and Apply on B rewrites plain host prefabs that embed B (one pass, no loop)
       then refreshes their scene instances. Per-property (2026-12-03): a field that differs from the prefab is
       drawn heavier; right-click Apply property / Revert property writes or restores that field only. Variant override list (2026-12-03): the asset Inspector lists each stored override (node, component, field) and can revert one; Apply still writes only the diff.
3. [x] Project Settings / Preferences / Shortcuts windows (2026-12-01). Next: physics layers matrix.
4. [x] Tags & Layers in Project Settings; Inspector Layer and Tag fields (node.tag) use them.
5. [x] Inspector Debug mode; TS attributes `@header`, `@space`, `@hideInInspector`, `@readOnly`, `@textArea` (2026-12-01).
       Still to do: `@executeInEditMode`-style previews.
6. [x] Asset fields: right-click > Locate in Assets (folders open, row flashes); node fields: Select in Hierarchy.
7. [~] Scene view: Gizmos menu toggles per component type done. Vertex snapping (V) implementation added 2026-12-03: nearest source/target world-space UITransform vertex pair, axis-constrained correction, 24 px radius, marker; existing gesture undo. Unit tests added, not run. Pivot/Center implementation added 2026-12-03 (shared gizmo origin, bounds center, Rotate/Scale position + TRS in one gesture, 4 geometry tests not run). Local/Global implementation added 2026-12-03: shared orthonormal gizmo frame for drawing/hit-test/gesture, move/grid/vertex snap and scale; 7 geometry tests added, not run. Camera Bookmarks implementation added 2026-12-03: named project camera center/zoom, save/restore/update/delete, validation and transactional SettingsStore write, 3 unit + 2 integration tests added, not run. Phase 2 implementation present; edge-only snapping and UI/build acceptance pending.
8. [~] Scene/Prefab exporter: 3.1 format contract and native fixture mapping done 2026-12-03; static check passed (5 fixtures, 51 objects, 8 components, 59 properties, 82 refs). See docs/SCENE_FORMAT_MAPPING.md. 3.2 strict native scene adapter implemented 2026-12-03: two-pass graph, typed mapping, remapped scene globals, explicit asset/class registry, opt-in Build output current.cocos.scene; legacy preview unchanged. Six integration tests added, not run. 3.3 native prefab/variant adapter implemented 2026-12-03: explicit flattening of materialized snapshots, dependency and override validation, shared graph/value encoder, PrefabInfo/CompPrefabInfo, opt-in native-prefabs output. Seven integration tests added, not run. 3.4/E2 cross-repo acceptance harness implemented 2026-12-03: Rust fixture generator exports SceneAsset, base prefab, flattened variant and manifest; engine browser smoke checks native deserialize, deferred UUID, script registration, instantiate and refs. Actual execution pending; no runtime pass claim.
8. [~] Game panel + web preview draw the scene (no game scripts yet). Next: run the real custom engine
       (engine/) in the web preview so TypeScript scripts execute; Pause/Step.
9. [ ] Export scenes to Cocos `.scene` format so the TS engine loads them directly.
10. [ ] Asset import settings (.meta) per type, labels, favorites in Assets.
11. [ ] Animation timeline editor; Curve and Gradient editors as property drawers.
12. [x] Hot reload: the project is re-scanned every 2 s; changed scripts are re-imported (new fields appear).
13. [ ] Editor windows from extensions as floating windows (egui viewports), not only docked.
14. [ ] Rust plugin loading at runtime (dylib or WASM) in addition to compiled-in extensions.

## Engine features (2026-12-03)
- ScriptableObject, ISerializable / ISerializationCallbackReceiver, getComponent<Interface> helpers and the scene format
  are ENGINE features: source of truth `cocos-shared/engine-features/` (crate cocos-shared; was `data/engine-features/`), synced into the custom engine as
  `<engine>/engine-features/` (imports rewritten to the engine's own modules) and re-exported from `exports/base.ts`,
  so games `import { ScriptableObject, ISerializable } from 'cc'`. Sync runs at editor start and before Build Engine.
- IDE: `temp/declarations/cc-features.d.ts` declares them in module 'cc' until the compiled engine's cc.d.ts has them.
- Builds route those 'cc' imports to `__generated__/EngineFeatures` so the built-in engine works too.
- The old `<engine>/editor-bridge/` folder is no longer used (the editor says so; delete it by hand).

## Dashboard + editor-only code (2026-12-01)
- Editor-only folders: any folder named `editor` (or marked with a `.editor-only` file, Assets "Editor-only folder"
  checkbox, "E" badge) is never built; build report lists them and warns when built code imports them.
- Unity-style editor API is an ENGINE feature (`cocos-shared/engine-features/EditorApi.ts`): `@customEditor(Cls)`,
  `@customPropertyDrawer(Cls)`, `@editorWindow(title)`, `@menuItem(path)` with declarative static `layout` / actions.
  The editor reads them from TS (`ts_scripts.rs parse_editors`) and registers them (`data_driven.rs apply_script_editors`,
  owner `scripts`, replaced on hot reload). Example: `sample-project/assets/editor/PlayerEditor.ts`.
- Open Project (in IDE) moved to Project menu. Preferences > Project Setup: script editor, WebStorm / VS Code files,
  excluded folders, raise WebStorm file limit.
- WebStorm no auto-import / completion inserting only the name: cc.d.ts (3.3 MB) > JetBrains code-insight limit
  (2500 KB). Update API writes `idea.max.intellisense.filesize=5000` into `%APPDATA%/JetBrains/*/idea.properties`
  (backup `.cocos-editor.bak`); restart WebStorm. Not verified inside WebStorm.
- Dashboard (now crate `dashboard/`, `cargo run -p cocos-dashboard`): projects list (engine per project, open, reveal, remove),
  New Project from `dashboard/data/templates.json`, Engines tab (built-in Creator engines, add/create custom engine).
  No sign-in. List saved in `%APPDATA%/cocos-editor-rs/dashboard.json`.
- The editor only opens projects via the Dashboard: `cocos_editor_rs --project <dir> --engine <dir>`; started
  without `--project` it starts the Dashboard and exits (the small gate window only appears if dashboard.exe is missing). Engine choice/customisation lives in the Dashboard;
  the editor's Engine button still Updates API for IDE and Build Engine.

## Inspector / Hierarchy polish (2026-12-01)
- Scripts dragged onto a Hierarchy row (or a node in the Scene view) add their component; onto empty space they
  make a new node named after the class (`EditorContext::drop_script`, one undo step).
- Add Component is a popup that stays open on inside clicks (`PopupCloseBehavior::CloseOnClickOutside`): search
  box focused, categories when empty, flat list when searching, Enter adds the first match.
- Reference fields use `presentation/object_field.rs` (Unity ObjectField): icon + name + type, `None (Type)`,
  highlight for a compatible drag, red border + reason + no-drop cursor otherwise, target button opens a search
  picker (rows virtualised, list built only while open), click pings (asset in Assets, node in Hierarchy),
  double-click selects a node. Component-typed fields (`PropertySchema.component_type`) only take nodes with it.
- Prefab Variants: file `__type__: "prefab-variant"` with `base` uuid + `overrides` (per base node: fields,
  component props by (type, nth), added/removed components; added subtrees; removed nodes) — `domain/prefab.rs
  diff_prefabs / apply_overrides`, `context.rs resolve_prefab` (chains, loop guard). Create from the Assets menu,
  the prefab Inspector, the Hierarchy Prefab menu, or by dropping an instance into Assets (Original vs Variant
  dialog). Apply on a variant writes only its overrides; a base Apply updates instances of its variants too.
- Drag and drop trap: egui's `dnd_release_payload::<T>()` takes the payload BEFORE checking its type, so checking
  NodeDrag first threw away a dragged prefab. Every drop target uses `presentation/dnd.rs released::<T>()`.
  `tests/ui_drag.rs` drives the whole editor headless (`EditorApp::draw`) and checks real drops.
- Sample prefabs in `sample-project/assets/prefabs/` (Slime, Coin, Big Slime = variant of Slime); also in the
  Dashboard's 2D Sample template (regenerate with `node tools/make-templates.js "$(pwd)"`; prefabs with `tools/make-prefabs.js`).
- Dashboard: double-click a project card opens it; trash icon (drawn, no font glyph) removes it from the list;
  ⋮ menu has Open / Show in folder / Remove.
- Dirty flag: History tracks a state id per step; undoing back to the saved/loaded state is clean again.

## Three repositories (2026-12-02)
- [x] Split and pushed: editor + `cocos-shared/` → cocos-editor-rust, Dashboard → cocos-dashboard-rust
  (depends on `../app/cocos-shared`), engine → cc-engine-custom. Editor and Dashboard never depend on
  each other. Layout and contract: `docs/REPOS.md`.
- Dashboard: Engines → Editor program (typed path, or found beside it / in `../app/target`).

## Known limits / decisions
- Scene view is 2D only (original's 2D mode); 3D objects show as icons.
- Theme colours, zoom curve, W/E/R/T keys, history limit are estimates (see MECHANICS.md).
- The original's editor scripts are protected (.ccc); they were not decrypted.

## Build notes
- Output: `<project>/build/web` or `build/web-preview` (replaced on each build), `build-report.json` inside.
- Scripts are written as transformed TypeScript for the engine's compiler; the editor does not
  compile TS (no tsc dependency). Release builds drop `#if DEBUG` regions.
- Preview in Browser opens `index.html` (works from file://, scene data embedded).

## Comprehensive roadmap expansion (2026-12-03)
- [ ] G0: reproducible toolchain/CI and actual Phase 1–3/E2 acceptance.
- [ ] Phase 9–17: workbench/recovery, 3D authoring, 2D/UI, full animation, materials/lighting/VFX/terrain, gameplay, profiler, SDK, production workflow. Phase 5.4–5.6 asset database/importers/bundles. Detailed task IDs, cross-repo dependencies, acceptance: [docs/EDITOR_CAPABILITY_ROADMAP.md](docs/EDITOR_CAPABILITY_ROADMAP.md). Planned only; full 3D no longer out of scope.

- [ ] URP-inspired rendering refinement (2026-12-03): Phase 13.5–13.10, 11.4, 15.4 paired Engine R0–R11. [Rendering tools roadmap](docs/RENDERING_TOOLS_ROADMAP.md). Planned only; legacy E2 remains.

- [ ] Phase 9.6 / E8.2-S SerializeReference and SerializeRecord (S0–S7): [serialization roadmap](docs/SERIALIZATION_ROADMAP.md). Planned only, preserve legacy by-value data and require actual native load/clone tests.

- 2026-12-03 M3: staged Build/Browser Preview output with exclusive destination lock and rename rollback (new tests pending CI). Prior semantic preflight CI 47138436436 accepted. Worker/cancellation, target compile and native runtime remain pending.

- 2026-12-03 M3: background Build/Browser Preview worker, phase progress and cooperative cancellation before publication, fallible asset walk. CI pending; target compilation and native runtime remain pending.

- M3 direct semantic Node child cancellation and deferred window close during build; previous combined worker/staging CI 47146402930 accepted, new CI pending. Module resolver/target compile next.

- 2026-12-04 M2a: standalone Web resolver candidate API, 3 local tests PASS. Prior cancellation/shutdown CI success 47152720497. Module graph/bundler/runtime acceptance pending.

- 2026-12-04 M2b: AST graph and deterministic SCC baseline, 4 local tests PASS. Capability validation and M3 bundler next, no Build/runtime activation.

- 2026-12-04 M2c: opt-in Web capability checks and dependency chain, 4 local tests PASS; prior M2a/M2b CI accepted. M3 next, full M5/runtime pending.

- 2026-12-04 M3a: pinned graph-backed Web bundler and four execution/negative tests written; local npm DNS blocked, CI pending. Previous M2c CI accepted. Typecheck/transform/bootstrap and runtime acceptance next.

- 2026-12-04 M3b.1: strict checked Web bundle and explicit declaration roots, local TS smoke PASS, full CI pending. Prior M3a CI accepted; conditional preparation/compiler-aware transforms next.

- 2026-12-04 M3b.2: conditional source overlay, strict nested grammar, 4 local tests PASS; new bundle execution CI pending. Prior M3b.1 CI accepted. ComponentQuery lowering and generated bootstrap next.

- 2026-12-04 M3b.3a: standalone compiler-aware query lowering, three local fixture tests PASS; repository CI pending. Prior conditional CI accepted. Registry/bootstrap integration next.

- 2026-12-04 M3c.1: standalone deterministic persistent-ID registry, 3 local tests PASS; analyzer integration CI pending. Prior ComponentQuery CI accepted. Bootstrap next.

- 2026-12-04 M3c.2a: explicit generated runtime bootstrap, 3 local tests PASS; actual shared-codec fixture CI pending. Prior registry CI accepted. Virtual sources, post-transform graph/checker and integration next.

- 2026-12-04 M3c.2b: virtual generated module overlay and checked pre/post-lowering Web bundler, 3 local graph/checker tests PASS; actual bundle CI pending. Previous bootstrap CI accepted. Target-scoped semantic freshness and entry orchestration next.

- 2026-12-04: M3c.2b Windows acceptance regression fix, CI pending. Prior host/Linux succeeded, Windows failed. M3c.3 pending.

- 2026-12-04 — M3c.2b virtual lookup alias fix, 2 local tests PASS; Windows CI pending. Target-scoped analysis/fingerprint not started.

- 2026-12-04 M3c.3a: target-scoped analysis and fingerprinted compilation API; prior Windows fix CI accepted, new tests added/CI pending. ID persistence, cache and staged Rust adapter remain pending.

- 2026-12-04 M3c.3b.1: single-result in-memory Web cache with accepted-ID keys and observed-input replay; 3 local policy tests PASS, real bundle CI pending. Prior analyzed Web CI accepted. Staged host CLI and ID persistence next.

- 2026-12-04 — M3c.3b.2a staged compilation CLI and manifest hashes; 3 local policy tests PASS, actual child-process CI pending. Previous cache CI accepted. Rust manifest consumer/ID persistence next.

- 2026-12-04 — M3c.3b.2b Rust manifest verifier, 3 unit tests and actual Node-stage contract test added; CI pending, local Rust unavailable. Prior CLI CI accepted. Process adapter, ID persistence and publication next.

- 2026-12-04 — M3c.3b.2c shared host process adapter and explicit persistent ID reservation implemented; actual Node CI tests pending. Prior Rust verifier CI accepted. M4/M6 output integration next.

- 2026-12-04 — M4a standalone staged Web module publication, ownership guard and output receipt, actual Node fixture CI pending. Previous process adapter CI accepted. M4b opt-in worker configuration/engine loader follow-up.

- 2026-12-04 — M4b opt-in module-only worker and panel, application DTO/report, tests added, CI pending; prior M4a passed. M5 runtime host/engine acceptance next.


- [ ] 2026-12-05: custom shader/renderer SO assets, programmable features, UIEffect + Composite UI and Shader Graph. See [RENDERING_TOOLS_ROADMAP.md](docs/RENDERING_TOOLS_ROADMAP.md) and engine R12–R20. M4b accepted; M5 host/asset/real-render gate before runtime features. Planned only.


- [ ] 2026-12-05: Rendering V2 / URP-style Light2D. 
## Rendering V2 and Light 2D (2026-12-05)
[LIGHT_2D_AND_RENDERING_V2_ROADMAP.md](LIGHT_2D_AND_RENDERING_V2_ROADMAP.md) controls new Editor 13.14–13.15, 11.7–11.12, 5.8, 15.6, 8.4 paired engine V0–V5/L0–L10 (R7/E10.1 refinement). Owner permits high-level engine renderer rebuild after ADR/real baseline; no duplicate Rust game renderer. Keep legacy projects and explicit migration/rollback. ScriptableObject Renderer2D settings, Light2D/ShadowCaster2D inspector and gizmos, normal/mask/emission import, tilemaps, pixel-perfect, Shader Graph and real lighting debugger. M5/E3/E7/R0 first; V1/R12a/R13a then L0/L1 + 13.14/11.7 vertical slice. No implementation or GPU/UI acceptance in this planning session.


## Runtime systems and content delivery refinement — 2026-12-05
[RUNTIME_SYSTEMS_AND_CONTENT_DELIVERY_ROADMAP.md](RUNTIME_SYSTEMS_AND_CONTENT_DELIVERY_ROADMAP.md) adds PS/TX/IN/CP paired work: Unity-style Particle modules and UI particle output, TextMeshPro replacing game Label/RichText, Input Actions/PlayerInput/UI, Content Groups/address/labels/external packages and signed content + permitted gameplay patch pipeline. CP5 replaces single ESM artifact limitation with package/chunk graph and registry/ABI contracts; restart activation default, live module swap opt-in later. Explicit target policy, no legacy runtime, no auto deploy/release. Planned; real M5/E3/E7/N2 gates before acceptance. Engine plan commit f720a9fdb99e26ea92dda38782f0715508023f6e.


## Feature Clipping / Web-Mobile-PC target refinement — 2026-12-05
[FEATURE_CLIPPING_AND_PLATFORM_ROADMAP.md](FEATURE_CLIPPING_AND_PLATFORM_ROADMAP.md) pairs FC0–FC8 with Editor 8.10–8.13-FC/5.11-FC/15.9-FC. Engine de4cf43 implements planning-only FC0a feature catalog and dependency resolver, 5/5 local tests passed (exact remote blobs verified); no physical clipping yet. Engine-owned catalog, discovered roots and preserve declarations for serialization/reflection/DLC, explicit target/backend/ABI/policy and actual device gates, measured size reports. M5/E3/E7 real runtime critical path; no legacy fallback, unsupported/untested target errors, no automatic release/deploy. Editor plan only.


## Shader pre-compilation and cross-bundle warmup — 2026-12-05
[SHADER_PRECOMPILATION_ROADMAP.md](SHADER_PRECOMPILATION_ROADMAP.md) pairs SP0–SP8 with Editor 13.22/13.23-SP, 8.14/8.15-SP, 5.12-SP and 15.10-SP. Engine b7ce6e3 implements planning-only SP0a package closure, boot/on-demand shader variant dedup, feature/target rejection, stable hashes (5/5 local tests, exact blobs verified). Actual offline compilation, GPU PSO warmup, late-load remote bundle activation, signed manifests, feature clipping and hot-update integration remain planned. No legacy fallback, no code/release/deploy in Editor. M5/E3/E7 critical; SP0b actual descriptor/evidence next.

- 2026-12-06 — SP1b.3d.2b visual preparation mode templates, dynamic flags and UI mask stages; structural editor and two unit regressions implemented, CI/GUI pending. Incremental verified batch reuse, richer context layout editor and cross-bundle delivery remain open. See [shader roadmap](docs/SHADER_PRECOMPILATION_ROADMAP.md).

- 2026-12-06 — SP1b.3d.2c visual material renderer context with typed layout/attachment checks, three unit regressions, CI/GUI pending. Incremental batch reuse and cross-bundle delivery remain open.

- 2026-12-06 — SP1b.3d.3a receipt-pinned exact incremental shader batch reuse, worker/UI and mixed/tamper integration regressions; CI pending. Cross-catalog content-local reuse and delivery remain open.

- 2026-12-06 — SP1b.3d.3b cross-catalog byte-identical request reuse, fresh provenance and Engine verification; CI pending. Persistent trust/cache, cross-bundle packaging and runtime remain open.

- 2026-12-06 — SP1b.3d.3c persistent per-project machine-local trusted receipt, restore on Editor start, atomic receipt replacement and tests; CI pending. Cross-bundle manifest/delivery and historical content cache remain open.

- 2026-12-06 — SP3a shader delivery manifest, package closure and deduplicated object exporter/verify CLI; CI pending. Next per-package object closure, delta manifests, Editor UI and runtime loading.

- 2026-12-06 — SP3b per-package content-addressed shader inventories and verified whole-store delta CLI; CI pending. Next Editor delivery UI, scoped transfer/signed manifests and runtime loader.

- 2026-12-06 — SP3c Shader Delivery Build Window and worker integration, package/delta report, CI pending. Next scoped transfer planner, signed manifests and runtime loader.

- 2026-12-06 — SP3d scoped shader transfer and partial verified cache planner, CLI/UI, CI pending. Next signed delivery manifest and runtime loader/activation.

- 2026-12-06 — SP3e.1 fix SP3d on-demand fixture test, host detached Ed25519 signing and strict external key policy; CI pending. Next signed manifest-only runtime loader and durable anti-rollback.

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


## PH2d.5.3c.4d.1b — TCP connection diagnostics (2026-12-09)
Editor fdb251d Verify 48264889903 failed actual Chromium Linux gate again (accepted=0, HTTP status counts={}, response losses=0); 158 Linux Editor workspace tests, Windows and host-tools passed. Engine 6bb2fec feature/native and Dashboard 7ea4e74 G0 both passed. Add saturating numeric connection diagnostics to the bounded Rust listener: accepted sockets, complete heads, raw-limit rejections, abandoned heads, expired heads, current pending count; retain counters after closure. Include snapshot in actual Chromium test failures and add real loopback regression for silent/expired/EOF/valid/oversized heads. No request metadata, credentials, addresses, logs or payload retention; no relaxation of deadlines, authentication or gate assertions. Counters are observational, not a proof of browser delivery; terminal close may discard pending sockets without classifying them. Root cause remains unknown; next CI determines whether Chromium never connects or heads are abandoned before response. Compiled WASM producer still gated. No new dependency, Engine/Dashboard code change, tag or release. Local Rust execution not performed; new CI pending.


## PH2d.5.3c.4d.1c — Deterministic browser launch failure teardown (2026-12-09)
Editor 18a6754 Verify 48272264294 Linux failed in workspace tests before actual Chromium gate; new connection diagnostics regression passed (158 passed, 1 failed, 19 ignored). The failing missing_page_and_spawn_failure_fail_closed test inferred ownership from a TCP connection to an already released ephemeral port. Reuse by another listener or transient descriptor inheritance is possible; exact cause not established. Make browser launcher explicitly close its own server on PrivateDebugChild launch error, before returning; preserve public consuming launch and RAII. Replace racy post-drop numeric port probe with direct test-only owned-resource inspection before poll can perform cleanup; actual silent TCP connection verifies pending socket cleanup, closed status and empty session. Keep missing-page/public spawn-error assertions. No deadlines, admission, protocol, Engine pin, dependencies or release changes. Host-tools passed, Windows still running at inspection; Linux failure confirmed before this push. Engine 6bb2fec and Dashboard 7ea4e74 CI passed (Dashboard Linux 8 tests). New CI pending; local Rust execution not performed. Next inspect actual Chromium connection counters if workspace tests pass; compiled WASM producer remains gated. No tag/release.


## PH2d.5.3c.4d.1d — Independent Chromium asset execution gate (2026-12-09)
Editor c192d11 Verify 48274410233 Windows/host-tools passed; Linux 160 Editor tests passed including explicit teardown and diagnostics, both Node gates passed. Actual Chromium gate failed: accepted frames=0, HTTP statuses={200:1}, TCP accepted/completed=1/1, no rejected/abandoned/expired/pending heads or response losses. One successful server-side HTTP write does not establish browser receipt, root path, module execution or CDP readiness. Add required credential-free actual_chromium_preview_assets Linux test using production Rust asset table/listener and isolated explicit Chromium headless --dump-dom: root HTML -> runtime ES module -> dependency ES module -> static DOM marker; assert exact three 200 responses, zero losses, marker and unchanged empty debug session. No private bootstrap or actual Engine code in this diagnostic gate; fixed unused test token, no credential in argv or page; nonsecret loopback URL only. Bounded 8s child deadline, sampled 64KiB stdout file limit and bounded read, no raw DOM/error output, RAII direct-child cleanup/profile directory, no process-tree guarantee. Run both asset and original real Engine/private-pipe gates even if either fails; preserve both exit statuses. No production runtime change, deadline relaxation, wire change or dependency. Local Chromium baseline probe in sandbox timed out even with ordinary Python HTTP server; no local Rust toolchain, no claim of test pass. New CI pending; next compare asset gate and actual roundtrip diagnostics, then compiled WASM preview. No Engine/Dashboard changes, tag/release.


## PH2d.5.3c.4d.2a — Trusted compiled preview staged-file snapshot (2026-12-09)
Editor 3b2c376 Verify 48277056686 passed all jobs, 160 Linux Editor tests and both actual Chromium gates (asset smoke and Engine private-pipe roundtrip). Earlier intermittent failure root cause not proven. Engine 6bb2fec gates passed. Add PreviewAssets::from_staged_directory for explicit relative inventory of trusted completed build files: index.html maps only to /, exact validated paths, precheck duplicate/count/root, regular files/directories only, reject symlinks in listed path, canonical containment, bounded reads under existing 32 MiB/file and 128 MiB total limits, typed errors without raw paths, fixed MIME for JS/MJS/WASM/scene/prefab etc. Snapshot before bind; no live disk lookup/automatic directory scan or secret-bearing asset. Caller owns build provenance, digest verification and stable non-hostile staging tree; metadata checks are not race-free sandboxing, hardlink prevention or content authentication. Add inventory regressions incl UNIX symlinks and update actual Chromium asset smoke to read staged files then delete tree before launching, proving snapshot delivery. No actual compiled Engine producer or WASM simulation in this test; next build the explicit Engine compiled fixture and qualify real solver capture through Rust listener. No deadlines, credential/wire, dependency, legacy preview or Engine pin changes. Local Rust tests not run; new CI pending. Dashboard Linux render dependency addressed separately; no tags/releases.


## PH2d.5.3c.4d.2c — Compiled preview inventory and actual Rust receiver gate (2026-12-09)
Editor baf9721 Verify 48281215435 passed all jobs; Dashboard 911c89b Verify 48280894918 passed. Engine 79c3e03 native Windows/Linux, feature plan, compiled WASM private-pipe Node oracle and scene gate passed in 48291343557; existing Rust export step still running at inspection. Add PreviewAssets::from_compiled_preview for Engine v1 inventory.json + assets/ layout, strict serde fields/version, regular file/root checks, 3 MiB inventory cap/bounded read, reuse existing validated staged snapshot and file/total/count budgets. Inventory remains outside HTTP assets; not signature/hostile filesystem protection. Add parser regressions for malformed/version/unknown/duplicate fields and files/size. Add ignored actual_compiled_wasm_chromium_roundtrip using real staged Engine output, existing private launcher/host probe and Rust receiver: sequence 1/2/3, 22 lines each first two (16 collider, 4 AABB, 2 dynamic origin), Y decreases, empty replacement, zero response losses, idle expiry and graceful stop. Shared test-only stop guard reused. Explicit env COCOS_COMPILED_DEBUG_PREVIEW, COCOS_PHYSICS_DEBUG_ENGINE_ROOT, COCOS_PHYSICS_DEBUG_NODE, COCOS_TEST_CHROME; Engine CI must pin this Editor revision and invoke test after actual staging/oracle, not silently skip. No producer build in ordinary Editor workspace, no production Play Mode/worker/UI, no timeout/auth/protocol changes. Local Rust tests not run; new Editor CI pending; compiled Rust cross-repo gate pending wiring/actual CI. No tags/releases.


## PH2d.5.3c.4e.1 — Shared browser debug worker mailbox (2026-12-09)
Engine 2bb2067 Verify 48292360640/48292360513 passed all gates, including actual_compiled_wasm_chromium_roundtrip (4.97s). Editor c758472 Verify 48292237723 Windows/host-tools and 164 Linux unit tests passed; actual_engine_chromium_roundtrip passed; independent actual_chromium_preview_assets failed before any TCP accept (served=0, lost=0, accepted=0 at 8s). Cause unknown; retain required gate and timeout, no claim full Editor green. Add PhysicsDebugWorker::start_browser and start_compiled_browser reusing native mailbox, cancellation, panic containment and terminal publication; compiled inventory read, bind/credentials/launch/poll happen on worker. Publish latest Arc frame only after local 204 write; empty frames remain Connected; active expiry or clean child exit after a frame -> Disconnected, initial expiry/early exit/server errors/closed/lost debug ACK -> typed failure; cancellation clears geometry. Four real HTTP subprocess lifecycle tests plus shared native tests. No queue, UI thread socket/process waits, public protocol/default/dependency changes. Cancellation around snapshot reads, not hard real-time file I/O; RAII closes listener and reaps direct child only, no production browser grandchild/profile cleanup guarantee. Do not wire into production Play Mode yet. New Editor CI pending; local Rust execution not performed. Next fix/diagnose independent asset smoke instability and qualify actual Chromium worker with graceful host shutdown before UI integration. Dashboard 911c89b passed; no Engine/Dashboard changes or release/tag.


## PH2d.5.3c.4e.2 — Clone-safe worker errors and managed browser shutdown (2026-12-09)
Editor 77d2c8c Verify 48343848796 Windows/Linux compile failed E0277: PreviewAssetError, BrowserDebugLaunchError, BrowserDebugServerError lacked Clone needed by snapshot status. Add Clone to value-only error enums, regression covering all browser failure variants. Engine 2bb2067 and Dashboard 911c89b CI passed. Add opt-in trusted host final stop-marker path argument, owned RunDirectory, close receiver before writing empty marker, wait at most 6s for successful direct child exit, typed stop errors, direct-child RAII fallback and best-effort on unwind; no marker contents or credentials served. Existing unmanaged launch unchanged. Worker managed browser/compiled entry points reuse mailbox, clear while stopping and publish terminal after shutdown. Add explicit ignored actual_browser_worker_managed_roundtrip using existing pinned Engine Chromium CI fixture (host accepts marker already); wire next after compile gate or run explicitly, not executed in ordinary workspace. Production Engine CLI does not yet accept marker, no process-tree proof, no hard deadline on OS kill/reap, no hostile local filesystem boundary. Independent asset smoke no-connection failure remains unresolved; do not disable gate. Local Rust tests not run; CI pending. No dependencies, protocol/default changes, Engine/Dashboard changes or release/tag.


## PH2d.5.3c.4e.3 — Required actual Engine managed browser worker gate (2026-12-10)
Editor 8c27501 Verify 48354549249 Windows/host-tools and 169 Linux workspace tests passed; native/Chromium physics roundtrip passed; credential-free asset smoke failed again before TCP accept (0 accepted at 8s). Root cause unresolved; preserve gate and deadlines. Pin Engine 67c7546d012ae418831ae8fec06b98e26bd57aac (new real CLI optional stop-marker contract, Engine CI pending) for Windows/Linux debug gates. Replace CI-only host wrapper in actual_browser_worker_managed_roundtrip with actual Engine CLI, validate mirrored stop contract, observe connected sequence 2 empty frame and explicit Stopped after graceful host exit; test-only join guard on unwind. Run this gate even if either existing Chromium gate fails; require all three statuses zero. No fallback or retries. Existing compiled WASM -> Rust receiver gate passed on Engine 2bb2067; managed worker test here still uses source-staged Engine browser peer, not compiled WASM. Next qualify managed compiled worker with real solver and resolve independent asset startup flake before production UI integration. No local Rust/Chromium execution, new CI pending; no dependency, authentication/deadline change or process-tree guarantee, no release/tag. Dashboard unchanged.


## PH2d.5.3c.4e.4 — Actual compiled WASM managed worker gate (2026-12-10)
Editor cf7eb2e Verify 48359588727 passed all jobs, 169 Linux unit tests and all three required Chromium gates (asset smoke, receiver roundtrip, managed Engine CLI worker). Engine 67c7546 feature/native/WASM 48359446790/48359446854 passed, including stop-marker validation and compiled Rust receiver; Dashboard 911c89b passed. Previous asset startup instability root cause not established; keep all gates. Add explicit ignored actual_compiled_browser_worker_managed_roundtrip using the actual compiled preview directory, start_managed_compiled_browser, real Engine CLI and mirrored stop contract. Share browser test command builder and join guard. Check observed sequences monotonic and within 1..3; if nonempty samples observed, require 22 lines and 16/4/2 role counts, motion comparison if both observed; sequence 3 empty Connected mandatory, then request stop, Stopped/empty/no sequence and join. Any observed retained nonempty Arc remains valid after replacement and join. Latest-only observer can skip early frames; direct Rust receiver gate remains required for every frame/motion (do not weaken it). Engine CI must pin this Editor and run compiled worker gate using exact staged output; no source stripping or extra solver build. No production UI/Play Mode changes, no new dependencies, no process-tree proof, no local Rust execution, new CI pending. No tags/releases.


## PH2d.5.3c.4f.1 — Shared read-only Physics Debugger ViewModel (2026-12-10)
Editor 42b43ea Verify 48363774183 and Engine 6bf11cb native/WASM 48363865789 still running at inspection (Engine native Windows/Linux and feature plan passed, managed compiled gate pending; Editor host-tools passed); Dashboard 911c89b passed. Develop independent presentation-only slice on feat/physics-debugger-view-model to avoid cancelling main CI. Add PhysicsDebuggerViewModel with five grouped display layers covering all seven wire roles, independent visibility toggles, per-layer/total/visible line counts, filtered borrowed iterator over immutable worker Arc, visible game-unit bounds, status/sequence. Only connected snapshots with sequence render; empty frames preserve Connected; missing snapshot clears projection conservatively (may briefly flicker on lock contention), explicit clear on stop/session switch retains settings. No cross-session sequence check, no allocation of filtered geometry, no egui/window/overlay/production launch or IO. Unit regressions for role mapping, shared geometry, filters/bounds, missing/terminal/empty frames and session replacement. All layers enabled by default. Branch pending merge after main gate and branch verification; no local Rust execution or CI claim. No dependency, protocol, Engine/Dashboard change or tag/release. Next merge after acceptance and add read-only debugger window and viewport projection.


## PH2d.5.3c.4f.2 — Independent physics debugger viewport and egui window (2026-12-10)
At inspection Editor main 42b43ea Verify 48363774183 Linux/host-tools passed, Windows running; Engine 6bf11cb native Windows/Linux/feature passed, WASM direct receiver in progress, managed gate pending; Dashboard 911c89b passed. Draft PR #1 eb91e73 Verify 48364548317 still running. Continue same feature branch (supersedes branch PR CI, does not cancel main gates). Add pure f64 DebugViewport: Y-up world to Y-down screen, per-tick pan, cursor-anchored bounded zoom, fit visible bounds with padding/degenerate handling, clip segments before f32 paint, invalid input guards. Add reusable egui PhysicsDebuggerWindow show/ui with five visibility toggles/counts, show/hide all, status/sequence/visible counts, fit/reset and mouse navigation, layer colors, distinct no-frame/empty/hidden messages. Caller owns worker and ViewModel polling; window is NOT registered in app/workbench, no menu, no production launch or Scene overlay. Four camera math unit regressions and one status-label test; no actual GUI acceptance/local Rust toolchain. Branch CI pending; do not merge until compiled worker and PR gates accepted. No dependency, wire, Engine/Dashboard or release changes. Next wire controlled read-only app entry, lifecycle and headless UI tests; then Scene overlay.


## PH2d.5.3c.4f.3 — App-owned runtime debug session and registered panel (2026-12-10)
Engine 6bf11cb native/WASM 48363865789 and feature 48363865849 passed including actual compiled managed worker. Editor main 42b43ea Verify 48363774183 passed all jobs. Draft PR #1 4ef707d Verify 48365575224 Linux 177 unit tests passed, actual receiver and managed worker passed; independent asset smoke failed before TCP accept (0 accepted/8s); Windows running at inspection. Keep PR draft, do not disable gate. Add PhysicsDebugSessionOwner and presentation extension registered at composition root: Window > Physics Debugger floating/dockable panel via existing registry/message router, shared owner/model, panel open/close does not launch or stop runtime, explicit Stop button, no persisted commands. EditorApp::attach_physics_debug_worker accepts only an already-started trusted worker explicitly, rejects screenshot/closing/owned worker; no default launch integration. Poll latest snapshot every app tick even when hidden, 50ms repaint while active, join only when already finished and retain terminal state; normal close defers both build and debug cleanup. Fix generic floating panel reopen duplicate docked instance. Two owner unit regressions; actual UI pointer/menu tests and Scene overlay next. No local Rust/GUI execution, feature branch CI pending, main unchanged, no production Play Mode, process-tree guarantee or release. Dashboard 911c89b passed previously. No dependencies/tags/releases.


## PH2d.5.3c.4f.4 — Headless debugger UI acceptance and independent asset probe diagnostics (2026-12-10)
Engine main 6bf11cb and Editor main 42b43ea full CI passed; PR #1 5c7927d Verify 48367482537 Windows/host-tools and 179 Linux unit tests passed, including both session owner tests. Actual Engine receiver and managed worker passed; independent credential-free asset smoke again failed before TCP accept (0 accepted, 8s). Add actual egui pointer-driven debugger view test (layer checkbox, Fit, Reset, Hide/Show all, disabled Fit, empty Connected replacement) and app-shell Window menu pointer test plus routed open/close/reopen requests, idle owner and unchanged history. Test-only widget rect capture follows existing physics matrix harness. App test uses isolated temporary project/screenshot test mode; no actual runtime launch, no OS window, no real close-button pointer or attached-worker UI stop acceptance yet. Capture credential-free Chromium asset probe stderr on failed exit/deadline/DOM marker; reuse bounded 16 KiB diagnostic reader and sampled 1 MiB file budget, keep all timeout/response/marker checks and no retries. Do not log credential-bearing host stderr. Root cause not yet confirmed, no claim fix. Continue draft PR feature branch, new CI pending, no local Rust/GUI run, no dependencies or main/Engine/Dashboard changes, no tag/release. Next inspect stderr and UI test results, then shared Scene overlay.


## PH2d.5.3c.4f.5 — Explicit credential-free asset navigation and opt-in Scene runtime overlay (2026-12-10)
PR #1 7fa8463 Verify 48452186408 Windows/host-tools and 181 Linux unit tests passed including both actual pointer UI tests; actual browser receiver and managed worker passed. Asset smoke failed before TCP accept at 8s; captured stderr shows D-Bus address errors, not proof of causation. Replace dump-dom implicit startup with separate credential-free Node CDP probe using pinned Engine private pipe utility (not bootstrap host); explicit create/attach/navigate, DOM marker read, bounded diagnostics and direct child cleanup. Direct proxy disabled only for loopback CI fixture. Retain 8s Rust observed readiness, 3 exact GETs, no lost responses, no frame, DOM marker and output budgets; separate up to 3s cleanup allowance, no retry. Node CDP deadline 8s. No claim fix until CI. Add opt-in Scene Gizmos > Runtime physics overlay default off via composition-root CoreExtensionWithDebugger (preserve original CoreExtension API), shared owner/model/layer settings, Scene camera f64 projection and clipping before f32, same role colors, external runtime label, read-only and no extra worker. Authoring overlay remains separate; trusted caller is responsible for runtime/scene identity (not established by current fixture), no auto-launch. Suppress connected frame republish after Stop until terminal join, disable repeated Stop. No OS GUI/overlay interaction tests yet, no local execution. Draft PR remains unmerged, CI pending. Engine main 6bf11cb and Editor main 42b43ea previously green; no changes to Engine/Dashboard, no dependencies/tag/release. Next qualify overlay/headless and asset probe, then explicit trusted preview launch integration.


## PH2d.5.3c.4f.6 — Scene overlay pointer acceptance and stop regressions (2026-12-10)
PR #1 456088e Verify 48454336002 Windows/host-tools and 181 Linux unit tests passed; CDP asset probe failed at create-target (pipe closed after deadline, zero TCP), direct actual receiver also expired before any TCP, managed worker passed. No proof D-Bus is cause. Linux Verify installs dbus-daemon and runs each mandatory Chromium gate in its own dbus-run-session, records Chrome version; no retries, timeouts/auth changes or weakened acceptance. Add overlay draw-count regression for filtering/clipping/invalid zoom/clear using actual egui painter and same model as pointer controls; ScenePanel headless pointer opens real Gizmos menu and toggles opt-in runtime overlay using test-only widget rectangles, shares visibility preferences, clears geometry and verifies scene/history unchanged. Uses synthetic immutable geometry only for presentation acceptance, not solver qualification. Add real HTTP single-frame subprocess test through session owner to verify immediate stop clear/no republish/terminal Stopped. Reuse existing worker fixture; remove deprecated menu test Id::new. New CI pending, no local Rust or Chromium run, root cause remains unconfirmed, feature branch remains draft/unmerged. Production Play Mode/scene identity not implemented; next qualify tests and add trusted runtime preview launch seam. No dependency changes except Linux CI dbus-daemon, no Engine/Dashboard changes, no tags/releases.


## PH2d.5.3c.4g.1 — Trusted compiled preview launch seam and UI test privacy fix (2026-12-10)
PR #1 d542a87 Verify 48458333438 host-tools passed; Windows/Linux test compilation failed E0603 because presentation scene regression imported private infrastructure host_process::RunDirectory. Replace with presentation-local RAII temp project; keep infrastructure visibility unchanged. D-Bus-isolated Chromium gates were not reached; stability unresolved. Add TrustedCompiledPreview explicit absolute Node/Engine/Chromium/completed output paths and Windowed/Headless enum; lexical validation only on UI, worker validates file kinds and builds fixed Engine host CLI command, removes inherited CI no-sandbox and Node preload/module-path overrides; then existing managed compiled inventory launch, no arbitrary argument/shell/PATH search. Typed path failures publish terminal empty snapshot. App start_trusted_physics_preview rejects closing/screenshot/active build/Play Mode at invocation; session owner rejects busy before spawning. Existing raw trusted attach retained, no menu launch or automatic Play Mode integration, no scene identity or trust/integrity verification; caller must supply stable trusted assets/executables. Five new unit regressions (3 request, 1 worker, 1 owner), extend screenshot harness rejection. No positive actual Chromium test of typed seam yet, no local Rust execution; branch CI pending, main unchanged, no dependency/tag/release/Engine/Dashboard change. Next verify overlay/D-Bus gates and qualify real caller/build handoff including scene identity.


## PH2d.5.3c.4g.2 — Runtime reservation across application use cases (2026-12-10)
PR #1 b7bdde6 Verify 48461474499 host-tools passed; Windows/Linux still running at inspection, including previous compile fix/overlay/isolated D-Bus gates not yet accepted. Develop stacked branch feat/physics-preview-admission based on b7bdde6, leaving PR #1 head unchanged so its CI is not cancelled. EditorApp checks build/play/package/engine-job/screenshot/closing/owned-worker admission for both typed preview and raw trusted attach, sets application reservation immediately after ownership and releases only after poll/join including normal close. Context guard rejects synchronous/asynchronous build, browser preview via build, shader delivery, package action, engine compile/setup/feature sync and routed Game preview start while reservation held; toolbar disables Preview. Existing stop-preview and unrelated authoring remain usable. Real worker fixture + routed messages regression verifies rejection at start and stop, release after join, normal Game preview thereafter. This is cooperative in-process admission, not external process exclusion; public playing field/third-party callers and external filesystem edits not sandboxed. Existing ordinary BuildReport has no compiled debug inventory or scene identity; do not infer compatibility from entry/out_dir, no automatic build-to-preview handoff yet. Next introduce dedicated producer receipt/snapshot identity and qualify actual trusted launch after CI. New branch pending verification; no local Rust run, no dependency/Engine/Dashboard/tag/release change.


## PH2d.5.3c.4g.3 — Dedicated compiled physics preview receipt (2026-12-10)
Both PRs compiled; PR #1 b7bdde6 CI 48461474499 Linux 187 pass/2 fail, PR #2 c79cd65 CI 48462032520 Linux 188 pass/2 fail. Both failures were headless egui TexturesDelta drop assertions. Parent fix 54a5133 explicitly clears texture deltas; merge that commit into stacked branch, preserve assertions. Host-tools passed; Chromium gates not reached. Runtime admission regression passed. Add separate strict fixture receipt v1 contract, SHA-256 of exact raw inventory and each listed asset; verify exact path set and actual immutable snapshot bytes before opening server for typed TrustedCompiledPreview. Existing inventory-only APIs remain unchanged for explicit legacy fixture acceptance; ordinary Web BuildReport is not promoted. Reuse sha2, bounded metadata, no new dependency. Regression missing receipt, valid, asset tamper/immutable buffer, raw inventory change, duplicate/missing entry and wrong kind. Engine producer must emit receipt last; cross-repository actual qualification still pending. Receipt is consistency metadata, not signature/provenance/scene identity. No automatic production Play Mode. Branch CI pending; no local Rust run or release/tag.


## PH2d.5.3c.4g.4 — Actual receipted trusted preview worker qualification (2026-12-10)
Engine main 6e70f13 feature/native/WASM 48466753202/48466753204 passed all jobs, existing actual compiled direct/managed gates pass. Editor PR #2 fa87816 Verify 48466660165 passed Windows/Linux/host-tools, 191 Linux unit tests, both overlay tests, reservation, receipt verification and all three required Chromium gates. PR #1 54a5133 Verify 48466470972 Windows/host-tools and 189 Linux unit tests passed; isolated Asset Smoke still failed at create-target before TCP, direct receiver and managed worker passed. D-Bus isolation is not a demonstrated fix. Keep PRs draft, all gates mandatory. Add actual_receipted_trusted_preview_worker_roundtrip using exact Engine stage receipt and typed TrustedCompiledPreview through production worker entry, require mirrored receipt and stop contracts, reuse identical compiled mailbox/geometry/clear/stop assertions with existing inventory-only test. Add explicit cfg(test)-only sandbox override for real Chromium CI, absent in non-test build; default still removes CI override and Node preload/path variables. Test fixed CLI default and explicit override. Engine CI must pin new Editor commit and invoke additional mandatory gate; preserve old direct/managed and Web export gates. No scene identity, auto build or Play Mode wiring; no local Rust run, new CI pending, no tags/releases/dependencies.


## PH2d.5.3c.4g.5 — Local authored-scene association and fail-closed overlay (2026-12-10)
Engine 632589f CI 48468811290 actual receipt-qualified trusted WASM worker gate passed, native Windows/Linux passed, Web export still running at inspection; feature CI 48468811260 passed. Editor PR #2 4690ee0 Verify 48468756051 Linux/host-tools passed, Windows running; PR #1 54a5133 still Asset Smoke failure before TCP. Keep existing running CI unchanged: stacked feat/physics-scene-identity based on 4690ee0. Add application AuthoredSceneIdentity from exact local BuildSnapshot graph, URL, project label and design, association/access policy External/CompiledFixture/AuthoredSnapshot, mismatch and Prefab Edit denied. Raw attach assigns External, typed launch assigns CompiledFixture; current production has no authored binding. Scene View opt-in displays denial reason for fixture/external; debugger remains independent. Positive authored association is synthetic test-only, no inference from receipt or caller path. Compare exact graph on associated draws (O(n), includes allocator state, conservative false negatives), not asset dependencies or proof of loaded runtime. Add two policy unit tests and extend existing actual Gizmos pointer regression for external/fixture denial, matched synthetic snapshot, edit hides, restore shows, filtering/clear and no history change. New CI pending, no local Rust run, no production handoff/Play Mode, no dependencies/Engine/Dashboard change/tag/release. Next dedicated authored-scene producer receipt and verified build handoff.


## PH2d.5.3c.4g.7 — Independent authored SceneAsset binding (2026-12-10)
Engine ff975d4 CI 48471731329/48471731184 all passed, including actual Rust authored SceneAsset Chromium frames. Editor PR #3 ea8c670 CI 48469911888 all passed. Add AuthoredPreviewBinding from retained BuildSnapshot using same native exporter namespace/pretty JSON, empty resolver, physics-only component allowlist, no prefab links/export warnings, 1 MiB output cap; retains local identity and exact native bytes. Dedicated receipt loader requires authored kind, checks whole immutable hash set and exact independent scene bytes, rejects rehashed different scene and cross-kind launch. Dedicated Worker start_trusted_authored_preview validates binding and assets before host/listener; off UI thread, typed failure empty terminal. No automatic app association yet; raw attach remains External. Four new regression tests: deterministic/edit, unsupported/warnings, rehashed mismatch/cross-kind, worker rejects unsupported before host. Mirror Engine authored producer contract. No provenance/settings binding or attestation, no local Rust run, new CI pending; next actual authored Rust worker gate from same exported snapshot and verified App handoff. PR #1 earlier flaky Asset Smoke remains unresolved. No new dependency/Engine/Dashboard change/tag/release.


## PH2d.5.3c.4g.8 — Actual authored native worker gate (2026-12-10)
Engine ff975d4 all CI passed (48471731329/48471731184), actual Rust native authored preview Node oracle green. Editor PR #3 1536530 Verify 48475941196 Linux/host-tools passed, 197 unit tests and all 3 Chromium gates green, Windows module-only gate still running at inspection. Extract existing PhysicsPlayerExport scene construction and component helper into shared qualification fixture under tests/fixtures/physics; exporter still uses production FsBuilder and unchanged scene/settings/prefabs. New ignored actual_authored_trusted_preview_worker_roundtrip independently regenerates same BuildSnapshot, compares exact native bytes to production exported artifact, compares three mirrored contracts, then starts actual typed authored worker with explicit CI-only sandbox override. Require at least one observed nonempty frame with joint/dynamic origins and finite geometry, initial x64/motion when observed, mandatory seq3 empty, immutable retained view, managed Stopped/join. Latest-only mailbox may skip one early sample; Node oracle covers both. Require new Engine WASM CI gate against same authored stage, no extra compilation/staging. Keep existing gates. This does not grant presentation association, verify settings provenance or implement production Play Mode. Updating same PR head supersedes prior ongoing Windows CI; new CI pending. No local Rust/Chromium execution, no dependency/tag/release.


## PH2d.5.3c.4g.9 — Verified authored App association (2026-12-10)
Engine 221a226 CI 48477454223/48477454244 all passed, including mandatory actual authored Rust worker. Editor 91f8b11 Verify 48477380654 Windows/host-tools and 197 Linux unit tests passed, direct and managed Chromium passed, credential-free Asset Smoke failed before TCP at create-target/cleanup deadline again. Flaky gate remains mandatory; no root cause claim. Add Inactive/PendingAuthoredSnapshot association policy and explicit EditorApp start_trusted_authored_physics_preview(request, retained BuildSnapshot) with existing admission/reservation. Owner creates pending only via typed authored start, promotes on first Connected sequence (typed worker verifies native bytes/receipt before server/authenticated frames), never from raw attach/fixture. Stop and terminal/join revoke association; unexpected join or absent terminal snapshot fails closed with Panicked status. Scene mismatch/restore and Prefab Edit continue existing policy. Add failed launch owner regression and extend raw stop check, update policy test; ignored actual authored App test uses shared scene and staged output, verifies pending/match/edit/restore/stop/clear/reservation release and no history change. Actual Engine CI invocation pending in next commit; no local Rust run, no auto build handoff, physics settings provenance or game loop. Explicit trusted caller supplies completed stage and snapshot; scene capture clones graph on UI thread (no export/IO there). New CI pending, no dependency/Engine/Dashboard change in this commit, no tags/releases.


## PH2d.5.3c.4g.10 — Owned authored physics-only build-to-preview pipeline (2026-12-10)
Engine d11bdd1 CI 48481772720/48481772814 all passed including actual EditorApp association gate; Editor 2335762 Verify 48481702929 all passed, prior Chromium startup flake not proven fixed. Add TrustedAuthoredPreviewBuild explicit absolute tools, App start_build_authored_physics_preview using owned project_root and submitted BuildSnapshot, existing reservation/pending association. Worker creates private RunDirectory, independently exports strict native scene, reuses PhysicsWebExport verified project-local settings/package, requires explicit collision matrix and preview bounds (capacity<=48, timeout<=30000), stages native input and invokes fixed trusted Engine stage script. 300s compile deadline, cooperative cancellation via same BuildControl, sampled 4MiB per diagnostic file, bounded stderr; direct-child cleanup only, not process-tree or disk quota. Verify authored receipt, native bytes, normalized physics settings and exact solver manifest digest on immutable assets, remove stage before browser launch. No mutation of project build/web, no automatic menu, no production game loop; settings capture occurs on worker, not identity for later project settings edits. Tests for relative tools, pre-cancel and mismatched settings/manifest. Actual build-to-App qualification pending; new CI not run locally. No new dependencies or tags/releases. Next actual Engine gate and UI integration, continuous simulation and CI startup stability.


## PH2d.5.3c.4g.11 — Owned build-to-EditorApp qualification (2026-12-10)
Engine d11bdd1 CI 48481772720/48481772814 and Dashboard 911c89b CI 48280894918 passed. Editor PR #3 0475899 Verify 48492983014 passed Windows/host-tools and 201 Linux unit tests, direct and managed physics Chromium gates; independent Asset Smoke failed (Asset Chromium child did not exit, root cause not established). Preserve all gates and deadlines. Add ignored actual_owned_authored_preview_build_and_association, sharing the existing actual EditorApp assertions with the pre-staged path: isolated project, verified package copied from explicit CI input, independently supplied manifest digest, explicit settings/matrix, previous build/web sentinel, start owned worker, pending/authenticated geometry, edit/restore, immediate Stop revocation, reservation through join, unchanged history and published output. Allow 330s test deadline for existing 300s stage, no production deadline changes. Engine CI must pin and execute this test as a separate mandatory gate with real build tools; one additional compilation intentionally qualifies the owned build path. No GUI/menu or continuous simulation yet, no new dependency/tag/release. Local Rust/Chromium not run; new CI pending.


## PH2d.5.3c.4g.12a — Opt-in Physics Preview toolbar and lifecycle status (2026-12-10)
Engine d4745f2 CI 48506143782/48506143788 passed all jobs, including the owned build-to-EditorApp gate. Editor PR #3 625ad9f Verify 48506088652 Windows/host-tools and direct/managed physics Chromium passed; independent Asset Smoke served one asset then DevTools pipe closed at module-marker. Root cause unresolved; retain mandatory gate. Add explicit host-only COCOS_PHYSICS_PREVIEW_NODE/ENGINE/CHROMIUM absolute paths captured once at app creation (screenshot mode disabled). Headless Physics Preview toolbar Start/Stop, no project-sourced executable, no auto-launch, no message path, no CI sandbox override. Admission rechecked at click, rejects Prefab Edit, shares existing build snapshot capture and runtime reservation; opens debugger on successful start. Worker initial Building status, existing AwaitingPeer/Connected/Stopping/terminal, typed failure displayed. Test opt-in/admission and status; actual owned cross-repo test now exercises same configured start helper (not pointer click). No production Play Mode or continuous simulation, settings change provenance pending. New Editor CI pending; Engine should pin this revision for renewed actual gate after compile acceptance. No local Rust/GUI execution, dependency/tag/release or Engine/Dashboard change.


## PH2d.5.3c.4g.12c — Explicit Rust continuous owned-preview admission (2026-12-10)
Editor 5170be2 Verify 48509508983 passed all jobs including Asset Smoke (prior flake not proven fixed). Engine 253d2e2 feature CI 48510606097 passed, native Windows/Linux passed; WASM 48510605932 still running at inspection, preserve run and pinned finite gate. Add explicit AuthoredPreviewMode and trusted with_continuous_simulation(), finite default/host toolbar unchanged; pass --continuous to owned producer only on explicit request, verify matching receipt kind, exact native scene, nonempty receipted clock, exact config mode/settings and solver manifest digest before binding/launch. Distinct 15-minute cooperative worker lifetime after browser launch, typed SessionLifetimeExpired, existing idle/auth/request deadlines and managed shutdown unchanged. Unit regressions for cross-kind, missing clock, rehashed scene and config mode, explicit default. Add ignored actual_owned_continuous_physics_preview through configured EditorApp helper with independent project/solver inputs, require nonempty sequence >=8 and motion, existing edit/restore/stop/join/reservation/history/output preservation assertions. Engine CI must pin new Editor and explicitly run this gate after current WASM completes; new Editor CI pending. No automatic toolbar continuous activation, graceful in-page clear, Pause/Resume, settings-change provenance or game loop. No local Rust/Chromium run, dependency/tag/release or Engine/Dashboard change.


## PH2d.5.3c.4g.12c.1 — Asset readiness/cleanup boundary and lifetime regression (2026-12-10)
Editor 1c6cadc Verify 48512205507 Windows/host-tools and Linux workspace passed; direct/managed Chromium passed; credential-free asset smoke failed at final assertion Expired vs AwaitingFrame, after successful 8s readiness, exact three responses, no response loss and child success. Cleanup may cross unchanged 10s initial receiver expiry (test cleanup allowance 11s). Check AwaitingFrame at first observed DOM readiness inside 8s; assert no acknowledged 204, sequence or lines throughout; permit AwaitingFrame or Expired after successful readiness/cleanup only, never Closed/Active. Preserve child success, DOM marker, exact assets, no loss, readiness and cleanup deadlines. Cancel losing Node direct-child cleanup timeout with AbortController so a completed child does not keep probe alive. This fixes the identified assertion/timer issue, not proof of resolution of earlier create-target/pipe flake. Add short 100ms actual local subprocess worker lifetime regression with no peer frame, typed SessionLifetimeExpired, empty terminal and join; production continuous cap remains 15min, no auth/idle/deadline changes. Engine 31cc0ef CI 48512352411 feature and native Windows/Linux passed, WASM 48512352202 in progress; preserve Engine pin/run, no UI activation until gate passes. New Editor CI pending, no local Rust/Chromium run, no dependency/tag/release or Engine/Dashboard change.


## PH2d.5.3c.4g.12d — Explicit continuous toolbar activation (2026-12-10)
Engine 31cc0ef CI 48512352202/48512352411 passed all gates including eight-frame Chromium oracle and owned continuous Rust EditorApp. Editor b72115f Verify 48513748154 still running at inspection (host-tools passed); this new head may supersede that run. Add session-local unchecked Continuous selector next to Physics Preview, finite default each Editor launch, no persisted project/host mode override. Selection disabled during reservation/stop and other admission blockers; selection alone never starts runtime. At Start clone trusted tools and apply typed selected mode, same snapshot and reservation; continuous uses existing 15min cap and managed Stop, finite unchanged. Pointer regression renders actual toolbar control and verifies disabled screenshot/start, mode toggling, no auto-start, busy/stopping lock, join/unlock. Upgrade existing actual_owned_continuous_physics_preview gate to click real mode/Start/Stop controls, pump open-panel request and check debugger opens, retain real motion/association/history/output assertions. No full OS GUI/renderer acceptance, no Pause/Resume/Step or settings provenance. New Editor CI pending; Engine must repin this head for renewed cross-repo pointer qualification after Editor CI. No local Rust/Chromium run, no dependency/tag/release or Engine/Dashboard change.


## PH2d.5.3c.4g.13b — Playback exchange ledger candidate (2026-12-10)
Engine 154368d feature CI 48517114881 and native Windows/Linux passed; WASM 48517114993 still running at inspection, preserve its pin/run. Editor 773367a Verify 48514685659 Windows/host-tools and 206 lib tests passed, actual direct/managed Chromium passed, independent Asset Smoke failed at create-target with zero HTTP requests; root cause unresolved, retain gate. Add application-only PlaybackSession with one pending queued/dispatched command, strict session/sequence JSON poll/ack codec, 1024-byte budget, 2s absolute enqueue deadline, strict pause/resume/step transitions, exact step acknowledgement and monotonic count validation, fail-closed expiry/duplicate/replay/ambiguous dispatch, explicit close revocation. No UI state changes on enqueue/dispatch, no retry. Seven unit regressions. Candidate contract defines future separately admitted authenticated same-origin POST route, no changes to existing frame/bootstrap or finite/continuous runtime. HTTP adapter and browser peer, capability/receipt admission, geometry liveness and actual execution/ack UI gate pending; ledger itself is not authentication. New Editor CI pending, no local Rust/Chromium run, no dependency/tag/release. Engine/Dashboard unchanged.


## PH2d.5.3c.4g.13c — Explicit authenticated HTTP playback adapter (2026-12-10)
Engine 154368d CI 48517114993/48517114881 and Editor 229678b Verify 48518078803 all passed including actual continuous pointer qualification and Asset Smoke (prior Chromium flake not proven fixed). Add explicit bind_with_playback server entry, unused by production launchers until compatible control-capable artifact admission. Same canonical loopback Host/Origin/bearer/header validation as frames, exact POST route, separate token bucket (30/s burst 8) and 1KiB control body limit, no body read before admission or first authenticated geometry frame. 200 JSON command or 204 empty idle/ack; distinct PlaybackResponded result never published as geometry. Clamp body and response deadline to original request, geometry expiry and pending command deadline. Control never extends frame liveness; command deadline checked even with no control traffic. Serial worker response-write failure revokes ledger and geometry before observation; malformed admitted exchanges close. Unit and actual loopback tests for disabled/pre-frame, bad bearer, dispatch vs execution ack, separate budgets, unchanged expiry, exact step rejection/cleanup. Existing frame-only constructors, bootstrap, finite/continuous runtime unchanged. Browser peer, capability receipt, worker/UI integration and actual pause/step solver acceptance pending. New Editor CI pending, no local Rust/Chromium run, no dependency/tag/release; Engine/Dashboard unchanged.


## PH2d.5.3c.4g.13c.1 — Cross-platform playback rejection fixture (2026-12-10)
Editor 227a5ba Verify 48526102410: Windows 213 passed/1 failed (actual_loopback_playback_is_opt_in_and_acknowledged_separately, Winsock 10054 on client read_to_string); Linux workspace passed, direct/managed Chromium passed, Asset Smoke create-target pipe close with zero HTTP requests, host-tools passed. Header admission intentionally closes without consuming unauthorized/disabled request bodies; the test was sending a body anyway and demanding clean EOF. For 403/404 cases send headers only with declared length, still require exact server response and unchanged session; admitted commands/invalid ACK still send full body. No production socket, auth, timeout, retry or gate change. This addresses the identified fixture portability issue; earlier Chromium flake remains unresolved. Engine 154368d baseline all passed. New CI pending, no local Windows/Rust/Chromium run, dependency/tag/release or Dashboard change.


## PH2d.5.3c.4g.13f — Rust playback receipt verification candidate (2026-12-11)
Editor 914c810 Verify 48528674033 passed all jobs including Windows fixture fix and Asset Smoke (historical Chromium flake unresolved). Engine f620766 feature CI 48529467808 passed and native Windows/Linux passed; WASM 48529467886 failed at new controlled Chromium gate with Compiled preview frame deadline. Add explicit Playback mode for receipt verification: exact distinct kind, nonempty receipted clock and peer, config present, independently verified scene/settings/manifest and exact continuous-playback config mode; reject peer in older receipted modes. Regression for cross-kind, missing/empty modules, rehashed scene, config and solver mismatch. Explicit Playback build request is blocked before staging/launch pending worker capability integration and real gate acceptance; existing toolbar remains finite/continuous only. Mirror Engine candidate contract unchanged. New Editor CI pending; no local Rust/Chromium run, dependencies/tag/release, Dashboard change. Next actual gate diagnostics/fix, then explicit verified capability worker and command mailbox.


## Serialized Events V2 — ExtEvents-inspired replacement (2026-12-11)
Owner requests a first-class replacement of authored Cocos event handlers in Engine and Editor. [SERIALIZED_EVENTS_V2_ROADMAP.md](docs/SERIALIZED_EVENTS_V2_ROADMAP.md) defines EV0–EV9: typed event core, persistent/dynamic bindings, generated method identity and converters, native serialization, Inspector picker, built-in migration, clipping/bundles, offline conversion and removal of old authored EventHandler/cc.ClickEvent runtime after parity. Preserve Node/input/internal event dispatch semantics. Shared source remains Editor cocos-shared/engine-features, synchronized to Engine. Independent track; current physics gate still active. No event runtime code or deletion in this commit.


## WR0–WR7 — Web Runtime JS/WASM profiles (2026-12-11)
Owner requests selectable Web Engine build output. [WEB_RUNTIME_PROFILES_ROADMAP.md](docs/WEB_RUNTIME_PROFILES_ROADMAP.md) defines JavaScript-only (qualified JS/asm.js modules), WebAssembly-accelerated (JS core plus selected WASM modules), optional later explicit Dual. Existing NATIVE_CODE_BUNDLE_MODE 0/1/2 covers upstream native-code bundling only; custom Box2D WASM host requires a separately qualified JS implementation. Profile independent of physics backend, feature clipping and target. Actual artifact/loader verification, incompatible capability errors, staged output/cache/receipt, Build Window persistence, external bundle ABI and real target benchmarks planned. No full TS-to-WASM claim, silent fallback or automatic default change. WR0/WR1 independent; real runtime gates before UI. No implementation of Web profile switch in this commit.


## PH2d.5.3c.4g.13g — Verified controlled launch and direct Rust actual gate (2026-12-11)
Engine 855c489 CI 48699964155/48699964210 all passed including actual Chromium Pause/Step/Resume, after empty-stream compatibility change; exact previous failure mechanism not directly observed. Editor 88297cd Verify 48699776548 Windows/host-tools passed, Linux workspace/physics tests passed; independent Asset Smoke failed create-target zero HTTP, historical flake unresolved. Add private VerifiedPlaybackAssets proof only after distinct receipt + independent snapshot/settings/solver verification; explicit launcher consumes proof and binds playback server with fresh credentials, old prepare remains frame-only. Add ignored actual_verified_playback_chromium_roundtrip using actual staged controlled Engine, independent Rust scene and production solver inputs, real authenticated server, three confirmed commands, monotonic frames, three stationary samples each, changed single-step geometry, resumed motion, close/revoke and managed shutdown. Production owned playback mode still disabled, no mailbox/UI yet. Engine must pin this revision and run gate after Node oracle. New CI pending; no local Rust/Chromium run, no dependency/tag/release. WR0–WR7 Web runtime profiles roadmap added; no actual Web profile switch yet.


## PH2d.5.3c.4g.13h — Bounded worker playback mailbox (2026-12-11)
Engine 4e5d6f4 feature-plan 48702701322 and native Windows/Linux passed; WASM 48702701288 still running before controlled Rust gate. Editor 0b3a041 Verify 48702635075 host-tools passed, other jobs running at inspection. Preserve both existing runs and Engine pin. Add a single-slot worker mailbox with nonblocking UI submit/view, unavailable before first acknowledged geometry, queued/dispatching/awaiting states, no slot release on dispatch, confirmed state only observed after HTTP response write, absolute 2s deadline from submit forwarded to HTTP ledger, revoke before cleanup/terminal/panic, cancellation hides view immediately. Explicit private start_verified_playback seam consumes verified proof, managed browser and 15min cap; existing finite/continuous/owned launch defaults unchanged and production Playback request remains disabled. Three mailbox policy unit regressions; no actual mailbox/worker Chromium gate or GUI controls yet. Next verify direct Rust gate and new worker CI, qualify actual worker commands before enabling owned Playback. No local Rust/Chromium run, dependencies/tag/release, Engine/Dashboard changes.


## PH2d.5.3c.4g.13i — Actual managed playback worker qualification (2026-12-11)
Engine 4e5d6f4 CI 48702701288/48702701322 passed all gates, including real Chromium controlled Node oracle and verified direct Rust HTTP adapter. Editor fe4ad14 Verify 48703317183 Windows/host-tools/Linux workspace passed; mandatory independent Asset Smoke failed at create-target/zero HTTP again; no root cause confirmed, retain gate unchanged. Add ignored actual_verified_playback_worker_roundtrip using verified authored scene/settings/manifest, real managed worker and public nonblocking request/view APIs, exact execution ACKs, latest-only geometry sequence barriers after ACK, three distinct stationary samples while paused/stepped, changed single-step geometry and resumed motion, immediate Stop revocation, terminal clear and join with retained detached frame. 15s total qualification window (existing cleanup deadline separate); only local lock contention may repeat a submit that was not accepted, no command retry. Unit regression for nonblocking contention/Stop and ordinary frame-only worker rejects controls. Engine must pin this revision and run new mandatory gate after existing direct Rust gate. Production owned Playback still disabled; no UI. New CI pending; no local Rust/Chromium execution, dependencies/tag/release. WR/EV roadmaps unchanged.


## PH2d.5.3c.4g.13j — Owned controlled playback build (2026-12-11)
Engine 5b33dc4 CI 48709444707/48709444801 and Editor 36ed802 Verify 48709392211 all passed, including actual managed worker gate and latest Asset Smoke (historical flake remains unproven fixed). Enable explicit TrustedAuthoredPreviewBuild.with_playback() on existing owned worker build path; stage --playback only for selected mode, typed PreparedAuthoredAssets::Playback retains VerifiedPlaybackAssets after independent scene/settings/solver checks; no raw asset/flag promotion. Reuse same managed verified launch function, 15min runtime cap; finite default and continuous frame-only unchanged. Toolbar still does not select Playback. New ignored actual_owned_playback_worker_roundtrip stages from fresh project with verified package/config, runs same exact ACK/geometry/stop oracle as prebuilt worker, asserts previous build/web sentinel and settings unchanged, 330s startup bound plus existing 15s playback oracle. Regression explicit opt-in/missing trusted tools; existing cancellation retained. Engine must pin and require actual owned gate; new CI pending, no local Rust/Chromium run, no dependencies/tag/release, Dashboard unchanged. Next owner control view and UI activation after actual owned gate. WR/EV plans unchanged.


## PH2d.5.3c.4g.13k — Session owner playback admission (2026-12-11)
Engine 51d21a4 Feature Plan 48717812522 and native Windows/Linux passed; WASM 48717812459 still running before owned controlled gate. Editor 6372361 Verify 48717764501 host-tools passed, Windows/Linux running at inspection; new Editor push may supersede its run. Preserve Engine pin and active gate. Add PhysicsDebugSessionOwner.playback_view/request_playback: non-cached worker view, recheck exact authored scene identity, connected geometry and app reservation on every command, deny pending/external/fixture/changed scene/Prefab Edit/stop; no optimistic UI state, no socket or worker access from UI. Existing worker handles transitions/busy/deadline. Add ignored actual_owned_playback_owner_association_and_controls through explicit EditorApp owned build, shared finite/continuous app oracle, checks denied before frame, scene/design mismatch, exact Pause/Step/Resume ACKs after restoration, no history/output changes, revoke on stop/join. Existing non-playback actual gates also assert no control view. No toolbar selector or playback buttons yet, no automatic pause on scene edit; runtime retains last confirmed state while controls unavailable. Engine must pin and require new owner gate after prior owned gate succeeds. New Editor CI pending, no local Rust/Chromium run, no dependency/tag/release, Engine/Dashboard unchanged. Historical Asset Smoke flake unresolved; WR/EV roadmap unchanged.


## PH2d.5.3c.4g.13l — Stateless playback toolbar controls (2026-12-11)
Engine 51d21a4 native/feature jobs passed, WASM 48717812459 at existing owned authored build step (new controlled owned gate pending); preserve Engine pin/run. Editor f2c995b Verify 48718295411 host-tools passed, Windows/Linux still running at inspection; previous 6372361 run superseded. Add stateless egui Pause/Resume/Step widget: only confirmed valid transitions enabled, all disabled for pending/missing view, status shows last confirmed state and pending intent/ACK sequence (not live step count). Return one intent per click, owner rechecks scene/reservation and worker, no UI retry. Track explicit requested Playback mode for stable disabled layout during build/mismatch/cleanup; intent flag not capability, clear at join; existing finite/continuous unchanged. Attach widget in busy toolbar only for explicitly API-started Playback; no new mode selector, so normal toolbar cannot yet launch Playback. Two egui pointer regression tests exercise valid, invalid, pending and missing views, no render-side auto-submit; actual owner/toolbar+mode selection qualification remains pending. Preserve old gates; new Editor push may supersede prior run, Engine must repin and add owner gate after owned gate completes. No local Rust/Chromium run, no dependencies/tag/release, Engine/Dashboard unchanged. Historical Asset Smoke flake unresolved; WR/EV plans unchanged.


## PH2d.5.3c.4g.13m — Explicit Playback toolbar activation (2026-12-11)
Engine 51d21a4 CI 48717812459/48717812522 and Editor 70502e4 Verify 48718844983 all passed including actual owned controlled build and widget pointer regressions; Asset Smoke latest passed but historical flake remains unproven fixed. Replace Continuous checkbox with explicit Finite/Continuous/Playback selected buttons, finite default per launch, selection alone never launches, locked during admission conflicts/reservation through cleanup. Existing trusted start captures snapshot and applies exact selected mode; playback widget still uses owner admission and execution ACK. Upgrade actual_owned_playback_owner_association_and_controls to actual egui pointer mode/Start/Pause/Step/Resume/Stop, panel opening, disabled control before observed frame and scene/design mismatch, mode lock through stop/join, ACK counts, unchanged history/output. Preserve direct owner rejection checks and worker real geometry oracle; no click retries. Existing continuous actual and selector pointer tests updated. Engine must pin this head and add mandatory owner/toolbar gate; not yet qualified in actual CI or OS GUI. No local Rust/Chromium run, dependencies/tag/release, Dashboard changes. WR/EV roadmaps unchanged; graceful shutdown/settings provenance and production Play pending.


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

## PH2e.4c.7b.3b — Windows Rust owner death (2026-12-15)

- [x] Add nested Job and actual Camera owner fixtures with a separate observer and sibling.
- [x] Qualify first Chrome launch separately from the existing Linux asset and browser tests.
- [x] Nested Windows Job, Camera observer, Linux first launch and mirrored contract passed in Engine Verify 49454041550.

## PH2e.4c.7c.1 — Surviving owner restart (2026-12-15)

- [x] Require a new scene and Camera identity, independent readiness and a clean second Stop/Join after Node host death.
- [x] Verify that stale Stop cannot cancel the replacement build or runtime.
- [x] Both actual sessions passed in the delegated Linux and Windows Job runners in Engine Verify 49454041550.

## PH2e.4d.1 — EditorApp ownership and deferred close (2026-12-15)

- [x] Capture a snapshot after admission and keep Game and Physics mutually exclusive through Join.
- [x] Veto window close during cleanup, stop once, keep polling and retain failed cleanup quarantine.
- [x] Confirm the four headless EditorApp cases in Windows and Linux CI (49525850158).

## 1.4a and PH2e.4d.2 (2026-12-16)

- [x] Open plain and variant prefabs through the same edit route. Preserve the scene, history, selection and variant format. Explicit drag or Instantiate still places an instance.
- [x] Exercise both asset rows through real egui pointer input and verify Exit. Check stale base and Save through the application.
- [x] Add EditorApp Camera tests for explicit Stop and window close with an independent native digest and an authoring edit after launch.
- [x] Editor Verify 49701002372 and Engine 49703188900 passed the previous gates on Windows and Linux.

## PH2e.4e.1 — Explicit Camera Play (2026-12-16)

- [x] Wire opt-in Play Camera V2 and Stop Camera to a contained, single-Camera session. Add a sample and show one captured frame after readiness.
- [x] Confirm the first frame and both shutdown paths on Windows and Linux (49717541034, 49717711750).

## PH2e.4e.2 — Live Camera frames (2026-12-16)

- [x] Stream the canvas to a reusable Game texture with a single pending packet and a latest-frame slot.
- [x] Cover slow consumers, replay, wrong session, stalled delivery and Stop during capture.
- [x] Confirm three increasing Director samples per exit path on each platform (49744208174).

## PH2e.4e.3 — Camera input (2026-12-16)

- [x] Opt in by clicking the active Game image. Route primary mouse, WASD, arrows and Space.
- [x] Map the displayed image to the clipped canvas. Reset on Escape, hidden Game, blur, overflow and Stop.
- [x] Verify Cocos press and focus-loss release callbacks on both platforms in both exit cases (49773548778).

## PH2e.4e.4 — Interactive pilot sample (2026-12-16)

- [x] Add a session-only Pilot demo with mouse positioning, drag, WASD, arrows and Space.
- [x] Record input-to-Game image latency from actual captured pixels in both exit tests.
- [x] Confirm visual movement, toggle cleanup and both exits on both paired runners (Engine CI 49783352639).
- [x] Investigate input latency (PH2e.4e.5).

## PH2e.4e.5 — Camera response (2026-12-16)

- [x] Wake on input and frame publication, pace capture by activity, reuse unchanged pixels.
- [x] Exercise 12 alternating drag targets per exit and check Game texture updates.
- [x] Compare paired runner logs and verify both exits (Engine 49849404174).
- [x] Begin authored Sprite asset qualification in PH2e.4f.1.

## PH2e.4f.1 — Single Sprite (2026-12-17)

- [x] Bind one indexed PNG to one typed native SpriteFrame and stage immutable RGBA.
- [x] Add runtime-sprite.scene and a paired EditorApp pixel test.
- [x] Verify WebGL2 rendering, orientation, Pilot input and shutdown on both systems (49963725157).
- [x] Multi-Sprite ordering moved to PH2e.4f.2.

## PH2e.4f.2 — Sprite layers (2026-12-17)

- [x] Add Sorting2D authoring, deterministic UUID packing and a four-Sprite scene.
- [x] Verify overlap from captured colors in an additional paired EditorApp test.
- [x] Verified Windows and Linux captures and draw counts (Engine 49976750289).
- [ ] Next qualify effect/material dependencies and Canvas separately.

## PH2e.4f.3 — Render Objects (2026-12-17)

- [x] RO1 Camera authoring and play snapshot for Sprite filters, built-in material overrides and stencil.
- [x] Add a half-diamond sample and paired EditorApp assertions.
- [x] Verified Engine WebGL2 on both platforms in 50004557672.
- [ ] RO2–RO6 project material dependencies, renderer features, queue/pass filters,
  depth/stencil and portable qualification in [the roadmap](docs/RENDER_OBJECTS_ROADMAP.md).

## PH2e.4f.4 · Project Material (2026-12-17)

- [x] RO2a Material picker, Pass Index, project Effect binding, source fingerprints and two-pass sample.
- [ ] Confirm actual_editor_camera_material in the paired Engine jobs.
- [ ] RO2b extend shader dependency discovery to includes, variants and additional samplers.

## PH2e.4f.5 · Prism (2026-12-17)
- [x] RO2a verified on Windows and Linux (Engine 50010899052).
- [x] Add RO2b include graph, pass variants, detail PNG and paired Prism test.
- [ ] Verify both runners then extend reflected bindings in RO2c.

## PH2e.4f.5 · Assets drag regression (2026-12-17)
The Prism chunks directory shifted the sample tree. Run 50015465347
exposed an obsolete hardcoded drag origin. The UI test now locates
the painted Coin.prefab label with the same helper as double-click.
Runtime and the Engine pin 7d5be00 are unchanged. Verify the full drag
suite including real pointer movement, placement and prefab edit mode.

## PH2e.4f.6 · RO2c.1 (2026-12-17)
- [x] RO2b paired runs passed Editor 50016701986 and Engine 50015919100.
- [x] Edit existing Material colors, detail PNG and typed RO_ values per pass with guarded history.
- [ ] Reflect additional Effect properties, bind multiple samplers and reuse compiled variants.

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

## PH2e.4f.11 · RO3b (2026-12-18)
Implemented Camera Inspector feature authoring, duplicate/reorder/history,
two Sprite events, shared Material validation and ordered V2 Play export.
Pair with Engine 12bfad0. See docs/RENDER_OBJECTS_ROADMAP.md in the
repository. Next qualify live Play and extend to independent Material/pass
packets. Reusable Renderer Assets and other injection points remain open.

## PH2e.4f.12 · RO3c (2026-12-18)

Implemented independent Material and Pass Index per feature with
Engine ea5d4b5. Added Aurora + Prism sample and a cross-repository
packet test. Next qualify live Play and implement reusable Renderer
Assets. See RENDER_OBJECTS_ROADMAP.md under docs.

## RO3c · Mixed-material Game View gate (2026-12-18)

- [x] Add EditorApp Play/Stop test for Aurora outside and Prism inside, with source-file preservation.
- [x] Confirm Mixed Material Stack live on Windows and Linux (Engine CI 50233608378).
- [x] RO3d: reusable Renderer Assets and Camera selection for managed Camera V2.
- [ ] Verify the Renderer Asset sample through paired Windows/Linux Play and Stop.
- [x] RO3e: validate built-in Sprite pass resources (local stencil and RGB8+ color, no depth).
- [x] RO3f: explicit Sprite injection capability, configured order, and paired parity test.
- [ ] RO3 remaining: qualify the CRP path, then implement real global injection points, depth and additional target formats.

### RO3c follow-up · Ordered Features / Pilot

- [x] Reproduce the false-positive Coral color and isolate Pilot from the immutable scene baseline.
- [x] Reproduce changed-Coral centroid bias; verify the exact teal cockpit marker through Chromium WebGL → PNG.
- [ ] Confirm both paired Windows/Linux Ordered Features jobs pass after repinning.

GD11C: managed Sprite atlas flipbook and local rectangular clip; see [GD11C plan](docs/GD11C_SPRITE_ATLAS_PLAN.md). Windows source/qualification only; generic Canvas controls and focus deferred.

GD11D: managed root Sprite Button/Toggle/Slider, native mouse/keyboard focus and debug observation. See [GD11D plan](docs/GD11D_MANAGED_CONTROLS_PLAN.md); nested Canvas and runtime localization remain unqualified.

GD11E: nested managed native Node panels, viewport intersection, vertical scroll, panel content layout. See [GD11E plan](docs/GD11E_NESTED_SCROLL_PLAN.md); TextInput and dynamic localization remain unqualified.

GD11F: managed Labels/TextInput, text/IME transport, font fallback and runtime locale switch. See [GD11F plan](docs/GD11F_TEXT_LOCALE_PLAN.md); general native Canvas and custom font shaping outside managed scope.

### EV8 — retired authored event runtime
See docs/EV8_REMOVE_LEGACY_EVENTS_PLAN.md. Typed-only authored dispatch; old GD3d/ClickEvent data admitted only by offline EV7 migration, normal build/export rejects, legacy new authoring removed. Windows-first qualification; EV9 profiling next.

### EV9 — measured event profiling
See [EV9 plan](docs/EV9_EVENT_PROFILING_PLAN.md) and [guide](docs/EV9_EVENT_PROFILING_GUIDE.md). Full source phase: prepared argument readers and mutation-scoped runtime snapshots, explicit bounded listener capture, stable Inspector identifiers and usage, detached JSON Profiler import and pointer acceptance, pinned EV8 minified same-workload timing and allocation/size budget. Local actual Chromium 136 + EV5 12 + EV6 18 checks passed; Windows CI/capture acceptance separate, no JSB/mobile/PC parity or release claim.

### FC1b — project feature discovery
Engine-owned conservative saved-project union, exact byte and stable asset references, TS import/alias and dynamic review, prefab/variant/SO managed event evidence, local content preserve and advisory planner. Project Health async report and CLI. [Plan](docs/FC1B_PROJECT_FEATURE_DISCOVERY_PLAN.md), [guide](docs/FC1B_PROJECT_FEATURE_DISCOVERY_GUIDE.md). No build qualification, physical clipping, tag/release or Dashboard repin.

### Full FC1 — semantic and selected-root feature discovery
FC1a/FC1b retained. Full v2 captured TypeChecker semantic/module graph, exact package browser exports and missing branch detection, stable registry/interface/converter dependencies and asset/content reachability. Advisory candidate only. [Plan](docs/FC1_FULL_PROJECT_DISCOVERY_PLAN.md) / [guide](docs/FC1_FULL_PROJECT_DISCOVERY_GUIDE.md). Local sample flagged missing declarations; typed fixture and actual generated EV5 declaration registry verified. Windows paired gate and ZIP pending; FC0b/FC2/FC3 physical build not qualified.

### Full FC2 — Build Profiles and feature tree
Engine-owned candidate target/architecture/distribution, template, quality and feature state. Saved named profiles with checked draft revision, exact full FC1 union and source/global preservation, conflicts/dependency reasons, immutable snapshot/freshness key, explicit advisory clipping intent rejects Build, GD15 queue and game preview. [Plan](docs/FC2_FEATURE_BUILD_PROFILES_PLAN.md) / [guide](docs/FC2_FEATURE_BUILD_PROFILES_GUIDE.md). Local tests and actual host passed; Windows CI/ZIP pending. No physical clipping, tag/release or Dashboard repin.

- FC3 selected WebGL2 managed engine compiler and staged export: [plan](docs/FC3_PHYSICAL_WEB_BUILD_PLAN.md), [guide](docs/FC3_PHYSICAL_WEB_BUILD_GUIDE.md).

### FC8 local production packaging
See [FC8 guide](docs/FC8_PRODUCTION_PACKAGING_GUIDE.md). Full managed WebGL2 candidate packaging phase: SDK/device matrix, exact receipt pin, capability/policy and ABI checks, independent staging/readback/rollback, local-only manifest and optional offline signing. Native targets and shipping qualification remain gated; Windows Editor only.

### AB0–AB8 · Addressables-style Content Build & .data archive packaging (planned)
[Detailed roadmap](docs/ADDRESSABLE_DATA_BUNDLES_ROADMAP.md): per-bundle .data default, all selected bundles as one .data or custom group assignments, YooAsset-inspired runtime management and Unity Addressables-like Build Window. Refines CP/FC without alternative runtime. Planning only; WebGL2 actual player and Windows Editor first, no code/release/deploy.

AB0 implementation checkpoint: standalone Rust/Engine shared canonical CCDATA v1 header, index, catalog and root pin contracts; 50 shared golden vectors, actual prior loose WebGL2 cold/reload audit. AB1 is next, archive writer/loader/UI not implemented. See docs/AB0_CONTRACT_AND_SOURCE_AUDIT.md.

AB1 checkpoint: same bundle settings v2 migration/backup and addressable/collector/packing metadata, exact captured source Engine planner and advisory panel. No .data build switch or Addressables full build window; AB2 writer/readback next. [AB1 guide](docs/AB1_ADDRESSABLE_GROUPS_PLANNER.md).
