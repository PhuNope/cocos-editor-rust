# Project plan — Cocos-style editor in Rust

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
       (updates other instances) / Revert / Unlink; all undoable. Prefab edit mode (2026-12-03): double-click a plain
       prefab (or Inspector > Edit Prefab) opens it alone; Save writes the file; Exit restores the scene and its undo
       stack. A variant still instantiates on double-click. Nested prefabs (2026-12-03): saving or instantiating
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
