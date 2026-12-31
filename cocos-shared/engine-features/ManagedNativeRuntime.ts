// S6 versioned native carrier adapter. The native serializer handles actual
// Cocos __id__ / __uuid__ references; this layer restores the typed owner-local
// graph (Map, Record, aliases, cycles) before engine lifecycle.
import { ManagedGraphCodec, ManagedClassBinding, ManagedFields, ManagedGraphDocument } from './ManagedGraph';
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
interface Registry {
    bindings: readonly ManagedClassBinding[];
    schemas: ReadonlyMap<string, ManagedFields>;
}
let registry: Registry | undefined;
let registrationIdentity: Registry | undefined;
const ready = new WeakMap<object, object>();
const readyPlans = new WeakMap<NativeManagedCarrier,Plan>();
const failed = new WeakMap<object, Error>();
let active = false;

export function installNativeManagedRuntime(bindings: readonly ManagedClassBinding[], schemas: ReadonlyMap<string, ManagedFields>): void {
    if (registrationIdentity) {
        if (registrationIdentity.bindings === bindings && registrationIdentity.schemas === schemas) return;
        throw Error('Native managed runtime already installed; restart the player for new bindings');
    }
    // Exercise strict class/schema validation at startup, not on first frame.
    new ManagedGraphCodec(bindings);
    const copy = JSON.parse(JSON.stringify(bindings.map(b=>({ fields:b.fields, baseClassIds:b.baseClassIds, interfaceIds:b.interfaceIds })))) as Array<Pick<ManagedClassBinding,'fields'|'baseClassIds'|'interfaceIds'>>;
    const schemaCopy = new Map<string, ManagedFields>();
    for (const [id, fields] of schemas) {
        if (!id || schemaCopy.has(id)) throw Error('Duplicate native managed host schema');
        schemaCopy.set(id, JSON.parse(JSON.stringify(fields)) as ManagedFields);
    }
    registry = { bindings: bindings.map((b,i)=>({...b,...copy[i]})), schemas: schemaCopy };
    registrationIdentity={bindings,schemas};
}

function fail(message: string): never { throw Error('S6 native hydration: '+message); }
function object(v: unknown): v is object { return !!v && typeof v === 'object'; }
function plain(v: unknown): v is Record<string,unknown> { return object(v) && (Object.getPrototypeOf(v)===Object.prototype||Object.getPrototypeOf(v)===null); }
function exact(v: Record<string,unknown>, keys: string): boolean { return Object.keys(v).sort().join(',')===keys; }
function idValid(id: unknown): id is string { return typeof id==='string'&&id.length>0&&id.length<=1024&&id.trim()===id&&!/[\u0000-\u001f\u007f]/.test(id); }
function parse(carrier: NativeManagedCarrier): Envelope {
    const raw = carrier._managedGraphDocument;
    if (typeof raw!=='string'||!raw.length||raw.length>512*1024) fail('Invalid or oversized managed carrier');
    const v: unknown=JSON.parse(raw);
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
    if(env.scope==='scene'&&env.runtimeClass!==nativeClass)fail('Serialized native host class mismatch');
    if(env.scope==='asset'&&nativeClass!=='cc.ManagedScriptableAsset')fail('Serialized ScriptableObject carrier mismatch');
}
interface Plan {
    carrier: NativeManagedCarrier;
    host: object;
    env: Envelope;
    schema: ManagedFields;
    codec?: ManagedGraphCodec;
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
    active=true;
    const plans=new Map<NativeManagedCarrier,Plan>();
    const callbacks:(()=>void)[]=[];
    try {
        const r=registry;if(!r)fail('Generated native managed registry not initialized');
        function collect(carrier:NativeManagedCarrier): object {
            const bad=failed.get(carrier);if(bad)throw bad;
            const cached=ready.get(carrier);if(cached)return cached;
            const existing=plans.get(carrier);if(existing)return existing.host;
            if(plans.size>=4096)fail('Native owner group quota exceeded');
            const env=parse(carrier), schema=r!.schemas.get(env.host), ctor=port.classForId(env.runtimeClass);
            if(!schema||!ctor)fail('Unknown host class/schema: '+env.host);
            const asset=port.isScriptableCarrier(carrier);
            if((env.scope==='asset')!==asset)fail('Native host scope mismatch');
            const host=asset?new ctor():carrier;
            if(!constructorMatches(host,ctor))fail('Native host runtime class mismatch');
            // Native Cocos already constructed scene components. Scriptable
            // carrier shells use their declared constructors once; managed
            // graph object constructors wait until all wire preflights pass.
            for(const key of Object.keys(schema)){
                const descriptor=Object.getOwnPropertyDescriptor(host,key);
                if((descriptor&&!descriptor.configurable)||(!descriptor&&!Object.isExtensible(host)))fail('Non-writable host field: '+key);
                if(key==='_managedGraphDocument'||key==='_managedGraphReferences')fail('Reserved native field');
            }
            const plan:Plan={carrier,host,env,schema};plans.set(carrier,plan);
            const actual=new Map<string,object>();
            const reverse=new Map<object,string>();
            for(let i=0;i<env.references.length;i++){
                const row=env.references[i], raw=carrier._managedGraphReferences[i];
                if(!object(raw)||!port.isKind(raw,row.kind))fail('Unresolved/incompatible native '+row.kind+' '+row.id);
                if(row.runtimeUuid&&(port.isDefaultAsset(raw)||port.assetUuid(raw)!==row.runtimeUuid))fail('Unresolved native asset UUID '+row.runtimeUuid);
                const value=row.kind==='scriptable'?collect(raw as NativeManagedCarrier):raw;
                if(value===host)fail('External reference overlaps managed host');
                const identity=externalIdentity(row);
                if(reverse.has(value)&&reverse.get(value)!==identity)fail('Conflicting native external identity');
                actual.set(identity,value);reverse.set(value,identity);
            }
            plan.codec=new ManagedGraphCodec(r!.bindings,{scope:env.scope,resolver:{
                resolve:(kind,id)=>actual.get(externalIdentity({kind,id})),
                identify:(value,kind)=>{
                    const id=reverse.get(value);if(!id)return undefined;
                    const [k,v]=JSON.parse(id) as [ExternalReferenceKind,string];
                    return k===kind?v:undefined;
                },
                isAssignable:(value,rule:ExternalReferenceSchema)=>{
                    const type=port.classForId(rule.classId);
                    return !!type&&value instanceof type;
                },
            }});
            return host;
        }
        for(const carrier of pending)collect(carrier);
        for(const plan of plans.values())plan.codec!.validate(plan.env.document,plan.schema);
        for(const plan of plans.values())plan.codec!.hydrate(plan.env.document,plan.host,plan.schema,callbacks);
        // Publish identity before invoking callbacks so a ScriptableObject
        // callback can inspect an already-linked dependency, even in cycles.
        for(const plan of plans.values()){ready.set(plan.carrier,plan.host);readyPlans.set(plan.carrier,plan);}
        for(const callback of callbacks)callback();
    } catch(e) {
        const error=e instanceof Error?e:new Error(String(e));
        const poisoned=new Set(pending);for(const carrier of plans.keys())poisoned.add(carrier);
        for(const carrier of poisoned){ready.delete(carrier);readyPlans.delete(carrier);failed.set(carrier,error);}
        throw error;
    } finally {active=false;}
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
    if(text.length>512*1024)fail('Native clone graph exceeds byte budget');
    target._managedGraphDocument=text;
}
