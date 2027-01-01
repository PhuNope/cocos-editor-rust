# Serialized Events V2 — EV0–EV9 (2026-12-11)

Owner direction: replace the existing serialized component callback/event authoring system in custom Cocos Engine (TypeScript) and Rust Editor with an ExtEvents-inspired first-class typed event system. One shipping implementation, not two runtime event systems. Reference: https://github.com/SolidAlloy/ExtEvents (README blob 8e3b21deb88e01cb25b3a388325c6f77fbade9c4 reviewed). ExtEvents documents static/instance listeners, up to four arguments, any supported serializable parameter, named dynamic parameter selection, serialized constants, implicit/custom converters, method filtering/search, type rename recovery, persistent and runtime subscriptions, pre-generation and stripping considerations. Implement our own TypeScript/Rust design; do not vendor C# code or adopt Unity runtime dependencies. Verify license before any future source reuse.


## EV0 inventory / EV1 source baseline (2026-12-31)

See [EV1 SerializableEvent core](EV1_SERIALIZABLE_EVENT_CORE.md) for actual authored callback inventory, standalone typed runtime, strict shared TS/Rust scalar DTO and tests. This is a callable-resolver boundary, not a replacement of the native Button or legacy callbacks yet. EV2 generated registries, semantic method IDs, exact live target resolution, native codec, graph/reference constants, migration and platform gates remain. The illustrative example below is not an integrated authoring API.

## Scope and design decisions

- Proposed public API `SerializableEvent<TArgs extends readonly unknown[] = []>`, `invoke(...args)`, `subscribe(fn)` returning disposable subscription, `once(fn)`, explicit unsubscribe, persistent binding editor operations, prewarm. Names are proposed until EV1 contract. Typed tuples and labels inferred by existing semantic TypeScript host, not generic runtime reflection or manual string IDs. Start with 0–4 parameters (event and listener independently); consider higher arity only after profiling/UX acceptance. Persistent listeners have independent constant/dynamic source per method argument, mapping/reordering/repeating/subsetting event tuple. Runtime subscriptions are not serialized. No implicit JS coercion.
- Replace authored `Component.EventHandler` / `cc.ClickEvent` / `EventHandler[]` and old Inspector event drawer, not the core EventTarget/Node.on/off/emit propagation, capture/bubble, input dispatch, physics notifications or engine/editor internal bus. Those are distinct transport/event semantics; keep their contracts and avoid duplicating dispatch infrastructure. Bridge authored engine notifications to the typed event field exactly once; no double firing.
- Instance target is exact scoped component/object identity, not first matching component on a node. Support Component and ScriptableObject/asset targets; static target stable type ID. Stable project/package-scoped method ID, declaring type ID, signature/parameter IDs and schema revision; use existing semantic metadata/rename aliases; not mutable display names, file names or runtime property lookup. IDs persisted in versioned metadata; reject ambiguity, missing references and incompatible changes; offer explicit remap with undo.
- Public methods discoverable by policy; static/instance categories, inherited methods with stable identity, setters explicitly exposed, non-void side-effect methods can be selected (return discarded), pure/getter methods hidden by default. Explicit `@EventListener` opt-in for non-public methods via compiler-generated legal callable wrapper (not bypassing JS #private); no arbitrary reflection/eval/property path execution. Reject generic unresolved, rest/overload ambiguity and unsupported async/return signatures initially; design async separately. No method executes during Inspector enumeration, asset load, edit-mode preview or build validation.
- Constant arguments use existing schema/serialization and drawers: boolean, number, string, enum, vectors/colors, array, custom serializable objects, asset/SO/component references; compose SerializeReference/SerializableMap when their graph gates pass. Dynamic arguments use stable parameter IDs and type descriptors. Assignability from TypeChecker plus explicit typed conversion registry, allow safe built-in conversions only, no lossy coercion unless explicitly selected. Custom converters generated/discovered deterministically, ambiguity/error diagnostic, no chaining/cycles in v1.
- Runtime invocation deterministic serialized listener order then runtime subscription order; mutations during dispatch apply next dispatch, reentrancy semantics and disposal on owner destroy specified/tested; skip disabled and missing targets with actionable bounded warnings, isolate listener failures by documented policy (no hidden retry). Runtime-only default; disabled state; optional explicit editor-safe invocation later only with explicit user action and sandbox/undo policy. Cache resolved callable and bindings, invalidate on scene/asset unload, registry revision/hot-update; no repeated reflection or per-listener allocations in steady path where feasible. No promise of ExtEvents benchmark parity before measured.
- Shared source of truth is Editor `cocos-shared/engine-features/` and existing generated declarations; sync to Engine `engine-features/` with parity check. Engine native scene graph serializer/clone and built-in components consume same contract; no duplicate Rust game runtime. Editor schema/value, semantic generator/metadata, drawers, scene_export and build are integration points. Current source audit: Engine `cocos/scene-graph/component-event-handler.ts` resolves node, component type and method string, string customEventData; `cocos/ui/button.ts` imports it; complete usage audit mandatory EV0. Editor `src/domain/{schema,value,semantic}.rs`, `src/infrastructure/{semantic_generator,semantic_metadata,scene_export,build}`, `src/presentation/{drawers,core_extension,object_field}.rs` and shared features exist; exact old drawer/serialized import mapping inventory still pending.
- Native scene/prefab/ScriptableObject nested event data, stable listener IDs for prefab override/reorder, reference remap on clone/instantiate, cross-scene references only under explicit existing scope, graph validation before lifecycle. Versioned editor/native codecs, preserve unknown/broken bindings as repairable data (never invoke). Copy/paste, undo/redo and multi-selection transactions; no scene dirtying on discovery.
- Build-time generated callable registry, retain listener-only functions/converters/serialized types in minified tree-shaken builds; use existing semantic toolchain (TS7 migration separate), module graph and feature clipping; no compiler/Node/reflection dependency in player. All build roots include scenes, prefabs, SO, nested managed graphs and external bundles. Manifest declares required stable IDs/schema/registry ABI; signed DLC/hot update may only activate compatible capabilities, missing method/ABI fails pre-activation with diagnostics; preserve previous output on failure. Web/mobile/PC actual target gates; no claim of parity until measured. Dashboard no feature implementation needed, only existing version/compatibility workflow.

## Work packages

| ID | Engine/shared work | Rust Editor work | Acceptance gate |
| --- | --- | --- | --- |
| EV0 | inventory all EventHandler/ClickEvent/emitEvents sites, serialized classes, public exports, JSB/native and test fixtures; ADR | audit old event drawer/import/native export/semantic/build/prefab paths | reviewed inventory + migration map + baseline tests; no deletion |
| EV1 | shared typed event core, schema/IDs, subscriptions and dispatch rules; sync | strict DTO/schema validation + golden fixtures | typed tuple compile-time positive/negative, dispatch order/reentrancy/lifecycle unit tests, cross-repo contract parity |
| EV2 | persistent bindings registry and cached invocation, static/instance, converters | semantic TypeChecker discovery with generated method/param IDs, rename/alias and exposure metadata | actual generated callable invocation, no eval, ambiguous/private/pure filters, dynamic mapping and constants |
| EV3 | native encode/decode/clone, managed graph/reference hooks | scene/prefab/SO export/import + typed value editors | real SceneAsset/Prefab/SO load before lifecycle, duplicate components and remap, nested data/override roundtrip |
| EV4 | built-in event field integration (Button first, then Toggle, Slider, ScrollView, EditBox, PageView, animation/etc only after audit) | searchable grouped method picker, drag target/component selector, +instance/+static, reorder, enabled state, dynamic/constant toggle, typed drawer, conversion picker | egui pointer/undo tests + real browser button invokes selected method once; existing Node event semantics unchanged |
| EV5 | generated registry, stable aliases, build roots and prewarm | semantic/build validation, missing listener diagnostics, reference/usage search and repair | clean/minified build, rename/move, invalid method/signature, no runtime TS compiler; preserve output on failure |
| EV6 | content/bundle registry compatibility and feature clipping | dependency/ABI manifest, bundle validation, diagnostics | remote compatible bundle, incompatible/new missing callback rejection, signed update rollback; feature removed only when no roots |
| EV7 | migrate all audited built-in and custom authored call sites | offline transactional converter for old cc.ClickEvent and project data, dry run/report/backups, idempotence, explicit repair for ambiguous targets/string custom data | golden legacy fixtures, deterministic conversion, undo/rollback/no lost data, all authored call sites migrated |
| EV8 | delete obsolete EventHandler/ClickEvent authored runtime/export paths and temporary migration bridges; retain only offline importer | remove old drawer/schema/new authoring path, legacy fixtures only for conversion | repository scan allowlist for migration fixtures, no legacy runtime dependency, full regression + real native/web/mobile/PC matrix (unsupported targets explicitly blocked) |
| EV9 | profile cold/warm invocation, allocation and size; docs | profiler/debug listener usage, examples, manual UI acceptance | measured budgets vs baseline, CI parity, documented migration, release only when owner approves |

EV0/EV1 can proceed independently while physics work continues; EV2 depends on semantic IDs; EV3 on serialization graph contracts; EV4 requires EV2/EV3; EV5/EV6 depend on build/content/feature clipping gates; EV7/EV8 after real integrated parity (no early deletion). No mandatory gate removal, no fallback old runtime after EV8. Until EV8, legacy is migration baseline only. Existing physics PH2d.5.3c.4g.13 remains active critical path. No tag/release.

## Example authoring (illustrative, not shipped)

```ts
@property(SerializableEvent)
onDamage = new SerializableEvent<[amount: number, source: Node]>();

// event.invoke(25, attacker)
// Inspector: Health.applyDamage(amount = dynamic: amount,
//                               source = dynamic: source)
// Another listener: AudioService.play(cue = constant: "hit")
```

The semantic generator must infer the tuple and field schema; decorator syntax and registry API finalized in EV1. No API or runtime implementation claimed by this roadmap.

## EV2 callable registry checkpoint

[EV2 implementation and qualification](EV2_CALLABLE_REGISTRY_PLAN.md): checked TypeChecker discovery, stable declared IDs and explicit alias recovery, legal generated source overlay bridges, exact target scope registry and cached static/instance invocation, typed explicit scalar conversions and Rust catalogue admission. Native event persistence and production integration remain EV3–EV5 gates.

## EV3 Native managed event value

[EV3 native serialization plan](EV3_NATIVE_EVENT_SERIALIZATION_PLAN.md): event wire in S6 managed graphs, exact component/SO targets and self, checked callable snapshot, stable listener override/remap, native scope before lifecycle, clone and disposal. EV4 replaces Inspector/built-in events, EV5 production build activation. Existing scalar callable contract is unchanged; unsupported non-scalar arguments remain gated.

## EV4 Event Inspector and built-in notifications

[EV4 Inspector plan](EV4_EVENT_INSPECTOR_PLAN.md): checked detached picker, exact drag/select target, method grouping, arguments and converters, native UI owner fields and once-only authored dispatch. Legacy migration remains EV7; production build integration remains EV5.

## EV5 Production event module & native package

[EV5 production build plan](EV5_PRODUCTION_EVENT_BUILD_PLAN.md): target-scoped generated registry, minified Release, exact native import closure, prewarm, manifest ABI and hash admission, saved scene/prefab/SO roots, usage/alias repair and transactional rollback. Requires matching compiled Cocos engine host; legacy GD15 not silently activated. EV6 external content and clipping remain separate.

## EV6 content ABI and signed admission

[EV6 compatible content bundle plan](EV6_CONTENT_BUNDLE_ABI_PLAN.md).

## EV7 offline migration

[EV7 migration plan and qualification](EV7_EVENT_MIGRATION_PLAN.md): reviewed transactional conversion and built-in scalar notification coverage; EV8 retains deletion gate.

## EV8 sole authored-event runtime

[EV8 removal and admission plan](EV8_REMOVE_LEGACY_EVENTS_PLAN.md): old runtime and new authoring deleted; offline migration and rejection inventory remain. EV9 profiling next.

## EV9 measured qualification

[Implementation](EV9_EVENT_PROFILING_PLAN.md) and [capture / benchmark / migration guide](EV9_EVENT_PROFILING_GUIDE.md): precomputed argument plans, cached runtime snapshot, explicit bounded profile capture, Windows Editor read-only snapshot inspection, measured minified event module against exact EV8. Actual native WebGL2, not JSB/mobile qualification; no release.
