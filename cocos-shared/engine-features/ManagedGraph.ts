import { SerializableMap } from './SerializableMap';
import { SerializableEvent, SerializableEventDeclaration, SerializableEventDocument } from './SerializableEvent';
import { ManagedEventPort, ManagedEventTarget, checkedEventDeclaration, checkedManagedEvent } from './ManagedEventRuntime';
import { checkedJsonSize, parseManagedJson, safeManagedKey, safeManagedField, freezeJson, utf8Size, MAX_MANAGED_STRING_BYTES } from './ManagedWireGuard';
import { ExternalReferenceId, ExternalReferenceOptions, ExternalReferenceSchema, ExternalReferenceSession, externalIdentity, isExternalKind } from './ExternalReference';

/** Standalone S2/S3 codec. Explicit trusted bindings; no Cocos/Node dependency. */
export type RecordKeySchema = { kind: 'string' | 'number' } | { kind: 'literal-keys'; values: readonly string[] };
export type MapKeySchema = { kind: 'boolean' | 'number' | 'string'; nullable?: false }
    | { kind: 'literal-keys'; values: readonly (string | number)[] }
    | { kind: 'managed-reference'; classId: string; nullable?: false }
    | { kind: 'managed-reference'; interfaceId: string; nullable?: false }
    | (ExternalReferenceSchema & { nullable?: false });
export type ManagedSchema =
    | { kind: 'boolean' | 'number' | 'string'; nullable?: boolean }
    | { kind: 'array'; element: ManagedSchema; nullable?: boolean }
    | { kind: 'managed-reference'; classId: string; nullable?: boolean }
    | { kind: 'managed-reference'; interfaceId: string; nullable?: boolean }
    | { kind: 'record'; key: RecordKeySchema; value: ManagedSchema; partial: boolean; nullable?: boolean }
    | { kind: 'map'; key: MapKeySchema; value: ManagedSchema; nullable?: boolean }
    | ExternalReferenceSchema
    | { kind: 'object'; classId: string; nullable?: boolean }
    | { kind: 'event'; declaration: SerializableEventDeclaration; nullable?: boolean };
export type ManagedFields = Readonly<Record<string, ManagedSchema>>;
export interface ManagedClassBinding {
    classId: string;
    ctor: new () => object;
    fields: ManagedFields;
    baseClassIds?: readonly string[];
    interfaceIds?: readonly string[];
}
type WireValue = { t: 'null' } | { t: 'bool'; v: boolean } | { t: 'int' | 'float'; v: number }
    | { t: 'string'; v: string } | { t: 'array'; v: WireValue[] } | { t: 'managed_ref'; v: string }
    | { t: 'record'; v: {key: string; value: WireValue}[] }
    | { t: 'map'; v: {key: WireValue; value: WireValue}[] }
    | { t: 'external_ref'; v: ExternalReferenceId }
    | { t: 'object'; v: WireObject }
    | { t: 'event'; v: SerializableEventDocument };
interface WireObject { type_id: string; schema_version: 1; fields: Record<string, WireValue> }
export interface ManagedGraphDocument {
    serialization_version: 1;
    props: Record<string, WireValue>;
    managed_objects: Record<string, WireObject>;
}
const MAX_OBJECTS = 10000, MAX_VALUES = 100000, MAX_DEPTH = 32;
const safeKey = safeManagedKey;
const MAX_BINDINGS=10_000, MAX_FIELDS=4096, MAX_SCHEMA_VISITS=100_000;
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
function finiteNumber(value: unknown): value is number {
    return typeof value === 'number' && Number.isFinite(value) && (!Number.isInteger(value) || Number.isSafeInteger(value));
}
function recordKey(key: unknown, rule: RecordKeySchema, path: string): string {
    if (typeof key !== 'string' || !safeKey(key)) fail(path, 'Unsafe record key');
    if (rule.kind === 'number' && (!finiteNumber(Number(key)) || String(Number(key)) !== key)) fail(path, 'Noncanonical numeric record key');
    if (rule.kind === 'literal-keys' && rule.values.indexOf(key) < 0) fail(path, 'Unknown literal key');
    return key;
}
function requiredKeys(rule: Extract<ManagedSchema,{kind:'record'}>, seen: Set<string>, path: string): void {
    if (!rule.partial && rule.key.kind === 'literal-keys' && rule.key.values.some(k => !seen.has(k))) fail(path, 'Missing required record key');
}
function only(value:object,allowed:readonly string[],path:string):void{
    if(keys(value).some(k=>allowed.indexOf(k)<0))fail(path,'Unknown schema field');
}
function validClassId(value:unknown):value is string{return typeof value==='string'&&safeManagedField(value)&&value.trim()===value;}
function validateKey(rule: RecordKeySchema | MapKeySchema, mode: 'record' | 'map', path: string, depth: number): void {
    if (!rule || typeof rule !== 'object' || ('nullable' in rule && rule.nullable !== undefined && rule.nullable !== false)) fail(path, 'Invalid collection key schema');
    if (rule.kind === 'literal-keys') {
        only(rule,['kind','values','nullable'],path);
        if (!Array.isArray(rule.values) || !rule.values.length || rule.values.length > MAX_VALUES || new Set(rule.values).size !== rule.values.length) fail(path, 'Invalid literal keys');
        for (const v of rule.values) {
            if (mode === 'record' ? typeof v !== 'string' || !safeKey(v) : typeof v !== 'string' && !finiteNumber(v)) fail(path, 'Invalid literal key');
        }
        return;
    }
    if (rule.kind === 'number' || rule.kind === 'string' || (mode === 'map' && rule.kind === 'boolean')) {only(rule,['kind','nullable'],path);return;}
    if (mode === 'map' && (rule.kind === 'managed-reference' || rule.kind === 'external-reference')) { validateSchema(rule,path,depth); return; }
    fail(path, 'Unsupported collection key schema');
}
function validateSchema(schema: ManagedSchema, path: string, depth = 0): void {
    if (!schema || depth > MAX_DEPTH || typeof schema !== 'object') fail(path, 'Invalid or overly deep schema');
    if (schema.nullable !== undefined && typeof schema.nullable !== 'boolean') fail(path, 'Invalid nullable flag');
    switch (schema.kind) {
        case 'boolean': case 'number': case 'string': only(schema,['kind','nullable'],path);return;
        case 'event': only(schema,['kind','nullable','declaration'],path);checkedEventDeclaration(schema.declaration);return;
        case 'array': only(schema,['kind','nullable','element'],path);validateSchema(schema.element, path + '[]', depth + 1); return;
        case 'record':
            only(schema,['kind','nullable','key','value','partial'],path);
            if (typeof schema.partial !== 'boolean') fail(path, 'Invalid partial flag');
            validateKey(schema.key,'record',path+'.key',depth+1);
            validateSchema(schema.value,path+'.value',depth+1); return;
        case 'map':
            only(schema,['kind','nullable','key','value'],path);
            validateKey(schema.key,'map',path+'.key',depth+1);
            validateSchema(schema.value,path+'.value',depth+1); return;
        case 'object':
            only(schema,['kind','nullable','classId'],path);
            if (!validClassId(schema.classId)) fail(path,'Invalid inline class ID');
            return;
        case 'external-reference':
            only(schema,['kind','nullable','referenceKind','classId'],path);
            if (!isExternalKind(schema.referenceKind) || !validClassId(schema.classId)) fail(path,'Invalid external reference schema');
            return;
        case 'managed-reference': {
            only(schema,['kind','nullable','classId','interfaceId'],path);
            const c = 'classId' in schema, i = 'interfaceId' in schema;
            const id = c ? schema.classId : 'interfaceId' in schema ? schema.interfaceId : undefined;
            if (c === i || !validClassId(id)) fail(path, 'Expected exactly one reference constraint');
            return;
        }
        default: fail(path, 'Unsupported schema');
    }
}
function validateFields(fields: ManagedFields, path: string): void {
    plain(fields, path);
    const names=keys(fields);
    if(names.length>MAX_FIELDS)fail(path,'Schema field quota exceeded');
    for(const k of names){if(!safeManagedField(k))fail(path,'Unsafe field '+k);}
    checkedJsonSize(fields);
    for(const k of names)validateSchema(fields[k],path+'.'+k);
}
function copyFields(fields: ManagedFields): ManagedFields {
    return JSON.parse(JSON.stringify(fields)) as ManagedFields;
}
function callback(object: object, method: 'onBeforeSerialize' | 'onAfterDeserialize'): void {
    const hook = (object as Record<string, unknown>)[method];
    if (typeof hook === 'function') hook.call(object);
}

/** Immutable compiled type metadata, shared by independent owner codecs.
 * Registry freezing/copying happens once; identity and callback state remain
 * strictly per codec. Host fields returned by prepareFields are safe to cache. */
export class ManagedGraphRegistry {
    private readonly byId=new Map<string,ManagedClassBinding>();
    private readonly byPrototype=new Map<object,ManagedClassBinding>();
    private readonly prepared=new WeakSet<ManagedFields>();
    private readonly validated=new WeakMap<ManagedFields,Set<string>>();
    constructor(bindings:readonly ManagedClassBinding[]){
        if(!Array.isArray(bindings)||bindings.length>MAX_BINDINGS)fail('registry','Binding quota exceeded');
        let fieldsTotal=0;
        const ids=(values:readonly string[]|undefined,path:string):readonly string[]=>{
            if(values===undefined)return Object.freeze([]);
            if(!Array.isArray(values)||values.length>MAX_BINDINGS||values.some(v=>!validClassId(v))||new Set(values).size!==values.length)fail(path,'Invalid class/interface IDs');
            return Object.freeze(Array.from(values));
        };
        for(const binding of bindings){
            if(!binding||!validClassId(binding.classId)||typeof binding.ctor!=='function'||!binding.ctor.prototype||
                this.byId.has(binding.classId)||this.byPrototype.has(binding.ctor.prototype))fail('registry','Invalid or duplicate binding');
            const fields=this.prepareFields(binding.fields);
            fieldsTotal+=Object.keys(fields).length;if(fieldsTotal>MAX_SCHEMA_VISITS)fail('registry','Total schema field quota exceeded');
            const bases=ids(binding.baseClassIds,binding.classId),interfaces=ids(binding.interfaceIds,binding.classId);
            if(bases.indexOf(binding.classId)>=0)fail(binding.classId,'Cyclic base class identity');
            const copy=Object.freeze({classId:binding.classId,ctor:binding.ctor,fields,baseClassIds:bases,interfaceIds:interfaces});
            this.byId.set(copy.classId,copy);this.byPrototype.set(copy.ctor.prototype,copy);
        }
    }
    prepareFields(fields:ManagedFields):ManagedFields{
        validateFields(fields,'schema');
        const copy=freezeJson(copyFields(fields));this.prepared.add(copy);return copy;
    }
    binding(id:string):ManagedClassBinding|undefined{return this.byId.get(id);}
    bindingForPrototype(proto:object):ManagedClassBinding|undefined{return this.byPrototype.get(proto);}
    bindings():IterableIterator<ManagedClassBinding>{return this.byId.values();}
    isPrepared(fields:ManagedFields):boolean{return this.prepared.has(fields);}
    isValidated(fields:ManagedFields,scope:string):boolean{return this.validated.get(fields)?.has(scope)===true;}
    markValidated(fields:ManagedFields,scope:string):void{
        if(!this.prepared.has(fields))return;
        let scopes=this.validated.get(fields);if(!scopes){scopes=new Set();this.validated.set(fields,scopes);}scopes.add(scope);
    }
}
/** One codec per host, never share ID allocation or callbacks between owners. */
export class ManagedGraphCodec {
    private readonly registry:ManagedGraphRegistry;
    private ids = new WeakMap<object, string>();
    private nextId = 1;
    private active = false;
    constructor(bindings:readonly ManagedClassBinding[]|ManagedGraphRegistry,private readonly external?:ExternalReferenceOptions,private readonly events?:ManagedEventPort){
        this.registry=bindings instanceof ManagedGraphRegistry?bindings:new ManagedGraphRegistry(bindings);
    }
    private compatible(binding: ManagedClassBinding, schema: Extract<ManagedSchema, {kind:'managed-reference'}>): boolean {
        return 'classId' in schema ? binding.classId === schema.classId || (binding.baseClassIds || []).indexOf(schema.classId) >= 0
            : (binding.interfaceIds || []).indexOf(schema.interfaceId) >= 0;
    }
    private matches(binding: ManagedClassBinding, schema: Extract<ManagedSchema, {kind:'managed-reference'}>, path: string): void {
        if (!this.compatible(binding,schema)) fail(path, 'Incompatible managed class ' + binding.classId);
    }
    private inlineBinding(classId: string, path: string): ManagedClassBinding {
        const binding = this.registry.binding(classId);
        if (!binding) fail(path,'Unknown inline class ' + classId);
        return binding;
    }
    // Walk reachable schemas, including possible managed subtypes, not just present values.
    private validateHostSchema(fields: ManagedFields): void {
        const scope=this.external?.scope||'none';
        if(this.registry.isValidated(fields,scope))return;
        if(!this.registry.isPrepared(fields))validateFields(fields,'host');
        let visits=0;
        const pending: {fields:ManagedFields;path:string}[]=[{fields,path:'host'}];
        const visited=new Set<string>(), constraints=new Set<string>();
        const enqueue=(binding:ManagedClassBinding,path:string)=>{
            if(!visited.has(binding.classId)) {visited.add(binding.classId);pending.push({fields:binding.fields,path:path+'<'+binding.classId+'>'});}
        };
        const visit=(rule:ManagedSchema,path:string):void=>{
            if(++visits>MAX_SCHEMA_VISITS)fail(path,'Reachable schema quota exceeded');
            switch(rule.kind){
                case 'array': visit(rule.element,path+'[]'); break;
                case 'record': visit(rule.value,path+'.value'); break;
                case 'map':
                    if(rule.key.kind==='external-reference'||rule.key.kind==='managed-reference') visit(rule.key,path+'.key');
                    visit(rule.value,path+'.value'); break;
                case 'object': enqueue(this.inlineBinding(rule.classId,path),path); break;
                case 'managed-reference': {
                    const constraint=JSON.stringify('classId' in rule?['class',rule.classId]:['interface',rule.interfaceId]);
                    if(constraints.has(constraint)) break;
                    constraints.add(constraint);
                    for(const binding of this.registry.bindings()) if(this.compatible(binding,rule)) enqueue(binding,path);
                    break;
                }
                case 'external-reference':
                    if(this.external?.scope==='asset'&&(rule.referenceKind==='node'||rule.referenceKind==='component')) fail(path,'Asset scope cannot reference scene objects');
                    break;
            }
        };
        while(pending.length){const next=pending.pop()!;for(const k of keys(next.fields)) visit(next.fields[k],next.path+'.'+k);}
        this.registry.markValidated(fields,scope);
    }
    private eventDocument(raw:unknown,rule:Extract<ManagedSchema,{kind:'event'}>,external:ExternalReferenceSession,path:string):{document:SerializableEventDocument;targets:ManagedEventTarget[]}{
        const document=checkedManagedEvent(raw,rule.declaration);
        const port=this.events;if(!port)fail(path,'EV3 callable scope required');
        const targets:ManagedEventTarget[]=[];
        for(const row of document.bindings){
            if(row.target.kind==='static')continue;
            const kind=row.target.kind,id=row.target.id,classId=row.method.declaringTypeId;
            if(this.external?.scope==='asset'&&kind==='component')fail(path,'ScriptableObject event cannot target scene Component');
            const value=id==='self'?port.self(kind,classId):external.read({kind,id},{kind:'external-reference',referenceKind:kind,classId},path);
            targets.push({target:row.target,value});
        }
        port.validate(document,targets);return {document,targets};
    }
    private run<T>(operation: () => T): T {
        if (this.active) fail('codec', 'Reentrant serialization');
        this.active = true;
        try { return operation(); } finally { this.active = false; }
    }
    encode(host: object, schema: ManagedFields): ManagedGraphDocument {
        return this.run(() => {
            this.validateHostSchema(schema);
            const objects = dictionary<WireObject>(), queue: {value:object; binding:ManagedClassBinding; id:string}[] = [];
            const seen = new Map<object, string>(), containers = new Set<object>();
            const external = new ExternalReferenceSession(this.external, value => value !== host && this.registry.bindingForPrototype(Object.getPrototypeOf(value))===undefined);
            let count = 0, inlineCount = 0, eventCount=0, nextId=this.nextId;
            const notified=new Set<object>();
            const before=(value:object)=>{if(!notified.has(value)){notified.add(value);callback(value,'onBeforeSerialize');}};
            const write = (value: unknown, rule: ManagedSchema, path: string, depth: number): WireValue => {
                if (++count > MAX_VALUES || depth > MAX_DEPTH) fail(path, 'Value quota exceeded');
                if (value === null) { if (!rule.nullable) fail(path, 'Null not allowed'); return {t:'null'}; }
                if (rule.kind === 'event') {
                    if(++eventCount>4096)fail(path,'EV3 event quota exceeded');
                    if(!(value instanceof SerializableEvent))fail(path,'Expected SerializableEvent value');
                    const raw=value.persistentDocument??{declaration:rule.declaration,bindings:[]};
                    return {t:'event',v:this.eventDocument(raw,rule,external,path).document};
                }
                if (rule.kind === 'array') {
                    if (!Array.isArray(value) || containers.has(value)) fail(path, 'Expected acyclic array');
                    if (value.length > MAX_VALUES) fail(path, 'Array quota exceeded');
                    containers.add(value);
                    try { return {t:'array',v:Array.from(value,(v,i)=>write(v,rule.element,path+'['+i+']',depth+1))}; }
                    finally { containers.delete(value); }
                }
                if (rule.kind === 'record') {
                    const record = plain(value,path);
                    if (containers.has(record)) fail(path,'Cyclic collection');
                    const names=keys(record);
                    if (names.length>MAX_VALUES) fail(path,'Record quota exceeded');
                    const seenKeys=new Set(names.map(k=>recordKey(k,rule.key,path)));
                    requiredKeys(rule,seenKeys,path);
                    containers.add(record);
                    try { return {t:'record',v:names.map(k=>({key:k,value:write(record[k],rule.value,path+'['+JSON.stringify(k)+']',depth+1)}))}; }
                    finally { containers.delete(record); }
                }
                if (rule.kind === 'map') {
                    if (!(value instanceof SerializableMap) || containers.has(value)) fail(path,'Expected acyclic SerializableMap');
                    if (value.size>MAX_VALUES) fail(path,'Map quota exceeded');
                    containers.add(value);
                    try {
                        const entries: {key:WireValue;value:WireValue}[]=[];
                        for (const [k,v] of value) {
                            const at=path+'['+entries.length+']';
                            const keyRule=rule.key.kind==='literal-keys' ? {kind:typeof k==='string'?'string':'number'} as ManagedSchema : rule.key;
                            if (rule.key.kind==='literal-keys' && rule.key.values.indexOf(k as string | number)<0) fail(at,'Unknown literal key');
                            entries.push({key:write(k,keyRule,at+'.key',depth+1),value:write(v,rule.value,at+'.value',depth+1)});
                        }
                        return {t:'map',v:entries};
                    } finally { containers.delete(value); }
                }
                if (rule.kind === 'object') {
                    const binding=this.inlineBinding(rule.classId,path);
                    if (!value || typeof value!=='object' || value===host || Object.getPrototypeOf(value)!==binding.ctor.prototype) fail(path,'Expected exact inline class '+rule.classId);
                    if (containers.has(value)) fail(path,'Cyclic inline object');
                    if (++inlineCount+queue.length>MAX_OBJECTS) fail(path,'Object quota exceeded');
                    containers.add(value);
                    try {before(value);return {t:'object',v:{type_id:binding.classId,schema_version:1,fields:writeFields(value,binding.fields,path,depth+1)}};}
                    finally {containers.delete(value);}
                }
                if (rule.kind === 'external-reference') return {t:'external_ref',v:external.write(value,rule,path)};
                if (rule.kind === 'managed-reference') {
                    if (!value || typeof value !== 'object' || value === host) fail(path, 'Expected managed object distinct from host');
                    const binding = this.registry.bindingForPrototype(Object.getPrototypeOf(value));
                    if (!binding) fail(path, 'Unregistered managed class');
                    this.matches(binding,rule,path);
                    let id = seen.get(value);
                    if (!id) {
                        if (queue.length + inlineCount >= MAX_OBJECTS) fail(path, 'Object quota exceeded');
                        id = this.ids.get(value);
                        if (!id) {
                            if (nextId >= Number.MAX_SAFE_INTEGER) fail(path, 'ID space exhausted');
                            id = 'r' + nextId++;
                        }
                        seen.set(value,id); queue.push({value,binding,id});
                    }
                    return {t:'managed_ref',v:id};
                }
                if (rule.kind === 'boolean' && typeof value === 'boolean') return {t:'bool',v:value};
                if (rule.kind === 'string' && typeof value === 'string') {if(utf8Size(value)>MAX_MANAGED_STRING_BYTES)fail(path,'String quota exceeded');return {t:'string',v:value};}
                if (rule.kind === 'number' && typeof value === 'number' && Number.isFinite(value) && (!Number.isInteger(value) || Number.isSafeInteger(value))) return {t:Number.isInteger(value)?'int':'float',v:value};
                return fail(path,'Invalid scalar');
            };
            const writeFields = (value:object, fields:ManagedFields, path:string, depth=0) => {
                const result = dictionary<WireValue>();
                for (const k of keys(fields)) result[k] = write((value as Record<string,unknown>)[k],fields[k],path+'.'+k,depth);
                return result;
            };
            before(host);
            const props = writeFields(host,schema,'host');
            for (let i=0;i<queue.length;i++) {
                const {value,binding,id}=queue[i];
                before(value);
                objects[id]={type_id:binding.classId,schema_version:1,fields:writeFields(value,binding.fields,id)};
            }
            const result:ManagedGraphDocument={serialization_version:1,props,managed_objects:objects};
            checkedJsonSize(result);
            for (const [value,id] of seen) this.ids.set(value,id);
            this.nextId=nextId;return result;
        });
    }
    /** Strict JSON text API, rejects duplicate/escaped member names before JSON.parse can collapse them. */
    decodeJson<T extends object>(raw:string,createHost:()=>T,schema:ManagedFields):T{
        return this.decode(parseManagedJson(raw),createHost,schema);
    }
    /** Validate all wire values and scoped external identities without constructors or callbacks. */
    validate(document: unknown, schema: ManagedFields): void {
        this.decodeInternal(document, () => ({}), schema, true);
    }
    /** Decode into a newly constructed host, never mutate a live host on malformed input. */
    decode<T extends object>(document: unknown, createHost: () => T, schema: ManagedFields): T {
        return this.decodeInternal(document, createHost, schema, false)!;
    }
    /** S6: live native host is already constructed by Cocos; callbacks are
     * queued until every owner in the native transaction has been linked. */
    hydrate<T extends object>(document: unknown, host: T, schema: ManagedFields, callbacks: (() => void)[]): T {
        return this.decodeInternal(document, () => host, schema, false, callbacks)!;
    }
    private decodeInternal<T extends object>(document: unknown, createHost: () => T, schema: ManagedFields,
        validateOnly: boolean, callbackQueue?: (() => void)[]): T | undefined {
        return this.run(() => {
            this.validateHostSchema(schema);
            checkedJsonSize(document);
            const doc=plain(document,'document');
            if(keys(doc).join(',')!=='managed_objects,props,serialization_version'||doc.serialization_version!==1) fail('document','Unsupported version');
            const table=plain(doc.managed_objects,'managed_objects'), ids=keys(table);
            if(ids.length>MAX_OBJECTS)fail('managed_objects','Object quota exceeded');
            const bindings=new Map<string,ManagedClassBinding>();
            let nextId=this.nextId, count=0, inlineCount=0,eventCount=0;
            for(const id of ids){
                if(!/^r[1-9][0-9]*$/.test(id)||!Number.isSafeInteger(Number(id.slice(1)))||Number(id.slice(1))>=Number.MAX_SAFE_INTEGER)fail(id,'Invalid ID');
                nextId=Math.max(nextId,Number(id.slice(1))+1);
                const entry=plain(table[id],id), binding=typeof entry.type_id==='string'&&this.registry.binding(entry.type_id);
                if(!binding||entry.schema_version!==1||keys(entry).join(',')!=='fields,schema_version,type_id')fail(id,'Unknown class or schema version');
                bindings.set(id,binding);
            }
            const edges=new Map<string,Set<string>>();
            const external = new ExternalReferenceSession(this.external, value => this.registry.bindingForPrototype(Object.getPrototypeOf(value))===undefined);
            const allocated=new Set<object>(), inlineInstances:object[]=[];
            const allocate=(binding:ManagedClassBinding,path:string):object=>{
                const value=new binding.ctor();
                if(Object.getPrototypeOf(value)!==binding.ctor.prototype||allocated.has(value)||external.contains(value))fail(path,'Invalid constructor result');
                allocated.add(value);return value;
            };
            const read=(raw:unknown, rule:ManagedSchema, path:string, owner:string, depth:number, instances?:Map<string,object>):unknown=>{
                if(++count>MAX_VALUES||depth>MAX_DEPTH)fail(path,'Value quota exceeded');
                const w=plain(raw,path);
                if(keys(w).join(',')!==(w.t==='null'?'t':'t,v'))fail(path,'Unknown or missing wire tag field');
                if(w.t==='null'){if(!rule.nullable)fail(path,'Null not allowed');return null;}
                if(rule.kind==='event'){
                    if(++eventCount>4096)fail(path,'EV3 event quota exceeded');
                    if(w.t!=='event')fail(path,'Invalid event wire tag');
                    const event=this.eventDocument(w.v,rule,external,path);
                    return instances?this.events!.hydrate(event.document,event.targets):undefined;
                }
                if(rule.kind==='array'){
                    if(w.t!=='array'||!Array.isArray(w.v)||w.v.length>MAX_VALUES)fail(path,'Invalid array');
                    if(instances)return Array.from(w.v,(v,i)=>read(v,rule.element,path+'['+i+']',owner,depth+1,instances));
                    for(let i=0;i<w.v.length;i++)read(w.v[i],rule.element,path+'['+i+']',owner,depth+1);return undefined;
                }
                if(rule.kind==='record'||rule.kind==='map'){
                    if(w.t!==rule.kind||!Array.isArray(w.v)||w.v.length>MAX_VALUES)fail(path,'Invalid collection');
                    const seenKeys=new Set<string>();
                    const record=dictionary<unknown>(), map=new SerializableMap<unknown,unknown>();
                    for(let i=0;i<w.v.length;i++){
                        const at=path+'['+i+']', entry=plain(w.v[i],at);
                        if(keys(entry).join(',')!=='key,value')fail(at,'Invalid collection entry');
                        if(rule.kind==='record'){
                            const k=recordKey(entry.key,rule.key,at);
                            if(seenKeys.has(k))fail(at,'Duplicate record key');
                            seenKeys.add(k);
                            const value=read(entry.value,rule.value,at+'.value',owner,depth+1,instances);if(instances)record[k]=value;
                        }else{
                            const wire=plain(entry.key,at+'.key');
                            const keyRule=rule.key.kind==='literal-keys' ? {kind:wire.t==='string'?'string':'number'} as ManagedSchema : rule.key;
                            if(rule.key.kind==='literal-keys' && rule.key.values.indexOf(wire.v as string | number)<0)fail(at,'Unknown literal key');
                            const k=read(wire,keyRule,at+'.key',owner,depth+1,instances);
                            // Preflight uses the validated wire ID, not an unallocated object.
                            const identity=wire.t==='external_ref' ? JSON.stringify([wire.t,externalIdentity(wire.v as ExternalReferenceId)]) : JSON.stringify([wire.t,wire.v]);
                            if(seenKeys.has(identity))fail(at,'Duplicate map key');
                            seenKeys.add(identity);
                            const v=read(entry.value,rule.value,at+'.value',owner,depth+1,instances);
                            if(instances)map.set(k,v);
                        }
                    }
                    if(rule.kind==='record'){requiredKeys(rule,seenKeys,path);return record;}
                    return map;
                }
                if(rule.kind==='object'){
                    if(w.t!=='object')fail(path,'Invalid inline object tag');
                    const entry=plain(w.v,path), binding=this.inlineBinding(rule.classId,path);
                    if(entry.type_id!==rule.classId||entry.schema_version!==1||keys(entry).join(',')!=='fields,schema_version,type_id')fail(path,'Invalid inline class or schema version');
                    if(++inlineCount+ids.length>MAX_OBJECTS)fail(path,'Object quota exceeded');
                    const target=instances?allocate(binding,path):undefined;
                    readFields(entry.fields,binding.fields,owner,instances,target,path,depth+1);
                    if(target)inlineInstances.push(target);
                    return target;
                }
                if(rule.kind==='external-reference'){
                    if(w.t!=='external_ref')fail(path,'Invalid external reference tag');
                    return external.read(w.v,rule,path);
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
            const readFields=(raw:unknown,fields:ManagedFields,owner:string,instances?:Map<string,object>,target?:object,path=owner,depth=0)=>{
                const data=exactFields(raw,fields,path);
                for(const k of keys(fields)){
                    const v=read(data[k],fields[k],path+'.'+k,owner,depth,instances);
                    if(target)Object.defineProperty(target,k,{value:v,writable:true,enumerable:true,configurable:true});
                }
            };
            readFields(doc.props,schema,'host');
            for(const id of ids)readFields(plain(table[id],id).fields,bindings.get(id)!.fields,id);
            // Cocos ccbuild uses Babel loose spread (Set -> concat(Set), not iteration).
            const reachable=new Set<string>(), pending=Array.from(edges.get('host')||[]);
            while(pending.length){const id=pending.pop()!;if(reachable.has(id))continue;reachable.add(id);for(const child of edges.get(id)||[])pending.push(child);}
            if(reachable.size!==ids.length)fail('managed_objects','Unreachable object');
            if(validateOnly)return undefined;
            // All wire data validated before calling any factory or constructor.
            const instances=new Map<string,object>();
            for(const id of ids)instances.set(id,allocate(bindings.get(id)!,id));
            const host=createHost();
            if(!host||typeof host!=='object'||allocated.has(host)||external.contains(host))fail('host','Invalid host factory result');
            allocated.add(host);
            count=0;inlineCount=0;eventCount=0;
            readFields(doc.props,schema,'host',instances,host);
            for(const id of ids)readFields(plain(table[id],id).fields,bindings.get(id)!.fields,id,instances,instances.get(id));
            const notify=()=>{
                for(const value of inlineInstances)callback(value,'onAfterDeserialize');
                for(const id of ids)callback(instances.get(id)!,'onAfterDeserialize');
                callback(host,'onAfterDeserialize');
            };
            if(callbackQueue)callbackQueue.push(notify);else notify();
            // A successful decode starts a new host identity scope.
            this.ids=new WeakMap();for(const [id,value] of instances)this.ids.set(value,id);
            this.nextId=nextId;
            return host;
        });
    }
}
