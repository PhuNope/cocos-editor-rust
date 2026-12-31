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
        const props = (json && json.props) || {};
        if (Object.prototype.hasOwnProperty.call(props, '__editor_managed_document_v1')) {
            throw Error('Managed ScriptableObject requires a loaded native carrier and generated hydration registry');
        }
        const obj = new type();
        for (const key of Object.keys(props)) {
            (obj as any)[key] = deserializeValue(props[key]);
        }
        const hooks = obj as unknown as Partial<ISerializationCallbackReceiver>;
        if (typeof hooks.onAfterDeserialize === 'function') hooks.onAfterDeserialize();
        return obj;
    }
}
