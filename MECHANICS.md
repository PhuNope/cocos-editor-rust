# Mechanics sheet

Where the numbers come from. `CocosCreator.exe` is the Electron/Chromium shell; the editor
itself is JavaScript inside `resources/app.asar`, and its code files (`*.ccc`) are encrypted,
so there are no native functions to decompile for these features. The values below were read
from the plain-text extension manifests (`package.json`) and layout files inside `app.asar`.
Values marked *estimated* were looked for there and not found.

## What decompiling the program showed (Ghidra, CocosCreator.exe sha256 8013349885…)
- Searched the program's strings for the editor's own words (`wheelSpeed`, `gridColor`,
  `designResolution`, `undo`, `hierarchy`, `inspector.`, `create-node`, `selection:select`,
  `scene:ready`, `ccclass`, `Editor.Message`): every match belongs to Chromium, V8, DevTools or
  Chromium's media decryption — none to the editor. The editor's rules are not native code.
- **0x140e61550** (`FUN_140e61550`, V8 inspector "get script source"): when a script's url
  contains `.asar`, or ends in `.jsc`, `.jsd`, `.ccc`, `.ccd` or `.jsg`, it answers
  "Debugger agent is not enabled" instead of the source; otherwise it returns the text (or
  WebAssembly bytes up to 0x17ffffee). Rule: the editor's scripts are hidden from the debugger.
  The rebuild has no protected scripts, so this rule is noted, not reproduced.
- Consequence: the values below stay sourced from the readable manifests. The protected scripts
  were not decrypted.

## Layout (`static/layout-web.json`)
- Row: left column 0.25 (Hierarchy over Assets), centre 0.5 (Scene 0.7 over a bottom group 0.3: preview/Console/Animator), right 0.25 (Inspector).
- Dock tab height 24 px (`@editor/creator/dist/theme/dist/dock.css`, `dock-tabs { height: 24px }`).

## Scene view (`builtin/scene/package.json` → `contributions.profile.editor`)
| value | original key | value |
|---|---|---|
| grid colour | `gizmos-infos.gridColor` | [166,166,166,255] |
| background (camera) colour | `camera.color` | [48,48,48,255] |
| grid visible | `gizmos-infos.gridVisible` | true |
| 2D origin axes x / y / z | `originAxis2D.*_visible` | true / true / false |
| wheel speed | `camera.wheelSpeed` | 0.01 |
| wander speed | `camera.wanderSpeed` | 10 |
| camera fov / near / far | `camera.fov/near/far` | 45 / 0.01 / 10000 |
| icon size | `gizmos-infos.iconSize` | 2 |
- Zoom per wheel step: `zoom *= (1 + wheelSpeed)^(scroll/4)` — the formula is *estimated*; only the speed is from the original.
- Grid step 50 units with ×5 major lines, min/max zoom 0.05–20, snap 10 units with Ctrl: *estimated*.
- Transform tools W/E/R/T (move/rotate/scale/rect): *estimated* (shortcut table in the scene manifest lists only wander keys).

## Project (`builtin/project/package.json`)
- Design resolution 1280 × 720, fit width true, fit height false (`general.designResolution.*`).
- Canvas placed at (640, 360) — half the design size: *estimated* from the 3.x convention.

## Console (`modules/editor-extensions/extensions/console/package.json`)
- font size 12, line height 24, display date false, filter "all".

## Inspector (`modules/editor-extensions/extensions/inspector/package.json`)
- Label column width 0.3 of the panel (`panel.label_width`).
- Custom-inspector slots: `type`, `header`, `section`, `footer`, `drop` (`contributions.inspector`), with header/section/footer per node component or asset type (`@types/private.d.ts`). Rebuilt as the `ComponentEditor` trait (header/body/footer) and JSON `inspector.component` layouts.
- Property metadata (`builtin/scene/@types/public.d.ts`, `IProperty`): displayName, tooltip, min, max, step, slide, unit, radian, multiline, enumList, bitmaskList, visible, readonly, displayOrder, group, ui. Rebuilt as `PropertySchema`.
- Menu entries Remove / Reset / Move Up / Move Down / Copy / Paste Values / Paste As New / Help Document and "Backward/Forward Selection", "Pin" (from `i18n/en.js`).

## Shortcuts (scene, hierarchy, assets, inspector, console manifests)
ctrl+z undo, ctrl+shift+z redo, ctrl+s save, ctrl+shift+s save as, ctrl+n new scene,
ctrl+c/x/v/d copy/cut/paste/duplicate, ctrl+alt+v paste as child, delete/backspace remove,
ctrl+a select all, esc clear selection, f2 rename, h toggle active, alt+shift+f frame node,
ctrl+1 scene, ctrl+2 assets, ctrl+3 inspector, ctrl+4 hierarchy, ctrl+0 console.

## Node creation (scene manifest menu `create-node`)
Empty node, 2D objects (Sprite, SpriteSplash, Label, Graphics, ParticleSystem2D), UI (Canvas,
Button, Layout, Widget), Camera, Light, 3D objects. UI nodes need a Canvas; one is created when
missing (`canvasRequired` in `CreateNodeOptions`). Duplicate names get `-001`, `-002`
(`nameIncrease`, numbering format *estimated*).

## Component defaults (engine conventions, *estimated* where noted)
- Label: string "label", fontSize 40, lineHeight 40, centre/centre.
- Button: transition COLOR, normal [214,214,214], pressed [211,211,211], hover white, disabled [124,124,124], duration 0.1 s, zoomScale 1.2.
- Camera: clearColor [51,51,51,255], fov 45, near 1, far 1000, ortho height 10.
- Directional light illuminance 65000 lx, colour temperature 6550 K.
- Undo history limit 200 and 800 ms merge window: *estimated*.

## Theme colours
Fill #2C2C2C, tabs #212121, borders #141414, text #CCCCCC, focus #2491E6: *estimated* — the
theme's colour variables are set by encrypted code.
