# Handoff

Where the project stands, so the next person or AI can continue without re-deriving it.
Update this file at the end of every working session (newest entry on top in *Log*).

## State (2026-12-02)
- **Three repositories on GitHub** (`docs/REPOS.md`): this one (editor + `cocos-shared/` in one
  workspace) = cocos-editor-rust, Dashboard = cocos-dashboard-rust (cloned as `../dashboard`,
  depends on `../app/cocos-shared`), custom engine = cc-engine-custom (cloned as `../engine`).
- Builds clean on Windows (GNU toolchain); `cargo test --workspace`: editor 23 unit + 8
  `editor_flow` + 4 `ui_drag`, cocos-shared 3; Dashboard repository 1 — all pass. Both programs start and draw (`--screenshot` checks).
- Two programs: **Dashboard** (projects, engine per project, new project from templates, custom
  engines, which editor program to start; no sign-in) and the **editor** (only opened by the
  Dashboard with `--project/--engine`).
- Feature list and dates: `PLAN.md` → *Done*, *Next*, and the dated sections.

## Recently done
- Dashboard: double-click a project card opens it; drawn trash icon removes it from the list;
  ⋮ menu (Open / Show in folder / Remove).
- Fixed prefab drag-and-drop (egui threw away payloads of the wrong type; `presentation/dnd.rs`).
- Sample prefabs: `sample-project/assets/prefabs/` Slime, Coin, Big Slime (variant of Slime);
  also in the Dashboard's "2D Sample" template.
- Prefab Variants (Unity-like), Original-vs-Variant dialog when dropping an instance into Assets.
- Dirty flag clean again after undoing to the saved state.
- Unity-style ObjectField for asset/node/component references; Add Component search popup.
- Scripts dragged onto Hierarchy/Scene add their component (or create a node).
- Editor API in TypeScript (`@customEditor`, `@customPropertyDrawer`, `@editorWindow`, `@menuItem`,
  `@header`, `@space`, `@hideInInspector`, `@readOnly`, `@textArea`); editor-only folders.

## Not verified (needs a person or a real environment)
- Real mouse use of: the Add Component popup, drag highlights on reference fields, the
  Original/Variant dialog, Dashboard double-click and trash button (logic is covered by tests or
  screenshots; the interactive feel isn't).
- WebStorm auto-import fix (needs WebStorm restarted after "Update API for IDE").
- Comparison of behaviour with the original Cocos Creator panels: its editor code is in encrypted
  `.ccc` files and was not read; colours/zoom/keys marked as estimates in `MECHANICS.md`.
- Running real game scripts in preview (the preview draws the scene; scripts don't execute yet).

## Next steps (suggested order)
1. Prefab edit mode (open a prefab on its own), nested prefabs, per-property override marks
   (bold labels + right-click Apply/Revert one property), Variant overrides list in the Inspector.
2. Run the TypeScript engine in the web preview so scripts execute; Pause/Step in the Game panel.
3. Export scenes/prefabs to Cocos `.scene`/`.prefab` format for the real engine.
4. Scene view: vertex snapping, pivot/center and local/global toggles, camera bookmarks.
5. Asset import settings (.meta), labels, favorites; Animation/Curve/Gradient editors.
6. Floating extension windows as real OS windows (egui viewports); runtime Rust plugins (dylib/WASM).

## Traps
See `AGENTS.md` → *Traps we already hit* (drag-and-drop payload type, popups closing on inside
clicks, missing glyphs, dlltool path, uuid derived from url, editor-only folders).
User-made file to know about: `sample-project/assets/editor/Enemy.prefab` sits in an editor-only
folder, so it is not built into the game.

## Log
- 2026-12-02 — Pushed as three repositories: `cocos-shared` moved into this repository
  (`cocos-shared/`, workspace member), Dashboard and engine are their own repositories;
  `tools/split-repos.ps1` removed; old `engine/editor-bridge/` dropped.
- 2026-12-02 — Split prepared (option A): cocos-shared crate (engines, engine features moved from
  `data/engine-features` to `shared/engine-features`, launch contract, theme), Dashboard crate
  (`dashboard/`, editor program path setting, finds the editor beside it or in `../app/target`),
  `tools/split-repos.ps1`, `docs/REPOS.md`, AGENTS/README for each crate.
- 2026-12-02 — Dashboard double-click/trash icon, drag-and-drop fix, sample prefabs, headless UI
  tests (`tests/ui_drag.rs`), docs for agents (README, AGENTS, CLAUDE, docs/), generator scripts
  moved into `tools/`.
- 2026-12-01 — Prefab variants, dirty-flag fix, ObjectField, Add Component popup, script drops,
  Dashboard app, editor-only folders, TS editor API, Project Setup preferences, WebStorm limit.
- Before — see `PLAN.md` *Done* (dock, panels, extensions, ScriptableObjects, build pipeline,
  prefabs, engine features, IDE integration).
