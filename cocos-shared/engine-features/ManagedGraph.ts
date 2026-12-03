/** Standalone S2 codec. Explicit trusted class bindings; no Cocos/Node dependency.
 * Only primitives, arrays and managed references in this baseline. */
export type ManagedSchema =
    | { kind: 'boolean' | 'number' | 'string'; nullable?: boolean }
    | { kind: 'array'; element: ManagedSchema; nullable?: boolean }
    | { kind: 'managed-reference'; classId: string; nullable?: boolean }
    | { kind: 'managed-reference'; interfaceId: string; nullable?: boolean };
export type ManagedFields = Readonly<Record<string, ManagedSchema>>;
export interface ManagedClassBinding {
    classId: string;
    ctor: new () => object;
    fields: ManagedFields;
    baseClassIds?: readonly string[];
    interfaceIds?: readonly string[];
}
type WireValue = { t: 'null' } | { t: 'bool'; v: boolean } | { t: 'int' | 'float'; v: number }
    | { t: 'string'; v: string } | { t: 'array'; v: WireValue[] } | { t: 'managed_ref'; v: string };
interface WireObject { type_id: string; schema_version: 1; fields: Record<string, WireValue> }
export interface ManagedGraphDocument {
    serialization_version: 1;
    props: Record<string, WireValue>;
    managed_objects: Record<string, WireObject>;
}
const MAX_OBJECTS = 10000, MAX_VALUES = 100000, MAX_DEPTH = 32;
const safeKey = (key: string) => key.length > 0 && ['__proto__', 'constructor', 'prototype'].indexOf(key) < 0;
const keys = (o: object) => Object.keys(o).sort();
const dictionary = <T>(): Record<string, T> => Object.create(null) as Record<string, T>;
function fail(path: string, message: string): never { throw new Error(path + ': ' + message); }
function plain(value: unknown, path: string): Record<string, unknown> {
    if (!value || typeof value !== 'object' || [Object.prototype, null].indexOf(Object.getPrototypeOf(value)) < 0) fail(path, 'Expected plain object');
    return value as Record<string, unknown>;
}
function exactFields(raw: unknown, schema: ManagedFields, path: string): Record<string, unknown> {
    const object = plain(raw, path);
    const expected = keys(schema), actual = keys(object);
    if (actual.length !== expected.length || actual.some((k, i) => k !== expected[i] || !safeKey(k))) fail(path, 'Unknown or missing field');
    return object;
}
function validateSchema(schema: ManagedSchema, path: string, depth = 0): void {
    if (!schema || depth > MAX_DEPTH || typeof schema !== 'object') fail(path, 'Invalid or overly deep schema');
    if (schema.nullable !== undefined && typeof schema.nullable !== 'boolean') fail(path, 'Invalid nullable flag');
    switch (schema.kind) {
        case 'boolean': case 'number': case 'string': return;
        case 'array': validateSchema(schema.element, path + '[]', depth + 1); return;
        case 'managed-reference': {
            const c = 'classId' in schema, i = 'interfaceId' in schema;
            const id = c ? schema.classId : 'interfaceId' in schema ? schema.interfaceId : undefined;
            if (c === i || typeof id !== 'string' || !id) fail(path, 'Expected exactly one reference constraint');
            return;
        }
        default: fail(path, 'Unsupported schema');
    }
}
function validateFields(fields: ManagedFields, path: string): void {
    plain(fields, path);
    for (const k of keys(fields)) {
        if (!safeKey(k)) fail(path, 'Unsafe field ' + k);
        validateSchema(fields[k], path + '.' + k);
    }
}
function copyFields(fields: ManagedFields): ManagedFields {
    return JSON.parse(JSON.stringify(fields)) as ManagedFields;
}
function callback(object: object, method: 'onBeforeSerialize' | 'onAfterDeserialize'): void {
    const hook = (object as Record<string, unknown>)[method];
    if (typeof hook === 'function') hook.call(object);
}

/** One codec per host. Bindings are supplied explicitly by trusted build/runtime code. */
export class ManagedGraphCodec {
    private readonly byId = new Map<string, ManagedClassBinding>();
    private readonly byPrototype = new Map<object, ManagedClassBinding>();
    private ids = new WeakMap<object, string>();
    private nextId = 1;
    private active = false;
    constructor(bindings: readonly ManagedClassBinding[]) {
        for (const binding of bindings) {
            if (!binding.classId || typeof binding.ctor !== 'function' || !binding.ctor.prototype ||
                this.byId.has(binding.classId) || this.byPrototype.has(binding.ctor.prototype)) fail('registry', 'Invalid or duplicate binding');
            validateFields(binding.fields, binding.classId);
            const copy = { ...binding, fields: copyFields(binding.fields), baseClassIds: [...binding.baseClassIds || []], interfaceIds: [...binding.interfaceIds || []] };
            this.byId.set(copy.classId, copy);
            this.byPrototype.set(copy.ctor.prototype, copy);
        }
    }
    private matches(binding: ManagedClassBinding, schema: Extract<ManagedSchema, {kind:'managed-reference'}>, path: string): void {
        const ok = 'classId' in schema ? binding.classId === schema.classId || (binding.baseClassIds || []).indexOf(schema.classId) >= 0
            : (binding.interfaceIds || []).indexOf(schema.interfaceId) >= 0;
        if (!ok) fail(path, 'Incompatible managed class ' + binding.classId);
    }
    private run<T>(operation: () => T): T {
        if (this.active) fail('codec', 'Reentrant serialization');
        this.active = true;
        try { return operation(); } finally { this.active = false; }
    }
    encode(host: object, schema: ManagedFields): ManagedGraphDocument {
        return this.run(() => {
            validateFields(schema, 'host');
            const objects = dictionary<WireObject>(), queue: {value:object; binding:ManagedClassBinding; id:string}[] = [];
            const seen = new Map<object, string>(), arrays = new Set<object>();
            let count = 0;
            const write = (value: unknown, rule: ManagedSchema, path: string, depth: number): WireValue => {
                if (++count > MAX_VALUES || depth > MAX_DEPTH) fail(path, 'Value quota exceeded');
                if (value === null) { if (!rule.nullable) fail(path, 'Null not allowed'); return {t:'null'}; }
                if (rule.kind === 'array') {
                    if (!Array.isArray(value) || arrays.has(value)) fail(path, 'Expected acyclic array');
                    if (value.length > MAX_VALUES) fail(path, 'Array quota exceeded');
                    arrays.add(value);
                    try { return {t:'array',v:Array.from(value,(v,i)=>write(v,rule.element,path+'['+i+']',depth+1))}; }
                    finally { arrays.delete(value); }
                }
                if (rule.kind === 'managed-reference') {
                    if (!value || typeof value !== 'object' || value === host) fail(path, 'Expected managed object distinct from host');
                    const binding = this.byPrototype.get(Object.getPrototypeOf(value));
                    if (!binding) fail(path, 'Unregistered managed class');
                    this.matches(binding,rule,path);
                    let id = seen.get(value);
                    if (!id) {
                        if (queue.length >= MAX_OBJECTS) fail(path, 'Object quota exceeded');
                        id = this.ids.get(value);
                        if (!id) {
                            if (this.nextId >= Number.MAX_SAFE_INTEGER) fail(path, 'ID space exhausted');
                            id = 'r' + this.nextId++;
                        }
                        seen.set(value,id); queue.push({value,binding,id});
                    }
                    return {t:'managed_ref',v:id};
                }
                if (rule.kind === 'boolean' && typeof value === 'boolean') return {t:'bool',v:value};
                if (rule.kind === 'string' && typeof value === 'string') return {t:'string',v:value};
                if (rule.kind === 'number' && typeof value === 'number' && Number.isFinite(value) && (!Number.isInteger(value) || Number.isSafeInteger(value))) return {t:Number.isInteger(value)?'int':'float',v:value};
                return fail(path,'Invalid scalar');
            };
            const writeFields = (value:object, fields:ManagedFields, path:string) => {
                const result = dictionary<WireValue>();
                for (const k of keys(fields)) result[k] = write((value as Record<string,unknown>)[k],fields[k],path+'.'+k,0);
                return result;
            };
            callback(host,'onBeforeSerialize');
            const props = writeFields(host,schema,'host');
            for (let i=0;i<queue.length;i++) {
                const {value,binding,id}=queue[i];
                callback(value,'onBeforeSerialize');
                objects[id]={type_id:binding.classId,schema_version:1,fields:writeFields(value,binding.fields,id)};
            }
            for (const [value,id] of seen) this.ids.set(value,id);
            return {serialization_version:1,props,managed_objects:objects};
        });
    }
    /** Decode into a newly constructed host, never mutate a live host on malformed input. */
    decode<T extends object>(document: unknown, createHost: () => T, schema: ManagedFields): T {
        return this.run(() => {
            validateFields(schema,'host');
            const doc=plain(document,'document');
            if(doc.serialization_version!==1) fail('document','Unsupported version');
            const table=plain(doc.managed_objects,'managed_objects'), ids=keys(table);
            if(ids.length>MAX_OBJECTS)fail('managed_objects','Object quota exceeded');
            const bindings=new Map<string,ManagedClassBinding>();
            let nextId=this.nextId, count=0;
            for(const id of ids){
                if(!/^r[1-9][0-9]*$/.test(id)||!Number.isSafeInteger(Number(id.slice(1)))||Number(id.slice(1))>=Number.MAX_SAFE_INTEGER)fail(id,'Invalid ID');
                nextId=Math.max(nextId,Number(id.slice(1))+1);
                const entry=plain(table[id],id), binding=typeof entry.type_id==='string'&&this.byId.get(entry.type_id);
                if(!binding||entry.schema_version!==1)fail(id,'Unknown class or schema version');
                bindings.set(id,binding);
            }
            const edges=new Map<string,Set<string>>();
            const read=(raw:unknown, rule:ManagedSchema, path:string, owner:string, depth:number, instances?:Map<string,object>):unknown=>{
                if(++count>MAX_VALUES||depth>MAX_DEPTH)fail(path,'Value quota exceeded');
                const w=plain(raw,path);
                if(w.t==='null'){if(!rule.nullable)fail(path,'Null not allowed');return null;}
                if(rule.kind==='array'){
                    if(w.t!=='array'||!Array.isArray(w.v)||w.v.length>MAX_VALUES)fail(path,'Invalid array');
                    return Array.from(w.v,(v,i)=>read(v,rule.element,path+'['+i+']',owner,depth+1,instances));
                }
                if(rule.kind==='managed-reference'){
                    const id=w.v, binding=typeof id==='string'&&bindings.get(id);
                    if(w.t!=='managed_ref'||!binding||typeof id!=='string')fail(path,'Dangling managed reference');
                    this.matches(binding,rule,path);
                    if(!instances){let set=edges.get(owner);if(!set){set=new Set();edges.set(owner,set);}set.add(id);}
                    return instances?.get(id);
                }
                if(rule.kind==='boolean'&&w.t==='bool'&&typeof w.v==='boolean')return w.v;
                if(rule.kind==='string'&&w.t==='string'&&typeof w.v==='string')return w.v;
                if(rule.kind==='number'&&typeof w.v==='number'&&Number.isFinite(w.v)&&((w.t==='int'&&Number.isSafeInteger(w.v))||(w.t==='float'&&!Number.isInteger(w.v))))return w.v;
                return fail(path,'Invalid scalar');
            };
            const readFields=(raw:unknown,fields:ManagedFields,owner:string,instances?:Map<string,object>,target?:object)=>{
                const data=exactFields(raw,fields,owner);
                for(const k of keys(fields)){
                    const v=read(data[k],fields[k],owner+'.'+k,owner,0,instances);
                    if(target)Object.defineProperty(target,k,{value:v,writable:true,enumerable:true,configurable:true});
                }
            };
            readFields(doc.props,schema,'host');
            for(const id of ids)readFields(plain(table[id],id).fields,bindings.get(id)!.fields,id);
            const reachable=new Set<string>(), pending=[...(edges.get('host')||[])];
            while(pending.length){const id=pending.pop()!;if(reachable.has(id))continue;reachable.add(id);for(const child of edges.get(id)||[])pending.push(child);}
            if(reachable.size!==ids.length)fail('managed_objects','Unreachable object');
            // All wire data validated before calling any factory or constructor.
            const instances=new Map<string,object>(), allocated=new Set<object>();
            for(const id of ids){const binding=bindings.get(id)!;const value=new binding.ctor();if(Object.getPrototypeOf(value)!==binding.ctor.prototype||allocated.has(value))fail(id,'Invalid constructor result');allocated.add(value);instances.set(id,value);}
            const host=createHost();
            if(!host||typeof host!=='object'||allocated.has(host))fail('host','Invalid host factory result');
            count=0;
            readFields(doc.props,schema,'host',instances,host);
            for(const id of ids)readFields(plain(table[id],id).fields,bindings.get(id)!.fields,id,instances,instances.get(id));
            for(const id of ids)callback(instances.get(id)!,'onAfterDeserialize');
            callback(host,'onAfterDeserialize');
            // A successful decode starts a new host identity scope.
            this.ids=new WeakMap();for(const [id,value] of instances)this.ids.set(value,id);
            this.nextId=nextId;
            return host;
        });
    }
}
