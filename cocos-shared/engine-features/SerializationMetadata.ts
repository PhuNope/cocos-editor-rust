/** Legacy TS property decorators. The compiler supplies resolved schemas separately. */
export type SerializationFieldKind = 'reference' | 'record' | 'map' | 'event';
const fields = new WeakMap<object, Map<string, SerializationFieldKind>>();

function field(kind: SerializationFieldKind): PropertyDecorator {
    return (target, key) => {
        if (typeof target === 'function' || typeof key !== 'string' || !key ||
            ['__proto__', 'prototype', 'constructor'].indexOf(key) >= 0) {
            throw new Error('Serialization requires a safe instance field');
        }
        let own = fields.get(target);
        if (!own) { own = new Map(); fields.set(target, own); }
        if (own.has(key)) throw new Error('Duplicate serialization decorator: ' + key);
        own.set(key, kind);
    };
}
/** Infer the type via generated metadata; no runtime interface reflection. */
export function SerializeReference(): PropertyDecorator { return field('reference'); }
export function SerializeRecord(): PropertyDecorator { return field('record'); }
export function SerializeMap(): PropertyDecorator { return field('map'); }
/** Explicit managed event field, independent of legacy Cocos property serialization. */
export function SerializeEvent(): PropertyDecorator { return field('event'); }
/** Snapshot of inherited metadata, with the most derived declaration winning. */
export function getSerializationFields(target: object): ReadonlyMap<string, SerializationFieldKind> {
    const result = new Map<string, SerializationFieldKind>();
    for (let p: object | null = Object.getPrototypeOf(target); p; p = Object.getPrototypeOf(p)) {
        fields.get(p)?.forEach((kind, key) => { if (!result.has(key)) result.set(key, kind); });
    }
    return result;
}
