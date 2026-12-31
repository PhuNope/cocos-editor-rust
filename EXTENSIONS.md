# Writing custom editors

Everything in the editor is contributed by extensions, including its own panels. There are
two ways to write one, and they can be mixed.

## 1. JSON only — `extensions/<name>/package.json`

The bundled legacy example is embedded; loose folders are not auto-activated after GD16.
For external packages use the reviewed SDK v1 workflow in section 5. A trusted legacy example
is `extensions/enemy-editor/package.json`.

| key | what it adds |
|---|---|
| `contributions.components` | new component types: properties with `kind` (bool, int, float, string, vec2, vec3, color, enum, asset, node, array), `default`, `min`/`max`/`step`, `slide`, `unit`, `enum_list`, `group`, `display_order`, `visible_if`, `readonly`, `tooltip`, `ui` (a named drawer: `slider`, `angle`, `layer-mask`, or your own) |
| `contributions.node_templates` | entries in *Node → Create* with components, preset values and children |
| `contributions.inspector.component.<type>` | a custom inspector: `header` / `footer` widgets and `sections` that group properties |
| `contributions.inspector.asset.<type>` | widgets shown for an asset type |
| `contributions.messages` | what a message does, as a list of actions: `log`, `set-property`, `add-property`, `set-node`, `create-node`, `add-component`, `set-store`, `add-store`, `toggle-store`, `post`, `open-panel` (one undo step per message) |
| `contributions.menu` / `shortcuts` | menu entries and keys that post messages |
| `contributions.asset_types` | file extensions → asset types and icons |
| `contributions.store` | starting values for shared data your widgets bind to |
| `panels` | `simple-json` panels made of widgets |

Widgets: `label`, `help`, `separator`, `button` (posts a message), `progress`, `property`,
`store-number`, `store-toggle`, `store-text`, `swatch`, `row`, `group`, `if`. Text can show
`{prop.hp}`, `{store.wave}`, `{scene.nodes}`, `{selection.name}`, `{selection.count}`.

## 2. Rust — implement `EditorExtension`

```rust
struct MyExt;
impl EditorExtension for MyExt {
    fn info(&self) -> ExtensionInfo { ExtensionInfo { name: "my-ext".into(), ..Default::default() } }
    fn activate(&self, h: &mut ExtensionHost) {
        h.register_component_editor("game.Enemy", Rc::new(MyEnemyInspector)); // header/body/footer
        h.register_drawer("curve", Rc::new(MyCurveDrawer));                  // property drawer by `ui` id
        h.register_kind_drawer(ValueKind::Color, Rc::new(MyColorPicker));    // replace a default drawer
        h.register_scene_drawer("game.Enemy", Rc::new(MyEnemyGizmo));        // scene-view drawing
        h.register_asset_inspector("texture", Rc::new(MyImageTools));
        h.register_panel("my-panel", "My Panel", DockHint::Bottom, Rc::new(|| Box::new(MyPanel)));
        h.on_message("my.action", |ctx, args| { /* use ctx.execute(...) for undoable edits */ });
    }
}
```
Add it next to `CoreExtension` in `presentation/app.rs`. Every edit should go through a
`Command` (`ctx.execute`) so it can be undone.

## 3. TypeScript scripts (the game side)

The game engine stays TypeScript. Put scripts under `sample-project/assets` (or your project's
`assets`); the editor reads every `@ccclass` class on start and on Refresh:
- `extends Component` → a component in *Add Component > Scripts*, fields from `@property`
  (`type`, `min`/`max`/`step`, `range`, `slide`, `tooltip`, `displayName`, `Enum(X)`, arrays
  `[Node]`, asset types like `SpriteFrame`, `@requireComponent`, `@disallowMultiple`).
- `extends ScriptableObject` → a data-asset type (like Unity). Create instances with
  *Assets > Create > ScriptableObject*; they are `.asset` JSON files the game loads with
  `ScriptableObject.fromJson(Type, json)` (see `assets/scripts/ScriptableObject.ts`).
- A field whose type is a ScriptableObject class (`@property({ type: EnemyConfig })`) becomes a
  picker of those assets. In JSON extensions write `"asset_type": "so:EnemyConfig"`, and declare
  JSON-only data types under `contributions.scriptable_objects`.

Search filters: `t:Sprite` in the Hierarchy (component type), `t:texture` / `t:EnemyConfig` in Assets.

## 4. Build-time features for scripts

- `// #if EDITOR` … `// #else` … `// #endif` (also `#elif`, `!`, `&&`, `||`; defines BUILD, WEB, DEBUG,
  PREVIEW and your own from the Build window) and `if (EDITOR) { … }` blocks are removed from
  builds and previews. EDITOR is never true in a build.
- `node.getComponent<T>()` works for classes and for interfaces (`interface IDamageable` +
  `class Health extends Component implements IDamageable`).
- Custom serialization: `@ccclass('Stats') class Stats implements ISerializable { @property … }`;
  a field `@property({ type: Stats }) stats = new Stats()` is edited inline (arrays too).
- Settings pages: add `contributions.settings: [{ "id": "preferences", "sections": [...] }]` to put
  your extension's options into Preferences / Project Settings (`store.<key>` for your own data).

## Layers
`domain` (data) ← `application` (commands, undo, selection, messages, ports) ←
`infrastructure` (files, manifests) and `extension` (the API) ← `presentation` (egui).

## 5. GD16 reviewed Plugin SDK v1

Open **Extension → Extension Manager → Plugin SDK**, select
`extensions/sdk-example/package.json` (or paste the JSON), review the exact
SHA-256 and requested capabilities, then Install (disabled). Enable explicitly.
The dock, inspector, range slider, selected 2D/3D box gizmos and guard hooks
appear immediately; Disable/Remove closes the dock and unregisters contributions.
Authored nodes and their stored values remain in scenes and can be re-edited
when the matching schema is enabled again. Updates need a different version
and digest and are installed disabled pending another Enable.

SDK package names are `sdk.<lowercase-id>`; all message/schema/template/drawer/
store identifiers start with that exact namespace followed by `.`. Declare
exact permissions `ui`, `store`, `scene-edit`, `import-guard`, `build-guard`
as implied by contributions. Own flat component templates and scalar/vec/enum
fields only, bounded declarative widgets, one property-edit batch or native
template creation per message. Foreign component inspector header/footer may
add read-only labels and scoped commands; no hidden fields or overriding core
drawers. Import guard checks actual source bytes in the worker; build guard
checks component count on current/saved snapshot before Build and GD15 queue.
A started core import retains only its immutable admitted data rules, never a
plugin callback or executable job. The plugin catalog is local per project and
not loaded from assets or synchronized to other machines. Loose extension
folders and project package hooks are no longer auto-activated; built-in and
trusted bundled sample remain embedded. Rust compiled-in API remains for
trusted source builds only. No dynamic DLL/Node/WASM or shell/network hook.
