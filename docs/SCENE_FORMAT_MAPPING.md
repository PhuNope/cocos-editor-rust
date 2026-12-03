# Phase 3.1 — Scene / Prefab format contract (Cocos 3.8.8)

Status: 2026-12-03 — mapping/static fixture check done; strict scene exporter (3.2) and explicit flattened native prefab exporter (3.3) implemented, not compiled or engine-load verified. Runtime integration remains pending. The editor stays Rust and the runtime stays TypeScript.

## Sources and reproducibility

- Editor baseline: [d982f238](https://github.com/PhuNope/cocos-editor-rust/tree/d982f238c441212ecab42416e5e8f1292a83d869): domain scene/prefab/value/schema, builtin manifest, sample assets, build adapter, and shared SceneFormat.ts.
- Engine baseline: [6f485e3c](https://github.com/PhuNope/cc-engine-custom/tree/6f485e3c6f68a148d00db738e866e67dbd80cae9): actual Cocos templates (see fixture README), dynamic deserializer, Scene, Quat.fromEuler, Canvas and Widget.
- Machine-readable inventory: [data/export/cocos38-mapping.json](../data/export/cocos38-mapping.json). Names and kinds are checked against the builtin manifest and native fixtures, not guessed by adding an underscore.
- Run `node tools/check-scene-format.mjs` from the editor root. The pure checkContract function was executed against the pinned source JSON in the GitHub-connected session: 5 fixtures, 51 objects, 8 component schemas, 59 properties, 82 reference occurrences. This is static evidence only; Node CLI in a complete checkout, Cargo, and engine deserialization have not been run.

## Format boundary

Keep editor save files, undo, prefab diff and SceneFormat.ts (EditorScene/EditorNode/EditorComponent) unchanged. SceneFormat.ts documents the EDITOR input, not the Cocos object table. Its interfaces are partial (no next_id, tag, prefab link); do not pretend it validates a native file. Do not edit the synchronized engine copy. Existing FsBuilder writes the open scene, including unsaved edits, to scenes/current.scene.json and the preview JS consumes that internal shape. Do not replace this file before Phase 4 changes its consumer.

Decision: Phase 3.2 targets the native Cocos dynamic JSON object table (not the packed build format) as a separate, opt-in strict export adapter. Recommended build output: scenes/current.cocos.scene; never write over source assets. Phase 3.2 implements the entry point as an opt-in Build checkbox, not Preview. Keep both formats until runtime integration is tested. If native deserialization requires unavailable import metadata, fail with a diagnostic; do not silently switch formats.

## Scene graph mapping

| Rust editor | Cocos 3.8 dynamic JSON | Rule |
|---|---|---|
| Scene.name | cc.SceneAsset._name / cc.Scene._name | asset at index 0, scene root at index 1 |
| Scene.root | asset.scene = { "__id__": 1 } | internal root maps to cc.Scene, not extra cc.Node |
| Scene.nodes | ordered table of cc.Node and component records | reserve indices first, then fill links; preserve children/component ordering |
| Node.id / Component.id | table index for __id__; separate serialized _id string | distinct maps for nodes and components; _id stable per exported asset, never confuse with index or asset UUID |
| parent / children | _parent / _children | reciprocal __id__ refs; scene parent null |
| name / active | _name / _active | direct |
| position / scale | _lpos / _lscale (cc.Vec3) | local, no screen-space conversion |
| rotation (Euler degrees) | _euler (cc.Vec3), _lrot (cc.Quat) | exact engine Quat.fromEuler convention |
| layer | _layer | validate unsigned 32-bit mask, preserve bits |
| components | _components | ordered component record refs |
| Component.type_id | __type__ | builtin registered class id; script class needs explicit registry mapping |
| Component.enabled | _enabled | direct |
| Component owner | node = { "__id__": ... } | reference to owning node |
| Component.props | mapped serialized field names | see inventory; no arbitrary underscore rule |
| next_id | omitted | editor allocator only |
| tag | omitted + diagnostic if nonempty | no native equivalent established |
| prefab link | omitted only in explicit flatten mode | see prefab policy; do not silently lose edit semantics |

Scene root is synthetic in editor; world_affine ignores it. Strict export requires identity root TRS, no components on root and consistent graph. Use canonical scene defaults from actual cc.SceneGlobals template (ambient, shadows, skybox, fog, octree, skin); generate/remap those object refs or use engine-confirmed default behavior. Do not copy scene template IDs or hard-code a root child count. Unreachable node, duplicate node/component id, cycle, missing link, inconsistent parent/child, invalid numeric value or invalid reference: structured error with asset/node/component/property path; no output on fatal error.

Quaternion convention (engine cocos/core/math/quat.ts, Quat.fromEuler): angles in degrees, documented YZX order; take sin/cos of each half-angle as sx/cx, sy/cy, sz/cz, then x = sx*cy*cz + cx*sy*sz, y = cx*sy*cz + sx*cy*sz, z = cx*cy*sz - sx*sy*cz, w = cx*cy*cz - sx*sy*sz. Test mixed-axis rotations against engine, not only Z.

## Tagged values and references

| Internal Value | Native encoding |
|---|---|
| Null | null |
| Bool, String | untagged primitive |
| Int, Enum | integer, ensure JS safe range; check enum constraints where specified |
| Float | finite number |
| Vec2 / Vec3 | inline cc.Vec2 / cc.Vec3 with x,y[,z] |
| UITransform.contentSize | cc.Size with width,height (not Vec2) |
| Color | inline cc.Color, r,g,b,a 0..255 |
| Node(Some(id)) | __id__ for node; for component-typed property resolve unique matching component on referenced node via schema or explicit map |
| Node(None) / Asset(None) | null, unless a required runtime link must be diagnosed |
| Asset(Some(uuid)) | __uuid__ from runtime import/meta resolver, NOT blindly editor UUID |
| Array | recursively encoded elements, with element type context |
| Object {type_id, fields} | registered serializable class ID and recursively mapped fields; unknown class/field contract is an error |

The editor uses FNV-derived UUIDs from db:// URLs (domain/asset.rs). Native SpriteFrame example is an imported sub-asset UUID with @ suffix; raw texture UUID is not equivalent. Require an injected asset resolver to return a runtime UUID for expected asset class (and reject missing/editor-only refs). Do not fabricate @f9941, .meta files, or asset bundles. Node/component refs are in-table indices, never raw numeric Rust IDs. When schema says component_type, a Node value may need component index. Reject ambiguous matches. Null explicit references remain null; do not guess a Canvas camera from hierarchy. An unlinked Canvas or a Sprite with no SpriteFrame may deserialize yet not render as intended: diagnostic, not runtime acceptance.

Script components: editor stores ccclass names (e.g. game.Enemy). Engine classFinder resolves serialized class ID; Creator may use UUID-derived script IDs rather than names. Require registered class ID and serializable field map, validate class availability before export/load. Preserve scalar and nested values with explicit schema; do not emit raw tags or assume deserializeValue handles native graph/asset resolution. ISerializationCallbackReceiver behavior needs E2 verification. Unknown script/class IDs are fatal in strict export. Keep the source props untouched.

## Component mapping inventory

Eight classes and all 59 current schema properties checked against five native fixtures. Important exceptions:

- UITransform contentSize -> _contentSize cc.Size; anchorPoint -> _anchorPoint.
- Canvas cameraComponent -> _cameraComponent points to cc.Camera record, not its node; alignCanvasWithScreen -> _alignCanvasWithScreen.
- Camera clearColor -> _color, remaining priority/visibility/projection/clearFlags/fov/orthoHeight/near/far use explicit inventory. Editor and native camera projection values in fixtures differ (perspective vs ortho); preserve authored value, never copy template projection.
- Widget four booleans combine into _alignFlags: TOP=1, BOT=4, LEFT=8, RIGHT=32. Template 45 = 1+4+8+32. Explicit distances and _alignMode. Center alignment/relative units not represented by editor schema.
- Sprite spriteFrame -> _spriteFrame, trim -> _isTrimmedMode, grayscale -> _useGrayscale; type/fill/size/color explicit. Null frame is not a drawable Sprite.
- Label explicit string/fontSize/lineHeight/align/overflow/style/wrap/color. Native defaults for font family, actualFontSize, system font and other fields require engine verification; do not copy arbitrary sample values.
- Button _target is node ref; colors, duration/zoomScale etc. Click events and state sprite assets are not currently represented.
- Layout type -> _layoutType, not _type. Resize/padding/spacing explicit.
- cc.Graphics editor shape (Sun in sample main.scene) is a preview abstraction, not a native serialized drawing-command list. Unsupported until a runtime drawing strategy is defined. Other unlisted builtins/fields must diagnose, not pass through silently. Therefore sample main.scene is not yet a valid strict end-to-end export acceptance fixture.

## Prefab (3.3)

Plain internal { "__type__": "prefab", root, nodes: [...] } maps to native cc.Prefab at index 0, data references root cc.Node (parent null). Real fixture includes cc.PrefabInfo (root, asset -> index 0, fileId) and cc.CompPrefabInfo (fileId) referenced by node _prefab/component __prefab. Stable file IDs need namespace per asset, separate from transient instance IDs. Native instance/nested override records are not mapped yet. Internal variant { "__type__": "prefab-variant", base, base_url, overrides } is not a native asset. Resolve with existing domain resolve_prefab, validate cycles and missing assets; first milestone explicitly flattened runtime prefab, retaining final properties and topology but not variant inheritance. Require an explicit flatten option/diagnostic. No rewriting source prefab. Full native nested/variant instance round-trip is deferred.

## Implementation sequence and acceptance

1. 3.2: pure Rust infrastructure exporter + data-driven map, injected class/asset resolvers, deterministic two-pass table allocation, typed value encoding and validation. Separate export artifact from legacy preview. Minimal scene fixture with 1 node, transform and UITransform (then Sprite with real asset resolver); Rust tests for IDs, children/component order, types, mixed rotation and strict diagnostics.
2. 3.3: reuse graph/values for plain prefab, resolve and flatten variants explicitly; stable file IDs; tests for nested, variant and reference remap.
3. 3.4/E2: run engine actual deserializer via asset manager with registered script classes and real imported asset dependencies; resolve Details UUID refs (dynamic deserializer records deferred assets), verify node hierarchy, transforms, enabled state, fields and asset values. Check actual runtime render separately. Do not claim byte-compatible with Creator or loadable based only on JSON checks.
4. Phase 4/E3: real runtime preview, keep the old preview until a boot/load smoke test succeeds.

No changes to engine source or synced TS contract in 3.1. Runtime verification, asset metadata/registry, full native instance format, unsupported builtins and editor Phase 2 acceptance remain open.

## Phase 3.2 implementation / usage

In Build panel enable **Export Cocos 3.8 .scene**, then Build. Default off; preview ignores this flag. The exporter reads the current in-memory scene, validates before clearing previous output and emits `<project>/build/web/scenes/current.cocos.scene` beside legacy `current.scene.json`. Native output is recorded in BuildReport. Failure returns first path-bearing diagnostic, preserving previous output if preflight fails. The overall build is not transactional. Source assets are untouched.

Implementation: `infrastructure/scene_export/{mod,graph,values,registry}.rs`. Builtin mapping is embedded JSON. Globals defaults are extracted from the pinned scene-2d fixture, with references rebased to zero in `data/export/cocos38-scene-globals.json` then offset into each output. No runtime code changed. Stable object IDs use URL namespace + kind + editor ID, not object table indexes. Unsaved scene namespace uses name.

For builtins without non-null asset refs, no registry file required. For external assets/scripts, create `<project>/settings/cocos-export.json`, for example (illustrative placeholders, NOT actual runtime registrations):

```json
{
  "assets": {
    "editor-uuid": {
      "runtimeUuid": "actual-imported-sprite-frame-uuid",
      "assetClass": "cc.SpriteFrame"
    }
  },
  "classes": {
    "Health": {
      "classId": "actual-registered-class-id",
      "fields": {
        "hp": {"target": "hp", "kind": "int"},
        "stats": {"target": "stats", "kind": "object", "objectType": "Stats"},
        "targets": {"target": "targets", "kind": "array", "element": {"target": "item", "kind": "node-ref"}}
      }
    },
    "Stats": {
      "classId": "actual-registered-stats-id",
      "fields": {"speed": {"target": "speed", "kind": "float"}}
    }
  }
}
```

Field kinds: bool, int, enum, float, string, vec2, vec3, size, color, node-ref, component-ref (requires component), asset-ref (requires assetClass), flag (requires bit), array (requires element rule), object (requires objectType/class mapping), null. A rule maps source property to exact serialized field; missing/unknown rule errors. Component properties absent in editor data are not generated: engine defaults are used. Asset must be in included non-TS/non-meta build files; registry declares actual imported UUID and expected class. It does not create metadata/import bundles or prove runtime identity/class registration. Those remain E2 tasks. Registry class fields can be explicitly mapped, but native deserializer behavior and callback semantics are unverified. Nonempty tags warn; null Canvas camera or SpriteFrame warns if explicitly present. Prefab links fail by default; Phase 3.3 adds explicit flatten policy. Missing required runtime links may still prevent rendering; successful export is not a runtime-load guarantee. Enum range validation beyond JSON integer/JS-safe range is not yet implemented.

Run `cargo test --test scene_export` (six tests for deterministic graph/forward component ref, globals/Size, mixed Euler/Widget flags, explicit asset/script/nested/array registry, invalid graph/number, unsupported mappings, build preflight/legacy preview); Cargo unavailable in this session, tests added but not executed. Native runtime verification and UI screenshot pending.

## Phase 3.3 implementation / usage

Build panel: **Export flattened prefabs** (default off, ignored by Preview). Exports every non-editor-only prefab from the build walk as a separate native artifact at `<project>/build/web/native-prefabs/<relative asset path>.prefab`. It also permits native scene instance flattening if **Export Cocos 3.8 .scene** is enabled. Both flags are independent; plain prefab-only export does not require native scene export. Legacy copied assets and source files are unchanged. BuildReport.native_prefabs lists artifact paths; warnings record flattened variant levels and nested instance roots. All requested artifacts are prepared before clearing the previous build. Any malformed/unsupported prefab fails the requested export (not partial success).

`PrefabCatalog` indexes runtime prefab files by URL/derived editor UUID, resolves variants UUID-first with URL fallback, uses domain `apply_overrides`, checks missing dependencies, cycles (64 active dependency depth), stale or conflicting overrides and added subtree topology. Nested instances already store fully materialized nodes and overrides; dependency validation does NOT reinstantiate or refresh them from the base. The final snapshot is authoritative. Explicit Flatten drops editor links in the native output, preserves authored transforms, component values and hierarchy. It does not preserve live inheritance or native instance override metadata. Added nested links cleared by apply_overrides are restored in the export copy when IDs are unambiguous.

Common encoder reserves graph indices for nodes/components, writes cc.Prefab at 0 and root cc.Node at 1, appends cc.PrefabInfo per node (root -> 1, asset -> 0, stable fileId) and cc.CompPrefabInfo per component. Prefab _id strings are empty like pinned fixtures; fileId uses the asset namespace, kind and editor ID. No scene globals in prefab. References within the resolved graph are encoded as table indices using the same encoder as scene. Cross-asset refs require explicit registry runtime UUID; export does not import or register dependencies.

Strict preflight rejects ambiguous added-node IDs rather than using the domain's renumbering without Value::Node remap, duplicate graph IDs, missing/removed parents, stale component overrides, dangling values, unsupported fields/classes/assets. Existing editor-side remapping may have produced stale references before export; if an old ID still identifies a different existing node this cannot be detected by export alone. Correct editor-side clone/variant remapping separately. Nonempty tags warn. Flattened prefab fileId format, actual engine deserialize/instantiate and runtime registration are unverified. No byte-compatibility claim.

Run `cargo test --test prefab_export` (7 tests: native metadata/root TRS/forward reference, variant chain/explicit policy, nested snapshot, missing dependency/cycle/stale override, added ID collision, scene instance flatten, build preflight/legacy preview). Not run in this session (Cargo/Rustc missing, direct GitHub DNS failure). Next: Phase 3.4/E2 actual engine load and instantiate, graph/value comparison, fix incompatibilities. No engine source changes.

## Phase 3.4 / Engine E2 acceptance harness

The Rust example generates native artifacts using the actual production exporter, not copied reference tables. Manifest v1 is written last. It exports a minimal scene with Canvas forward camera ref, mixed-axis TRS, SpriteFrame, script scalars/Vec3/nested/array/node and prefab refs, a materialized scene instance, a base prefab, and a flattened variant with transform and label overrides.

```sh
cargo run --example export_runtime_fixtures -- ../engine-smoke-fixtures
# In sibling engine checkout, after npm install:
npm run test:editor-export -- ../engine-smoke-fixtures
```

See [engine smoke documentation](https://github.com/PhuNope/cc-engine-custom/blob/main/docs/EDITOR_EXPORT_SMOKE.md). The engine harness builds ESM using ccbuild and runs Chromium with actual deserialize, Details and instantiate. It validates deferred UUID types and assignments using an explicit in-memory fixture asset map; actual asset-manager import/bundle, texture pixels, director startup, script lifecycle and rendering remain untested. It asserts engine object graph rather than implementing a reverse editor importer. Status: harness implemented, actual Rust build/test, fixture generation, engine build and runtime execution NOT run in this session. Keep E2/3.4 acceptance open and fix failures before real preview.

## Planned extension: managed references and records
See [SERIALIZATION_ROADMAP.md](SERIALIZATION_ROADMAP.md), S6. Existing inline object encoding stays unchanged. Reserve native object table IDs for managed objects before resolving edges; native record encoding and clone semantics require real Cocos proof, otherwise explicit versioned hydration adapter before lifecycle. Do not emit raw editor tags or silently flatten shared references/cycles. Not supported yet.
