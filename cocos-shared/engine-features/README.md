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
