// Engine feature: custom serialization, like Unity's [Serializable] and
// ISerializationCallbackReceiver. A @ccclass that `implements ISerializable` is detected by the
// editor and edited inline wherever a field has that type. The editor stores it tagged:
//   { "t": "object", "v": { "type_id": "Stats", "fields": { "hp": { "t": "int", "v": 10 } } } }
import { js } from 'cc';

/** Marker: the editor serializes classes implementing this as nested data. */
export interface ISerializable {}

/** Hooks around (de)serialization, like Unity's ISerializationCallbackReceiver. */
export interface ISerializationCallbackReceiver {
    onBeforeSerialize(): void;
    onAfterDeserialize(): void;
}

function hasCallbacks(o: any): o is ISerializationCallbackReceiver {
    return !!o && typeof o.onAfterDeserialize === 'function' && typeof o.onBeforeSerialize === 'function';
}

/** Editor value -> runtime value (objects become instances of their class). */
export function deserializeValue(tagged: any): any {
    if (!tagged || typeof tagged !== 'object' || !('t' in tagged)) return tagged;
    const v = tagged.v;
    switch (tagged.t) {
        case 'null': return null;
        case 'array': return (v || []).map(deserializeValue);
        case 'object': {
            const ctor: any = js.getClassByName(v.type_id);
            const obj: any = ctor ? new ctor() : {};
            for (const k of Object.keys(v.fields || {})) obj[k] = deserializeValue(v.fields[k]);
            if (hasCallbacks(obj)) obj.onAfterDeserialize();
            return obj;
        }
        default: return v; // bool, int, float, string, enum, vec2/vec3 {x,y,z}, color {r,g,b,a}, asset uuid, node id
    }
}

/** Runtime value -> editor value (for tools that write data back). */
export function serializeValue(value: any): any {
    if (value === null || value === undefined) return { t: 'null' };
    if (Array.isArray(value)) return { t: 'array', v: value.map(serializeValue) };
    if (typeof value === 'boolean') return { t: 'bool', v: value };
    if (typeof value === 'number') return { t: Number.isInteger(value) ? 'int' : 'float', v: value };
    if (typeof value === 'string') return { t: 'string', v: value };
    if (hasCallbacks(value)) value.onBeforeSerialize();
    const fields: Record<string, any> = {};
    for (const k of Object.keys(value)) fields[k] = serializeValue(value[k]);
    return { t: 'object', v: { type_id: js.getClassName(value) || '', fields } };
}
