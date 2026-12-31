# Engine features (source of truth)

This folder, in `cocos-editor-rust/cocos-shared/engine-features/`, is the only copy to edit.
The Dashboard and the editor sync it into `cc-engine-custom/engine-features/`. Do not edit that
synced copy: the next sync overwrites it.

`exports/base.ts` in the engine re-exports the folder (`export * from '../engine-features'`),
and `engine-features/index.ts` exports the files below. Games import them from `'cc'`:

```ts
import { _decorator, Component, ScriptableObject, ISerializable, ISerializationCallbackReceiver } from 'cc';
```

| file | feature |
|---|---|
| `ScriptableObject.ts` | Data assets like Unity's ScriptableObject: `.asset` files made in the editor, loaded with `ScriptableObject.fromJson(Type, json)` |
| `Serialization.ts` | `ISerializable` (nested data classes edited inline, like `[Serializable]`), `ISerializationCallbackReceiver` hooks, `deserializeValue` / `serializeValue` |
| `ComponentQuery.ts` | `getComponent<Interface>()`: the editor's build rewrites the call to `getComponentByInterface` and registers which classes implement which interface |
| `SceneFormat.ts` | Shape of the editor's scene JSON, for loaders |
| `InspectorAttributes.ts` | Decorator metadata the Inspector reads (`@ccclass`, property hints) |
| `EditorApi.ts` | TypeScript calls into the editor (`Editor.Message`, selection, asset) |

Until a custom engine is compiled, the editor gives the IDE `temp/declarations/cc-features.d.ts`, and
builds route these imports to a generated copy, so games work with the built-in engine too.

## Planned additions (not available in cc yet)
`SerializeReference` and `SerializeRecord`: see [serialization roadmap](../../docs/SERIALIZATION_ROADMAP.md). Implement metadata, codecs and declarations in this source-of-truth folder then sync to engine; preserve existing ISerializable by-value behavior. No new exports in this docs-only update.

## S1/S2 runtime baseline (2026-12-03)
`SerializationMetadata.ts` implements zero-argument SerializeReference/SerializeRecord/SerializeMap decorators with inherited metadata. `SerializableMap.ts` implements a native Map-backed iterable dictionary. `ManagedGraph.ts` is an independent explicit-binding managed-reference graph codec, primitive/array/ref fields only. Not connected to Cocos deserialization or ScriptableObject.fromJson, existing value codec unchanged. No automatic registration, no Record/Map persistence yet. See editor `tools/serialization-runtime/README.md` for actual test command and limitations. Old compiled custom engine declarations must be rebuilt before new exports are visible. Earlier planned sections are superseded only for these baseline APIs.

## S3/S3b collection persistence (2026-12-03)
ManagedGraphCodec now supports recursive typed Record and SerializableMap persistence under explicit schemas, preserving managed keys/values and insertion order. New record/map tags extend graph v1; old graph tags unchanged. Record null-prototype on decode; external refs/inline class values/native load/generated bindings remain pending. 12 standalone tests pass; see editor serialization roadmap. Supersedes earlier no-collection-persistence note.

## External reference baseline (2026-12-03)
ManagedGraphCodec accepts optional ExternalReferenceOptions with a synchronous trusted resolver for preloaded assets/SO/scene objects. Supports external-reference schema and external_ref wire tag including Map keys. No native AssetManager/UUID generation, no loader changes. 16 standalone tests pass. See serialization roadmap for scope/identity contract. Supersedes earlier no-external-reference statement for standalone codec only.

## Inline object codec (2026-12-03)
ManagedGraphCodec supports exact-class by-value inline objects sharing nested managed/external refs, including collection values. Asset scope now validates reachable schemas and possible registered managed subtypes, including null/empty fields. 20 standalone tests pass; no generated binding/native loader integration. See editor serialization roadmap.

EV2: callable registry (CallableRegistry.ts), EventListener/EventConverter metadata and explicit converted dynamic arguments. Only a generated checked registry supplies direct callable closures; attach targets by exact scoped identifiers and native liveness port. Native event serialization/automatic lifecycle activation remains EV3, built-in event authoring EV4 and production registry roots EV5.

EV3: SerializeEvent() and event values inside managed graphs bind generated CallableRegistry scopes through ManagedEventRuntime. Native S6 references are actual Component/SO UUID/table identities; owner self is explicit; native clone reconstructs persistent event data and drops runtime subscribers. Install generated callable factory before event-carrying asset load. Existing legacy Button remains separate until EV4.
