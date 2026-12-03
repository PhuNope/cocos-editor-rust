# SerializeReference / SerializeRecord / SerializableMap — shared Editor + Engine roadmap

Status: planned, 2026-12-03, owner request. Editor baseline d5f70e304865faa97494e9d5e6bb441ccb5c2493; engine a63bed3e2517e520794bf3be0de2dd05d1bec1c5. Source of truth for shared TS remains cocos-shared/engine-features; sync to engine when implemented. No public API, storage format or runtime feature changed in this session.

References: Unity managed references https://docs.unity3d.com/6000.0/Documentation/ScriptReference/SerializeReference.html ; managed ID utility https://docs.unity3d.com/6000.0/Documentation/ScriptReference/Serialization.ManagedReferenceUtility.html ; TypeScript Record utility type https://www.typescriptlang.org/docs/handbook/utility-types.html#recordkeys-type ; Cocos property decorator https://docs.cocos.com/creator/3.8/manual/en/scripting/decorator.html . SerializeRecord is a project-specific extension for TypeScript dictionaries, not a Unity built-in attribute.

## Baseline and contract decisions

Current Serialization.ts recursively serializes enumerable own fields, uses js.getClassByName, falls back to {} for missing classes, and has no graph identity/cycle guard or typed dictionary. Rust Value/ValueKind stores inline Object and Array, Node/Asset refs; PropertySchema has element_kind and object_type but no recursive record/managed-ref schema. Native exporter uses explicit field rules and Cocos table indices, not the editor tagged JSON. Extend additively; existing ISerializable by-value objects, ScriptableObject and node/asset refs retain semantics. Do not infer identity from equal field values.

Proposed API names exactly as requested: SerializeReference and SerializeRecord exported from cc; lowercase aliases optional after consistency review. API spelling/examples below are a target contract, not working code. Decorators register serialization metadata as well as Inspector metadata; cannot be noop hints. Integrate with @property metadata without double registration or depending on decorator order. Explicit runtime schema for TS generics and erased interfaces. Prefer compiler/AST schema extraction integrated with M2/M3; do not use regex as a general TS parser.

### SerializeReference

- @SerializeReference(BaseClass) field: BaseClass | null; @SerializeReference({base: BaseClass, collection:'array'}) fields: (BaseClass|null)[].
- @SerializeReference({interfaceId:'game.IAttack'}) for an explicitly registered interface token and implementations, not structural guessing or a runtime interface constructor. Allow registered concrete serializable classes only; abstract classes not instantiable. Use stable class IDs independent of JS minification, rename aliases/migration, metadata inheritance. No arbitrary constructor from file path/eval.
- Managed objects live in a host (one Component or one ScriptableObject asset; nested inline fields use same host). Shared identity and cycles within host; no implicit cross-component/asset identity, use Asset/Node/Component references for external objects. Copying/instantiating a host deep-clones its managed graph once, preserves aliasing and cycles within clone, no references shared to original unless explicitly external. Null distinct from missing/unresolved type.
- Persist host-local stable string managed IDs separately from NodeId, ComponentId, prefab fileId, asset UUID and native table indices. Proposed host metadata version, managed_objects keyed by ref ID, {type_id,schema_version,fields}; tagged values {t:'managed_ref',v:'r1'}; null stays {t:'null'}. Exact envelope chosen after migration spike. Stable IDs retained on save/reorder/undo, generated once for new objects; never derive from list position. Remove unreachable objects only through explicit safe cleanup after reference analysis; preserve missing-type payloads and undo.
- Two passes: validate and allocate all registered objects, then hydrate typed fields/link references; resolve external assets/nodes/components before post-deserialize callbacks and lifecycle. onBeforeSerialize/onAfterDeserialize called once per object per operation with documented deterministic ordering; no callbacks on partial graph or failed decode. Guard reentrant hooks, excessive depth/size, malformed refs/duplicate IDs. Unknown type remains a recoverable raw placeholder in editor, strict export reports path and fails until repaired or explicitly replaced; no {} fallback. Runtime fail policy explicit, no silent loss.

### SerializeRecord

- @SerializeRecord({key:'string', value:'number'}) counts: Record<string,number> = {}; @SerializeRecord({key:{enum:DamageType}, value:{type:DamageConfig}}) configs: Partial<Record<DamageType, DamageConfig>> = {}. Proposed runtime schema descriptor for primitive, enum, registered inline object, asset/node/component ref, array, nested record or managed_ref. A value rule such as {managedRef:AttackStrategy} composes with the reference graph; type descriptors not inferred from erased generics. Support string and numeric/enum keys; symbol keys unsupported, object keys use SerializableMap (S3b) rather than Record; Set remains deferred. Numeric keys normalize to canonical JS property strings; reject collisions (1 and "1"), invalid enum, duplicate keys. Finite/safe numeric key constraints explicit. For fixed enum/literal keys distinguish full required Record from Partial; missing required keys diagnosed or explicit defaults. No silent overwrite, coercion, or dropping data.
- Proposed tagged {t:'record',v:[{key:'fire',value:{t:'int',v:10}}]}; stable canonical key ordering for diff/save (Record does not promise custom insertion order); UI row draft not committed until key valid/unique. Record uses own enumerable keys only, safe own-property definition or null-prototype dictionary; guard __proto__, constructor, prototype and reserved metadata keys, never Object.assign untrusted objects onto class prototypes. Reject unsafe keys explicitly; no prototype pollution. Null vs empty record distinct under nullable schema. No guarantee every JS object is serializable.
- Inspector add/remove/rename/search key, enum dropdown, typed nested value drawers, validation, multi-edit only compatible keys/types. Rename atomic, collision error, override semantics documented. Keep record key escaping separate from dot/bracket property paths; typed path segments, not string split.

## Storage / example (illustrative)

```json
{
  "serialization_version": 1,
  "props": {
    "primary": {"t":"managed_ref","v":"r1"},
    "secondary": {"t":"managed_ref","v":"r1"},
    "damageByType": {"t":"record","v":[{"key":"fire","value":{"t":"int","v":20}}]}
  },
  "managed_objects": {
    "r1": {"type_id":"game.MeleeAttack","schema_version":1,"fields":{"damage":{"t":"int","v":20}}}
  }
}
```

Existing files without new fields read as old schema; no auto rewrite to managed references. Version/backup migration, unknown fields and missing-type payload retention, explicit repair. New format gated against older editors to prevent destructive save. Rust domain pure typed graph/record model with finite traversal and validation; schema descriptor recursive (including nullability, key constraints, class/interface filter, value kind, collection). No TS object instances in Rust. Application commands own mutation, undo/redo, cloning/remapping, reference cleanup and schema migration; infrastructure owns JSON, TS parser, native exporter; presentation draws values via existing registry. No direct file mutation by Inspector.

## Work packages — Editor 9.6 / Engine E8.2-S

| ID | Scope | Acceptance |
|---|---|---|
| S0 | Audit current ISerializable/SO, native Cocos dynamic/compiled serializer and clone, schema/import/export/prefab paths. Pin fixtures, versioned contract, test decorators and class registry. | Contract agreed by both repos; legacy fixture reads unchanged; native object table proof of concept. |
| S1 | Recursive schema and public decorators, stable type registry and explicit class/interface tokens, inherited metadata, declarations/index.ts/source sync, TS parser/AST, diagnostics. | Mixed decorators/array/record nested schema, abstract/missing/wrong subtype rejected; IDE and runtime exports agree. |
| S2 | Managed reference graph codec and Rust model, two-pass identity/cycles, null/unknown types, callbacks, bounded graph validation. | a===b after load, cycle a.next.next===a, callbacks once after link resolution, missing class recovery, invalid/dangling/duplicate ID error; by-value unchanged. |
| S3 | Typed Record codec/model/schema, key normalization and validation, enum/Partial, nested values and managed refs, prototype safety. | Scalar/object/array/asset/managed-ref record roundtrip, numeric/enum key collision, null/empty, malicious keys rejected, deterministic output. |
| S4 | Inspector subtype picker, Create/Reuse/Replace/Clear reference, shared-ID indicator, cyclic graph collapsed links, missing type recovery, record rows/typed drawers. | Type picker filters concrete assignable types; no infinite recursion; add/rename/delete/replace single undo; multi-edit compatible only; source preserved. |
| S5 | Prefab/Variant/SO integration: host-local IDs, graph clone/remap, typed override paths by ref ID and record key, apply/revert/flatten, add/remove/rename semantics, schema migration. | Two instances independent with same internal aliasing/cycles, shared SO refs preserved, nested/variant override reorder and undo stable, stale refs diagnostic. |
| S6 | Native export/load: allocate managed objects into Cocos table once per host, __id__ for graph edges, typed record representation after real native serializer/clone spike; resolver for external refs and class IDs. If native direct field encoding cannot preserve record/graph, versioned runtime adapter with explicit hydration before lifecycle, not raw tags ignored by Cocos. | Extend Rust generator and engine E2 smoke: native deserialize, instantiate, real type/identity/cycles and record properties; actual asset-manager and lifecycle after E7/E3. Strict preflight rejects unsupported fields and keeps previous build. |
| S7 | Regression, performance, security and docs: deterministic serialization, quotas, malicious keys, malformed file/type registry, hot reload migration, source maps, web/native parity where supported. | cargo tests, TS declaration/runtime tests, actual Editor reopen/undo and engine smoke; measured large graph/record budget, no Node runtime, no claim parity before execution. |

G0/E2/M2 existing priority remains; S0/S1 can start independently, S2–S5 after format contract and schema foundation; S6 actual runtime requires E2/E5 and E7 asset integration for external refs; S7 acceptance before marking supported. Rendering R1/R2 can consume this foundation for polymorphic pass/feature config and named profiles; cross-asset sharing still SO UUID refs, not managed graph across hosts. This does not independently approve or implement the prior proposed SO render pipeline API. E8.2-S counterpart in engine plan; no tag/release.

## S3b — SerializableMap<K, V> / SerializeMap (planned)

Owner requested a separate type with object keys. Export a generic class SerializableMap<K,V> from cc, backed by native ES Map through composition, and @SerializeMap({key: ..., value: ...}) field metadata. Explicit descriptors are required because TS generics are erased. No Node runtime, no parallel key/value arrays, no automatic conversion of Record or arbitrary Map. Proposed API:

```ts
@SerializeMap({key:{asset:ItemConfig},value:'number'})
items = new SerializableMap<ItemConfig,number>();

@SerializeMap({key:{managedRef:AttackStrategy},value:'number'})
weights = new SerializableMap<AttackStrategy,number>();
```

- Map-like constructor/size/set/get/has/delete/clear/keys/values/entries/forEach/iterator; preserve insertion order, supported SameValueZero semantics (including +0/-0). Same object key updates value, distinct equal-field objects remain distinct. No stringify, field equality, or structural hashing. Updating key fields does not change identity; delete/reinsert appends.
- First milestone supports non-null string/finite number/boolean/enum, registered managed objects, ScriptableObject/asset, scoped Node/Component keys with explicit descriptors. Object keys must be reference schema, not inline by-value objects. Null/undefined, NaN/Infinity, symbol, bigint, functions, unregistered objects, arbitrary cyclic collection containers, Set/WeakMap deferred. Values use recursive typed schema, nullable values, arrays, nested records/maps and managed/external refs. Managed object cycles supported via S2.
- Persist ordered entries, e.g. {t:'map',v:[{key:{t:'managed_ref',v:'r1'},value:{t:'int',v:20}}]}. Use host-local managed ID or canonical asset UUID/subasset or NodeId/ComponentId, never memory address or display name. Cross-host sharing only explicit external refs; standalone SO cannot reference scene nodes/components absent future scope contract. Canonical runtime resolver must return same loaded object for same reference. Detect duplicate key and conflicting aliases resolving to same object; do not silently drop entries. Allocate managed objects then resolve keys/values and external refs, populate ordered map, callbacks/lifecycle after complete hydration. Missing class/key payload retained in editor; strict export fails. Bounded traversal and schema validation.
- Rust ordered map entries and recursive key/value descriptors. Inspector add/remove/change key, primitive/asset/node/component/ref picker, typed value drawer, duplicate validation, shared ID indicator, missing-key repair. Commands atomic and undoable; preserve order on save, key identity in typed prefab override paths, explicit key replacement = remove/insert. Clone remaps internal keys and values together; independent managed graphs, shared external assets, preserve aliasing. Multi-edit only compatible schema/key identity.
- S3b depends S1/S2/S3; extend S4–S7 UI/undo/prefab/SO/native load and regression. Native Cocos Map support not assumed: prove ordered entry encoding and clone, or explicit versioned hydration adapter before callbacks/lifecycle. Acceptance: same-reference set overwrites; equal-field distinct objects survive roundtrip; mutation of key fields retains lookup; field/key/value alias survives; order survives; duplicate/missing/invalid key diagnostic; clone independent keys, internal Node/Component key remap and canonical shared asset identity. Extend E2 generator and real deserialize/instantiate tests; E7 AssetManager acceptance, target parity. No claims before actual tests. No implementation yet.
