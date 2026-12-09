# Architecture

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
