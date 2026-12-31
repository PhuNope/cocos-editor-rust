# EV8 — Sole typed authored-event runtime

## Scope

Remove the old Cocos Component.EventHandler / cc.ClickEvent implementation, native serialization schema, all audited legacy authored arrays, GD3d SerializableSignalBinding runtime and bridge, and legacy Rust Signals panel/new authoring/export. All built-in owners use their existing typed SerializableEvent at the original notification point. Node.on/off/emit, physics, HTML parser, animation event transport and Editor APIs are not replaced. Typed listeners and runtime subscribers still dispatch once; edit mode never invokes them.

EV7 offline migration remains the only legacy importer. Even empty old fields are cleaned without creating new listeners; nonempty custom/ambiguous/mixed data needs explicit reviewed repair. Retired raw native records and property keys are rejected before Cocos construction/class lookup (dynamic JSON, CCON document, compiled class layouts and packed class lookup), including native production base and signed content admission. Rust native export, ordinary game stage, production package and content builder fail closed. Build TypeScript rejects explicit old Cocos API imports and property access against an older declaration file, rather than issuing a runtime fallback. Source-copy path also rejects known retired patterns. User-defined unrelated types are not deleted. Old compiled/packed data needs its authored source migrated and rebuilt; no old codec compatibility shim.

## Offline migration and compatibility

Project Health → EV7 remains the offline command entry point. Old GD3d format parser is isolated under signals/legacy_offline; no new schema, writer, panel or export references it. Use reviewed plan/apply/undo, stable IDs, backup and exact digest checks. Any native base or external content built with old authored fields must be rebuilt on matching EV8 engine. Existing arbitrary custom TS code must migrate in IDE, typed arguments explicit. Original legacy fixtures retained solely in tests/fixtures/event-migration and negative native smoke controls. Static current fixture schema and actual Cocos typed clone/variant/dispatch oracles replace the old runtime fixture.

The checked-in generated native-preview JavaScript was an upstream snapshot predating typed registry: remove it so an old executable runtime is not shipped. Retain exact original two physics WASM assets for comparison, not a runnable native-preview package. JSB public aliases updated in source. Native preview source must be rebuilt and qualified before distribution; no other runtime platforms claimed from Windows Editor/WebGL2 tests.

## Gate and deployment

- Repository source scan allowlists only rejection inventory and offline legacy schema, checks no old authoring routes, generated old runtime or Cocos constructors.
- Real compiler source validation, actual Rust offline migration with transactional undo and stale guard; old field/class rejected without constructor or class finder. Actual native AssetManager rejection; old compiled class ID/layout negative.
- Typed GD3d successor uses six stable listener rows; ordered string/number/bool action, disabled rows, exact refs, prefab/variant clone independence, no load invocation, wrong type ref rejected before mount, Node click once.
- Preserve existing EV1–EV7 checks and signed content. Independent EV5/EV6 exact assertion counts unchanged. Windows Editor only; actual browser WebGL2 and MSVC CI; physical Android/iOS/PC-native (including JSB preview) not qualified because native runtime toolchain/devices unavailable. No platform support claim or tag/release.
