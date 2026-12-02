// Engine feature: data assets, like Unity's ScriptableObject.
// A `.asset` file is JSON: { "__type__": "<ccclass name>", "props": { name: { "t": kind, "v": value } } }.
//
//   import { ScriptableObject } from 'cc';
//   @ccclass('EnemyConfig') export class EnemyConfig extends ScriptableObject { @property maxHp = 100; }
//   const cfg = ScriptableObject.fromJson(EnemyConfig, jsonAsset.json);
//
// Declare fields with @property exactly like a component; the editor reads them from the script.
import { deserializeValue, ISerializationCallbackReceiver } from './Serialization';

export abstract class ScriptableObject {
    /** Build an instance from a `.asset` file's JSON. Nested ISerializable fields become instances. */
    static fromJson<T extends ScriptableObject>(type: new () => T, json: any): T {
        const obj = new type();
        const props = (json && json.props) || {};
        for (const key of Object.keys(props)) {
            (obj as any)[key] = deserializeValue(props[key]);
        }
        const hooks = obj as unknown as Partial<ISerializationCallbackReceiver>;
        if (typeof hooks.onAfterDeserialize === 'function') hooks.onAfterDeserialize();
        return obj;
    }
}
