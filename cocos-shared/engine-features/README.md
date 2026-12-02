# Engine features (part of the custom engine)

These are features of the game engine, exported from module `'cc'` like the rest of the API:

```ts
import { _decorator, Component, ScriptableObject, ISerializable, ISerializationCallbackReceiver } from 'cc';
```

| file | feature |
|---|---|
| `ScriptableObject.ts` | Data assets like Unity's ScriptableObject: `.asset` files made in the editor, loaded with `ScriptableObject.fromJson(Type, json)` |
| `Serialization.ts` | `ISerializable` (nested data classes edited inline, like `[Serializable]`), `ISerializationCallbackReceiver` hooks, `deserializeValue` / `serializeValue` |
| `ComponentQuery.ts` | `getComponent<Interface>()`: the editor's build rewrites the call to `getComponentByInterface` and registers which classes implement which interface |
| `SceneFormat.ts` | Shape of the editor's scene JSON, for loaders |

`Developer > Set Up Custom Engine…` copies this folder into the engine as `engine-features/` and
adds `export * from '../engine-features';` to `exports/base.ts`, so a compiled engine's `cc.d.ts`
includes them. Until then the editor gives the IDE `temp/declarations/cc-features.d.ts`, and
builds route these imports to a generated copy, so games work with the built-in engine too.

The engine folder is its own git repository, beside the editor (not inside it).
