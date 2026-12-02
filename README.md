# Cocos-style Editor (Rust)

A desktop game editor in the spirit of Cocos Creator 3.8, written in **Rust** with
[eframe/egui](https://github.com/emilk/egui). A separate **Dashboard** program manages projects and
engine versions, and a small **cocos-shared** crate holds what both need. This repository holds
the editor and `cocos-shared/`; the Dashboard and the engine are their own repositories, cloned
beside this one — see `docs/REPOS.md`. The editor is Rust; the game engine stays **TypeScript** (the Cocos engine): the
editor reads your `@ccclass` scripts and never re-implements game logic.

Highlights: dockable panels (Hierarchy, Scene, Game, Inspector, Assets, Console, History, Build,
Extension Manager), undo/redo for every edit, prefabs and **prefab variants**, Unity-style
ScriptableObjects, custom editors written in JSON, Rust or TypeScript (`@customEditor`,
`@customPropertyDrawer`, `@editorWindow`, `@menuItem`), web build/preview, editor-only folders, and
IDE support (WebStorm / VS Code).

## Quick start

```sh
cargo build --workspace         # the editor and cocos-shared
cargo test --workspace          # unit, end-to-end and headless UI tests
cd ../dashboard ; cargo run     # the Dashboard: pick or create a project, choose its engine, Open
```

Projects are opened **from the Dashboard**. Starting `cocos_editor_rs` without `--project` just
starts the Dashboard. To open a project directly (what the Dashboard does):

```sh
cargo run -- --project sample-project --engine "<path to an engine folder>"
```

Other editor flags: `--screenshot <file.png>` (draw ~120 frames, save a picture, exit),
`--select <node name | db://url>`, `--panel <id>`, `--update-ide-api` (headless: write the IDE
declaration files and exit). The Dashboard takes `--screenshot` too.

**Windows toolchain:** this repo builds with the GNU toolchain (`x86_64-pc-windows-gnu`).
`.cargo/config.toml` points `dlltool` at an absolute MinGW path on the original machine; change it
on yours (see `AGENTS.md` → Toolchain).

## Where to read next

| File | What it is |
|---|---|
| `AGENTS.md` | **Start here if you are an AI agent** (or a new developer): rules, commands, traps |
| `docs/HANDOFF.md` | Current state, what was done last, what is unverified, what to do next |
| `docs/ARCHITECTURE.md` | Layers, main types, data flow, where each feature lives |
| `PLAN.md` | The running plan and feature log (done / next), with dates |
| `EXTENSIONS.md` | How to write custom editors (JSON, Rust, TypeScript) |
| `MECHANICS.md`, `mechanics.json` | Values taken from the original (and which are estimates) |
| `docs/REPOS.md` | The three repositories (editor, dashboard, engine), how to clone them side by side |
| `cocos-shared/engine-features/README.md` | TypeScript features shipped into the engine (ScriptableObject, editor API...) |
| `cocos-shared/README.md` | The shared crate (own AGENTS.md); the Dashboard is in its own repository |

## Folder map

```
src/            Rust sources (see docs/ARCHITECTURE.md)
  domain/         pure data: scene, nodes, components, values, schemas, assets, prefabs
  application/    use cases: EditorContext, commands + undo, messages, ports (traits), settings
  infrastructure/ files, manifests, TypeScript reader, build pipeline, engine + IDE files
  extension/      the custom-editor API and the data-driven (JSON) extension
  presentation/   egui: app shell, dock workbench, panels, drawers, menus
data/           JSON the editor is built from: builtin manifest, layout, profile, templates
cocos-shared/   crate cocos-shared (also used by the Dashboard repository): engines, engine-features (TS),
                Dashboard <-> editor contract, theme and drawn icons
extensions/     sample JSON extension (enemy-editor)
sample-project/ a small Cocos-style project used by tests and screenshots
tests/          editor_flow.rs (end to end, no window), ui_drag.rs (whole editor, headless egui)
tools/          make-prefabs.js (sample prefabs)
```
