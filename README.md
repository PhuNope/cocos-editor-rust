# Cocos-style Editor (Rust)

> **Windows-first (2026-12-25):** Windows x64 MSVC is the sole active Editor host until completion. Download tested preview ZIPs from [Windows Editor preview ZIP](https://github.com/PhuNope/cocos-editor-rust/actions/workflows/windows-preview.yml); extract and run `Run-Editor.cmd`, or `Run-Shared-Mesh.cmd` to open Shared Crystals and select Left. Engine game targets remain independent. Linux/macOS Editor work is deferred.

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

Open an exact authored scene with `--project <folder> --scene "db://assets/scenes/runtime-shared-mesh.scene"`.
Use `--check-scene` alongside these arguments for a read-only JSON startup diagnostic without opening a window.
In Scene View, **Layout** previews pivot Align X/Y or Distribute X/Y for selected direct static mesh owners.
Frame Layout fits the preview, Apply edits in one Undo step, and Cancel leaves the scene unchanged.
**Pivot gap** and Gap X/Y use explicit world pivot spacing, with Start, Center or End fixed.
**Bounds X/Y** aligns the selected meshes' real indexed XY extrema to the first selected; supports XY scale and Z rotation.
**Edge Gap X/Y** packs real indexed bounds at the same numeric world-unit gap; Start/Center/End anchors the aggregate group min/midpoint/max. Zero means touching. **Distribute Edges X/Y** equalizes real gaps within the original aggregate bounds (3+ meshes; rejects insufficient space). Preview, Frame Layout and Apply (one Undo) use the same bounds; Save Scene separately.

Other editor flags: `--screenshot <file.png>` (draw ~120 frames, save a picture, exit),
`--select <node name | db://url>`, `--panel <id>`, `--update-ide-api` (headless: write the IDE
declaration files and exit). The Dashboard takes `--screenshot` too.

**Windows toolchain:** active preview and CI use `x86_64-pc-windows-msvc`. The older GNU configuration remains historical; see `AGENTS.md` → Toolchain.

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

## Play Camera V2 on Windows or Linux

Use a trusted sibling checkout of cc-engine-custom with matching Camera
frame, stream, input and pilot contracts. The following PowerShell example starts in the Editor repo
with Rust MSVC, Node 22 and Chrome installed. Prepare the Engine once per
dependency change.

```powershell
Push-Location ..\engine
npm.cmd ci --ignore-scripts --no-audit --no-fund --registry=https://registry.npmjs.org
npm.cmd run build:debug-infos
Pop-Location
$env:COCOS_MANAGED_GAME_NODE = (Get-Command node.exe).Source
$env:COCOS_MANAGED_GAME_ENGINE = (Resolve-Path ..\engine).Path
$env:COCOS_MANAGED_GAME_CHROME = "$env:ProgramFiles\Google\Chrome\Application\chrome.exe"
cargo run --locked -- --project sample-project --engine "$env:COCOS_MANAGED_GAME_ENGINE"
```

Adjust the three absolute host paths for your installation. Linux needs the
same variables, a working Chromium sandbox and a writable delegated cgroup v2
with cgroup.kill. The editor will fail closed without containment. Windows
uses a Job Object. Use only trusted tools and projects.

1. In Assets, open `scenes/runtime-camera.scene`. Leave prefab editing first.
2. Press **Play Camera V2**. Allow time for the Engine compile. Game shows
   **Live · click image for input** and an advancing Director count.
3. Enable **Pilot demo** in Game. Click or drag in the image to place the
   ship. A green outline marks input capture. Use WASD or the arrows to
   fly and Space to recenter. Uncheck the demo to return to the original
   blue clear. The ship exists only in this session.
4. Press **Esc** or click outside the image to release controls. Capture also
   ends when Game is hidden or the window loses focus. Editor shortcuts are
   suspended during capture.
5. Press **Stop Camera**. Change the Camera clear color and run again to see
   the new color. Editing the scene does not change the running snapshot.

Use one active solid-clear Camera, with no prefab links. To test an
authored image on WebGL2, open **scenes/runtime-sprite.scene** and press
**Play Camera V2**. Game should show a multicolor diamond on blue. Stop,
move Signal or change its tint, then play again. To use another image,
assign a project PNG to Signal → Sprite Frame. Keep SIMPLE, CUSTOM size,
one active direct child per Sprite with UITransform, and a layer included
by the Camera. Use PNGs up to 4 MiB and 1024 pixels per side.

Open **scenes/runtime-sprite-layers.scene** and press **Play Camera V2**.
The Signal diamond appears above three panels sharing panel.png. Stop,
select Violet, set **Sorting2D → Order in Layer** to 20 and play again.
Violet now covers Blue while Signal remains in front. Add Sorting2D to
a Sprite for Background, Default or Foreground. A higher order wins
within a layer. For ties the later sibling wins. Without Sorting2D a
Sprite uses Default and zero. This preview allows 64 Sprites, 16 distinct
PNGs and 16 MiB of decoded data including headers.

![Sprite layers example](docs/diagrams/camera-v2-sprite-layers.svg)

Canvas, custom materials, grayscale and atlases are unsupported.
Check Console for errors. Game attempts up to 30 captures
per second while interacting and up to 10 at rest. Actual rates depend on
rendering and PNG transport. Repeated images reuse the texture. The Director count is sampled
before each capture. Gameplay scripts, text input and wheel events are not supported.
Outside capture, Ctrl+P keeps the existing preview target.

![Camera V2 Pilot controls](docs/diagrams/camera-v2-pilot.svg)

### Render Objects · Play Camera V2

Open sample-project/assets/scenes/runtime-render-objects.scene and select
Main Camera → v2.RenderObjects. Play Camera V2 shows the right half of
Signal in lime. Stop, select Not Equal (Outside) and play again to swap
sides. Off covers the entire diamond. Disable the component to return
to the original image. Set Camera visibility to include all Sprite layers.
Filter Objects uses node layer bits independently of Sorting Layer.
The [roadmap](docs/RENDER_OBJECTS_ROADMAP.md) covers project materials
and broader renderer features.

### Material Asset · Camera V2

Open sample-project/assets/scenes/runtime-sprite-material.scene. In
Main Camera → v2.RenderObjects choose Override Material → Material Asset.
Drag aurora.mtl from Assets to Material or use the picker. Play Camera V2.
Pass Index 1 colors the right half cyan above and pink below. Stop, set
Pass Index to 0 and play to see a rose half. Disable the feature to see
the original. Keep aurora.effect.meta next to the Effect. This uses the
[Sprite fragment subset](docs/contracts/managed-game-camera-sprites-v1.md)
and a trusted project shader. Edit the .mtl or .effect, then restart Play.

### Prism · Camera V2
Open sample-project/assets/scenes/runtime-prism.scene. Main Camera →
v2.RenderObjects uses prism.mtl. Play Camera V2 with Pass Index 1 to see
yellow above mint on the right. Stop, select 0 and play to reverse them.
Both use the same fragment program. The RO_FLIP define changes the UV
in chunks/flip.chunk, included through chunks/prism.chunk. The texture
comes from prism.png. See the [binding rules](docs/contracts/managed-game-camera-sprites-v1.md).

### Material Inspector · Camera V2
Select prism.mtl in Assets and choose Pass 1 in Inspector. Toggle RO_FLIP
to change the detail UV, or edit Main Color and drag a runtime PNG onto
Detail Texture. Changes save to the shared .mtl immediately. Undo and
Redo also update the file. Use Reload after editing in another program.
The pass tabs select what to edit. The Camera's Render Objects Pass Index
selects what to draw. Stop and restart Play Camera V2 in runtime-prism.scene
to see the change. The Inspector shows existing Camera V2 fields only.

### Multiple sampler inputs
Use the matching Camera V2 Engine for the updated Prism project.
Select prism.mtl → Pass 1. The white panel.png in Mask Texture preserves
the original detail colors. Drag signal.png onto Mask Texture, then restart
Play Camera V2 to multiply the right half by the signal colors. Undo restores
panel.png. The other pass keeps its own values.

### Numeric properties in Material Inspector
Update the Editor and Engine together. Open runtime-prism.scene and select
prism.mtl → Pass 1. Use uGain (0–2) for brightness, uBias for an additive
offset, uOffset for UV translation, uTint for RGB and uScale for RGBA.
Set uGain to 0.5 and restart Play Camera V2. Only the right half darkens.
Undo restores the shared Material. The camera Pass Index selects the draw
pass independently of the Inspector tab. See the [property syntax](docs/contracts/managed-game-camera-sprites-v1.md).

### Ordered Renderer Features · Camera V2

Use cc-engine-custom ea5d4b5 or a later checkout with the matching
Sprite stack contract. Open sample-project/assets/scenes/runtime-render-features.scene
and select Main Camera. In Play Camera V2, Coral covers Lime on the
right half of Signal. Stop, move Coral up, then play again to see Lime.
Undo and redo work on the authored scene.

Use **+ Render Objects** on a Camera to add a feature. Expand a numbered
header to rename, duplicate, move or remove it. Its checkbox controls
participation. Before Transparent runs before the world Sprite base,
After Transparent runs after it. Within each event, the list runs from
top to bottom. Stop and restart Play after edits. Up to 16 features are
supported. Each Material Asset entry selects its own Material and Pass Index.

### Multiple project Materials · Camera V2

Open sample-project/assets/scenes/runtime-material-stack.scene and select
Main Camera. Aurora outside uses Pass 0 with Not Equal to tint the left
half rose. Prism inside uses Pass 1 with Equal to sample a flipped detail
texture on the right. Stop, change Aurora to Pass 1 and restart Play.
The left half should split into cyan and pink while Prism stays unchanged.

Repeated Material/pass pairs share one packet record. The combined
Material source packet must fit 1 MiB. Sprites and shader samplers share
the limit of 16 unique PNGs and a 16 MiB decoded texture packet.
