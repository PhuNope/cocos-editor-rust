// S6 versioned native carrier adapter. The native serializer handles actual
// Cocos __id__ / __uuid__ references; this layer restores the typed owner-local
// graph (Map, Record, aliases, cycles) before engine lifecycle.
import { ManagedGraphCodec, ManagedGraphRegistry, ManagedClassBinding, ManagedFields, ManagedGraphDocument } from './ManagedGraph';
import { NativeEventScope, nativeEventRuntimeInstalled } from './ManagedEventRuntime';
import type { EventCallableDefinition } from './CallableRegistry';
import { parseManagedJson, utf8Size, checkedJsonSize } from './ManagedWireGuard';
import { ExternalReferenceId, ExternalReferenceKind, ExternalReferenceSchema, externalIdentity, isExternalKind } from './ExternalReference';

export interface NativeManagedCarrier {
    _managedGraphDocument: string;
    _managedGraphReferences: readonly object[];
}
type Constructor = new () => object;
export interface NativeManagedPort {
    classForId(id: string): Constructor | undefined;
    isScriptableCarrier(value: object): boolean;
    isKind(value: object, kind: ExternalReferenceKind): boolean;
    assetUuid(value: object): string | undefined;
    isDefaultAsset(value: object): boolean;
    nativeEventCallables?():readonly EventCallableDefinition[];
    isEventOwnerLive?(carrier:object):boolean;
    isEventTargetLive?(value:object, kind:'component'|'scriptable', carrier:object):boolean;
}
interface ReferenceRow extends ExternalReferenceId { runtimeUuid?: string }
interface Envelope {
    version: 1;
    host: string;
    runtimeClass: string;
    scope: 'scene' | 'asset';
    document: ManagedGraphDocument;
    references: ReferenceRow[];
}
const MAX_NATIVE_OWNERS=1024,MAX_NATIVE_GROUP_BYTES=32*1024*1024,MAX_NATIVE_GROUP_REFS=32768,MAX_NATIVE_GROUP_OBJECTS=10000;
interface Registry {
    compiled: ManagedGraphRegistry;
    schemas: ReadonlyMap<string, ManagedFields>;
    hostClasses: ReadonlyMap<string,string>;
}
interface RegistrationIdentity{
    bindings:readonly ManagedClassBinding[];
    schemas:ReadonlyMap<string,ManagedFields>;
    hostClasses?:ReadonlyMap<string,string>;
}
let registry: Registry | undefined;
let registrationIdentity: RegistrationIdentity | undefined;
const ready = new WeakMap<object, object>();
const readyPlans = new WeakMap<NativeManagedCarrier,Plan>();
const failed = new WeakMap<object, Error>();
let active = false;

export function installNativeManagedRuntime(bindings: readonly ManagedClassBinding[], schemas: ReadonlyMap<string, ManagedFields>,
    hostRuntimeClasses?:ReadonlyMap<string,string>): void {
    if (registrationIdentity) {
        if (registrationIdentity.bindings === bindings && registrationIdentity.schemas === schemas&&registrationIdentity.hostClasses===hostRuntimeClasses) return;
        throw Error('Native managed runtime already installed; restart the player for new bindings');
    }
    const compiled=new ManagedGraphRegistry(bindings);
    if(schemas.size>10000)fail('Native host registry quota exceeded');
    const schemaCopy=new Map<string,ManagedFields>(),hostClasses=new Map<string,string>(),mapped=new Set<string>();
    let total=0;
    for (const [id, fields] of schemas) {
        if (!idValid(id) || schemaCopy.has(id)) fail('Invalid or duplicate native managed host schema');
        total+=checkedJsonSize(fields);if(total>8*1024*1024)fail('Native host schema registry byte quota exceeded');
        schemaCopy.set(id,compiled.prepareFields(fields));
        const mappedClass=hostRuntimeClasses?.get(id)||id;
        if(!idValid(mappedClass)||mapped.has(mappedClass))fail('Invalid or conflicting native host class mapping');
        mapped.add(mappedClass);hostClasses.set(id,mappedClass);
    }
    if(hostRuntimeClasses)for(const id of hostRuntimeClasses.keys()){if(!schemaCopy.has(id))fail('Host class mapping lacks generated schema');}
    registry={compiled,schemas:schemaCopy,hostClasses};
    registrationIdentity={bindings,schemas,hostClasses:hostRuntimeClasses};
}

function fail(message: string): never { throw Error('S6 native hydration: '+message); }
function object(v: unknown): v is object { return !!v && typeof v === 'object'; }
function plain(v: unknown): v is Record<string,unknown> { return object(v) && (Object.getPrototypeOf(v)===Object.prototype||Object.getPrototypeOf(v)===null); }
function exact(v: Record<string,unknown>, keys: string): boolean { return Object.keys(v).sort().join(',')===keys; }
function idValid(id: unknown): id is string { return typeof id==='string'&&id.length>0&&id.length<=1024&&id.trim()===id&&!/[\u0000-\u001f\u007f]/.test(id); }
function parse(carrier: NativeManagedCarrier): Envelope {
    const raw = carrier._managedGraphDocument;
    if (typeof raw!=='string'||!raw.length||raw.length>512*1024) fail('Invalid or oversized managed carrier');
    const v: unknown=parseManagedJson(raw,512*1024);
    if (!plain(v)||!exact(v,'document,host,references,runtimeClass,scope,version')||v.version!==1||!idValid(v.host)||!idValid(v.runtimeClass)||
        (v.scope!=='scene'&&v.scope!=='asset')||!plain(v.document)||!Array.isArray(v.references)||v.references.length>4096||
        !Array.isArray(carrier._managedGraphReferences)||v.references.length!==carrier._managedGraphReferences.length) fail('Invalid managed native envelope');
    const seen=new Set<string>();
    for (const row of v.references) {
        if(!plain(row)||!isExternalKind(row.kind)||!idValid(row.id))fail('Malformed native reference row');
        const external=row.kind==='asset'||row.kind==='scriptable';
        if(!exact(row,external?'id,kind,runtimeUuid':'id,kind')||(external&&!idValid(row.runtimeUuid)))fail('Malformed native reference UUID');
        if(v.scope==='asset'&&!external)fail('ScriptableObject cannot reference scene objects');
        const key=externalIdentity({kind:row.kind,id:row.id});
        if(seen.has(key))fail('Duplicate native reference identity');seen.add(key);
    }
    return v as unknown as Envelope;
}
/** Dynamic Cocos object-table preflight before deserializer class fallback.
 * Does not require resolved dependencies or invoke constructors. */
export function validateNativeManagedHeader(carrier:NativeManagedCarrier, nativeClass:string):void{
    const env=parse(carrier);
    if(!registry?.schemas.has(env.host))fail('Generated native managed registry or host schema missing');
    if(registry.hostClasses.get(env.host)!==env.runtimeClass)fail('Native host schema/class binding mismatch');
    if(env.scope==='scene'&&env.runtimeClass!==nativeClass)fail('Serialized native host class mismatch');
    if(env.scope==='asset'&&nativeClass!=='cc.ManagedScriptableAsset')fail('Serialized ScriptableObject carrier mismatch');
    // Plain JSON already byte/structure checked. Refuse event wire without
    // generated registry before native class construction/fallback.
    const pending:unknown[]=[env.document];
    while(pending.length){
        const value=pending.pop();
        if(!value||typeof value!=='object')continue;
        if((value as {t?:unknown}).t==='event'&&!nativeEventRuntimeInstalled())fail('EV3 generated callable registry missing');
        for(const key of Object.keys(value))pending.push((value as Record<string,unknown>)[key]);
    }
}
/** EV6 pre-admission check using trusted prototype-only identities derived
 * from verified native tables. No constructor, callback or asset load occurs. */
export function validateNativeManagedContentCarrier(carrier:NativeManagedCarrier,nativeClass:string,
    host:object,resolveReference:(row:ReferenceRow,index:number)=>object,port:NativeManagedPort):void {
    validateNativeManagedHeader(carrier,nativeClass);
    const r=registry!,env=parse(carrier),schema=r.schemas.get(env.host)!;
    const ctor=port.classForId(env.runtimeClass);
    if(!ctor||Object.getPrototypeOf(host)!==ctor.prototype)fail('EV6 incompatible host identity');
    const actual=new Map<string,object>(),reverse=new Map<object,string>(),used=new Set<string>();
    for(const [i,row] of env.references.entries()){
        const value=resolveReference(row,i),key=externalIdentity(row);
        if(!object(value)||value===host||reverse.has(value))fail('EV6 invalid or overlapping native reference');
        actual.set(key,value);reverse.set(value,key);
    }
    const scope=new NativeEventScope(()=>host,env.scope,(value,id)=>{
        const type=port.classForId(id);return !!type&&value instanceof type;
    },()=>false,()=>false,port.nativeEventCallables);
    try{
        const codec=new ManagedGraphCodec(r.compiled,{scope:env.scope,resolver:{
            resolve:(kind,id)=>{const key=externalIdentity({kind,id});used.add(key);return actual.get(key);},
            identify:(value,kind)=>{const key=reverse.get(value);if(!key)return undefined;const [k,id]=JSON.parse(key) as [ExternalReferenceKind,string];return k===kind?id:undefined;},
            isAssignable:(value,rule)=>{const type=port.classForId(rule.classId);return !!type&&value instanceof type;},
        }},scope);
        codec.validate(env.document,schema);
        if(used.size!==actual.size)fail('EV6 unused or missing native reference');
    }finally{scope.dispose();}
}
interface Plan {
    carrier: NativeManagedCarrier;
    host: object;
    ctor:Constructor;
    asset:boolean;
    env: Envelope;
    schema: ManagedFields;
    codec?: ManagedGraphCodec;
    eventScope?: NativeEventScope;
}
function constructorMatches(value:object,ctor:Constructor): boolean { return Object.getPrototypeOf(value)===ctor.prototype; }

/** Native asset manager has completed dependency assignment before this call.
 * Accepts a complete detached scene/clone or one fully loaded Scriptable asset.
 * All wires preflight first; all fields link before any serialization callback.
 * Failure poisons this newly loaded group and prevents native lifecycle. */
export function hydrateNativeManagedOwners(owners: readonly NativeManagedCarrier[], port: NativeManagedPort): void {
    const pending=owners.filter(c=>c._managedGraphDocument!==''&&!ready.has(c));
    if(!pending.length)return;
    if(active)fail('Reentrant native hydration');
    if(pending.length>MAX_NATIVE_OWNERS)fail('Native owner group quota exceeded');
    active=true;
    const plans=new Map<NativeManagedCarrier,Plan>();
    const callbacks:(()=>void)[]=[];
    const originals=new Map<object,Map<string,PropertyDescriptor|undefined>>();
    const discovered=new Set<NativeManagedCarrier>(pending);
    try {
        const r=registry;if(!r)fail('Generated native managed registry not initialized');
        // Discover iteratively. A malicious ScriptableObject dependency chain
        // must hit a real quota, not a JavaScript recursive-stack exception.
        const queue=Array.from(discovered);let bytes=0,refs=0,objects=0;
        for(let at=0;at<queue.length;at++){
            const carrier=queue[at], bad=failed.get(carrier);if(bad)throw bad;
            if(ready.has(carrier))continue;
            if(plans.size>=MAX_NATIVE_OWNERS)fail('Native owner group quota exceeded');
            bytes+=utf8Size(carrier._managedGraphDocument);if(bytes>MAX_NATIVE_GROUP_BYTES)fail('Native owner group byte quota exceeded');
            const env=parse(carrier),schema=r.schemas.get(env.host),ctor=port.classForId(env.runtimeClass);
            if(!schema||!ctor||r.hostClasses.get(env.host)!==env.runtimeClass)fail('Unknown or mismatched host class/schema: '+env.host);
            const asset=port.isScriptableCarrier(carrier);
            if((env.scope==='asset')!==asset)fail('Native host scope mismatch');
            refs+=env.references.length;objects+=Object.keys(env.document.managed_objects||{}).length;
            if(refs>MAX_NATIVE_GROUP_REFS||objects>MAX_NATIVE_GROUP_OBJECTS)fail('Native owner group reference/object quota exceeded');
            // Prototype-only placeholders support preflight of ScriptableObject
            // dependencies and cycles without invoking ANY user graph or asset
            // constructor. Cocos itself already constructed native components.
            const host=asset?Object.create(ctor.prototype) as object:carrier;
            if(!constructorMatches(host,ctor))fail('Native host runtime class mismatch');
            for(const key of Object.keys(schema)){
                if(!asset&&['node','_id','_name','_objFlags','_enabled','__prefab','enabled','uuid','internalOnLoad','internalPreload','internalOnDestroy','onLoad','onEnable','onDisable','onDestroy'].indexOf(key)>=0)fail('Reserved native Component field '+key);
            }
            plans.set(carrier,{carrier,host,ctor,asset,env,schema});
            for(let i=0;i<env.references.length;i++){
                const row=env.references[i],raw=carrier._managedGraphReferences[i];
                if(!object(raw)||!port.isKind(raw,row.kind))fail('Unresolved/incompatible native '+row.kind+' '+row.id);
                if(row.runtimeUuid&&(port.isDefaultAsset(raw)||port.assetUuid(raw)!==row.runtimeUuid))fail('Unresolved native asset UUID '+row.runtimeUuid);
                if(row.kind==='scriptable'&&!ready.has(raw)){
                    const child=raw as NativeManagedCarrier;
                    if(!discovered.has(child)){if(discovered.size>=MAX_NATIVE_OWNERS)fail('Native owner group quota exceeded');discovered.add(child);queue.push(child);}
                }
            }
        }
        function link(plan:Plan):void{
            const actual=new Map<string,object>(),reverse=new Map<object,string>(),carriers=new Map<object,object>();
            for(let i=0;i<plan.env.references.length;i++){
                const row=plan.env.references[i],raw=plan.carrier._managedGraphReferences[i];
                const value=row.kind==='scriptable'?(ready.get(raw)||plans.get(raw as NativeManagedCarrier)?.host):raw;
                if(!value||value===plan.host)fail('External reference overlaps managed host or is missing');
                const identity=externalIdentity(row);
                if(reverse.has(value)&&reverse.get(value)!==identity)fail('Conflicting native external identity');
                actual.set(identity,value);reverse.set(value,identity);carriers.set(value,raw);
            }
            plan.eventScope?.dispose();
            const ownerLive=()=>port.isEventOwnerLive?port.isEventOwnerLive(plan.carrier):true;
            plan.eventScope=new NativeEventScope(()=>plan.host,plan.env.scope,(value,id)=>{
                const type=port.classForId(id);return !!type&&value instanceof type;
            },ownerLive,(value,kind)=>port.isEventTargetLive?port.isEventTargetLive(value,kind,value===plan.host?plan.carrier:carriers.get(value)||value):true,port.nativeEventCallables);
            plan.codec=new ManagedGraphCodec(r!.compiled,{scope:plan.env.scope,resolver:{
                resolve:(kind,id)=>actual.get(externalIdentity({kind,id})),
                identify:(value,kind)=>{
                    const id=reverse.get(value);if(!id)return undefined;
                    const [k,v]=JSON.parse(id) as [ExternalReferenceKind,string];
                    return k===kind?v:undefined;
                },
                isAssignable:(value,rule:ExternalReferenceSchema)=>{const type=port.classForId(rule.classId);return !!type&&value instanceof type;},
            }},plan.eventScope);
        }
        for(const plan of plans.values()){link(plan);plan.codec!.validate(plan.env.document,plan.schema);}
        // All wire data and external identities are now preflighted. Allocate
        // actual ScriptableObject host shells once, then resolve real instances.
        const allocated=new Set<object>();
        for(const plan of plans.values()){
            if(plan.asset)plan.host=new plan.ctor();
            if(!constructorMatches(plan.host,plan.ctor)||allocated.has(plan.host))fail('Invalid native host constructor result');
            allocated.add(plan.host);
            const before=new Map<string,PropertyDescriptor|undefined>();
            for(const key of Object.keys(plan.schema)){
                const descriptor=Object.getOwnPropertyDescriptor(plan.host,key);
                if((descriptor&&!descriptor.configurable)||(!descriptor&&!Object.isExtensible(plan.host)))fail('Non-writable host field: '+key);
                before.set(key,descriptor);
            }
            originals.set(plan.host,before);
        }
        for(const plan of plans.values()){link(plan);plan.codec!.hydrate(plan.env.document,plan.host,plan.schema,callbacks);}
        for(const plan of plans.values()){ready.set(plan.carrier,plan.host);readyPlans.set(plan.carrier,plan);}
        for(const callback of callbacks)callback();
    } catch(e) {
        const error=e instanceof Error?e:new Error(String(e));
        for(const plan of plans.values())plan.eventScope?.dispose();
        for(const carrier of discovered){ready.delete(carrier);readyPlans.delete(carrier);failed.set(carrier,error);}
        // Restore prior serialized host fields on constructor/link/callback
        // failure. Arbitrary user callback side effects cannot be rolled back;
        // the entire failed group stays poisoned and cannot enter lifecycle.
        for(const [host,fields] of originals)for(const [key,before] of fields){
            try{if(before)Object.defineProperty(host,key,before);else Reflect.deleteProperty(host,key);}catch(_){/* poisoned, fail closed */}
        }
        throw error;
    } finally {active=false;}
}

export function disposeNativeManagedEvents(carrier:NativeManagedCarrier):void{
    readyPlans.get(carrier)?.eventScope?.dispose();
}

export function getNativeManagedScriptable(carrier:NativeManagedCarrier, port:NativeManagedPort):object {
    const error=failed.get(carrier);if(error)throw error;
    const existing=ready.get(carrier);if(existing)return existing;
    if(!port.isScriptableCarrier(carrier))fail('Expected ScriptableObject carrier');
    hydrateNativeManagedOwners([carrier],port);
    return ready.get(carrier)||fail('Unhydrated ScriptableObject');
}

/** A hydrated live Node clone uses its current values, not stale authored
 * values. Cocos already cloned the native reference array; this re-encodes
 * managed values against the source's exact loaded reference identities.
 * New unregistered external objects fail rather than being guessed. */
export function captureNativeManagedClone(source:NativeManagedCarrier,target:NativeManagedCarrier):void {
    const plan=readyPlans.get(source);
    if(!plan)return; // prefab templates keep their original authored envelope
    if(target._managedGraphReferences.length!==source._managedGraphReferences.length)fail('Native clone reference array changed');
    const document=plan.codec!.encode(plan.host,plan.schema);
    const text=JSON.stringify({...plan.env,document});
    if(utf8Size(text)>512*1024)fail('Native clone graph exceeds byte budget');
    target._managedGraphDocument=text;
}
