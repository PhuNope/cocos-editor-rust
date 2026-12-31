// EV2: only generated, explicit callables; event data never becomes a JS name.
import {
    SerializableEvent, SerializableEventTuple, SerializableEventScalar, SerializableEventScalarType,
    SerializableEventMethod, SerializableEventTarget, SerializableEventResolver, SerializableEventConversionResolver, SerializableEventDocument,
    SerializableEventSubscription, validateEventMethod, validateEventDocument, acceptsEventScalar,
} from './SerializableEvent';

export interface EventListenerOptions {
    readonly id?: string;
    readonly aliases?: readonly string[];
    readonly parameterIds?: readonly string[];
    readonly pure?: boolean;
}
/** Compiler-recognized opt-in metadata. No reflection or registration at runtime. */
export function EventListener(_options: EventListenerOptions = {}): MethodDecorator { return () => {}; }
export function EventConverter(_options: {readonly id: string}): MethodDecorator { return () => {}; }

export interface EventCallableDefinition {
    readonly method: SerializableEventMethod;
    readonly kind: SerializableEventTarget['kind'];
    readonly aliases: readonly string[];
    readonly matches?: (target: object) => boolean;
    readonly invoke: (target: object | undefined, args: readonly SerializableEventScalar[]) => void;
}
export interface EventConverterDefinition {
    readonly id: string;
    readonly from: SerializableEventScalarType;
    readonly to: SerializableEventScalarType;
    readonly convert: (value: SerializableEventScalar) => SerializableEventScalar;
}
export interface EventCallableTarget {
    readonly kind: 'component' | 'scriptable';
    readonly id: string;
    readonly value: object;
    /** Trusted scene / asset owner decides native validity and enabled state. */
    readonly isLive: () => boolean;
}
type Callable = (...args: SerializableEventScalar[]) => void;
interface TargetEntry {
    readonly target: EventCallableTarget;
    readonly cache: Map<string, Callable>;
    active: boolean;
}
const MAX_METHODS=4096, MAX_ALIASES=16384, MAX_CONVERTERS=256, MAX_TARGETS=16384;
const validId=(v: unknown):v is string=>typeof v==='string' && /^[A-Za-z0-9_.:@/-]{1,128}$/.test(v);
const isScalarType=(value: unknown):value is SerializableEventScalarType=>value==='number'||value==='string'||value==='boolean';
function fail(message:string):never { throw Error('CallableRegistry: '+message); }
function same(a:SerializableEventMethod,b:SerializableEventMethod):boolean {
    return a.id===b.id&&a.declaringTypeId===b.declaringTypeId&&a.signatureId===b.signatureId
        &&a.parameters.length===b.parameters.length&&a.parameters.every((p,i)=>p.id===b.parameters[i].id&&p.type===b.parameters[i].type);
}
const builtinConverters: readonly EventConverterDefinition[]=[
    {id:'ev2:bool-to-string',from:'boolean',to:'string',convert:v=>v===true?'true':'false'},
    {id:'ev2:number-to-string',from:'number',to:'string',convert:v=>String(v)},
];
/** Immutable generated definitions, per scene/asset scope live target table. A
 * disposed scope or detached target cannot be revived by a retained callable.
 * Alias metadata is for explicit editor repair only, never runtime fallback. */
export class CallableRegistry {
    private readonly methods=new Map<string,EventCallableDefinition>();
    private readonly aliases=new Map<string,SerializableEventMethod>();
    private readonly converters=new Map<string,EventConverterDefinition>();
    private readonly targets=new Map<string,TargetEntry>();
    private readonly targetIds=new WeakMap<object,string>();
    private readonly statics=new Map<string,Callable>();
    private disposed=false;
    public constructor(definitions: readonly EventCallableDefinition[], converters: readonly EventConverterDefinition[] = []) {
        if (!Array.isArray(definitions)||definitions.length>MAX_METHODS||!Array.isArray(converters)||converters.length>MAX_CONVERTERS) fail('registry budget exceeded');
        for(const d of definitions as readonly EventCallableDefinition[]){
            const m=validateEventMethod(d.method);
            if(this.methods.has(m.id)||['component','scriptable','static'].indexOf(d.kind)<0||typeof d.invoke!=='function'
                ||(d.kind!=='static'&&typeof d.matches!=='function')||!Array.isArray(d.aliases)||d.aliases.length>32) fail('invalid or duplicate callable');
            this.methods.set(m.id,Object.freeze({method:m,kind:d.kind,invoke:d.invoke,matches:d.matches,aliases:Object.freeze(Array.from<string>(d.aliases))}));
        }
        for(const d of this.methods.values()) for(const alias of d.aliases){
            if (!validId(alias)||this.methods.has(alias)||this.aliases.has(alias)||this.aliases.size>=MAX_ALIASES) fail('duplicate or invalid alias');
            this.aliases.set(alias,d.method);
        }
        for(const c of [...builtinConverters,...converters]){
            if(!validId(c.id)||!isScalarType(c.from)||!isScalarType(c.to)||typeof c.convert!=='function'||this.converters.has(c.id)) fail('duplicate or invalid converter');
            this.converters.set(c.id,Object.freeze({id:c.id,from:c.from,to:c.to,convert:c.convert}));
        }
    }
    public repairAlias(id:string):SerializableEventMethod|undefined {return this.aliases.get(id);}
    private entryKey(kind:string,id:string):string{return kind+'|'+id;}
    public attachTarget(input:EventCallableTarget):SerializableEventSubscription{
        if(this.disposed||!validId(input.id)||(input.kind!=='component'&&input.kind!=='scriptable')||!input.value||typeof input.value!=='object'||typeof input.isLive!=='function') fail('invalid target');
        const key=this.entryKey(input.kind,input.id);
        if(this.targets.size>=MAX_TARGETS||this.targets.has(key)||this.targetIds.has(input.value))fail('duplicate target or scope budget exceeded');
        const target=Object.freeze({kind:input.kind,id:input.id,value:input.value,isLive:input.isLive});
        const entry:TargetEntry={target,cache:new Map(),active:true};
        this.targets.set(key,entry);this.targetIds.set(target.value,key);
        return {get active(){return entry.active;},dispose:()=>{
            if(!entry.active)return;
            entry.active=false;entry.cache.clear();this.targets.delete(key);this.targetIds.delete(target.value);
        }};
    }
    private definition(target:SerializableEventTarget,method:SerializableEventMethod):EventCallableDefinition|undefined{
        if(this.disposed)return undefined;
        const d=this.methods.get(method.id);
        if(!d||!same(d.method,method)||d.kind!==target.kind||
            (target.kind==='static'&&target.id!==d.method.declaringTypeId))return undefined;
        return d;
    }
    private live(entry:TargetEntry,d:EventCallableDefinition):boolean{
        return !this.disposed&&entry.active&&entry.target.isLive()&&d.matches!(entry.target.value);
    }
    private call(d:EventCallableDefinition,target:object|undefined,args:SerializableEventScalar[]):void{
        if(args.length!==d.method.parameters.length||!d.method.parameters.every((p,i)=>acceptsEventScalar(p.type,args[i])))fail('callable arguments mismatch');
        d.invoke(target,args);
    }
    public readonly resolve:SerializableEventResolver=(target,method)=>{
        const d=this.definition(target,method);if(!d)return undefined;
        if(target.kind==='static'){
            let cached=this.statics.get(d.method.id);
            if(!cached){cached=(...args)=>{if(this.disposed)fail('callable unavailable');this.call(d,undefined,args);};this.statics.set(d.method.id,cached);}
            return cached;
        }
        const entry=this.targets.get(this.entryKey(target.kind,target.id));
        if(!entry||!this.live(entry,d))return undefined;
        let cached=entry.cache.get(d.method.id);
        if(!cached){cached=(...args)=>{if(!this.live(entry,d))fail('callable unavailable');this.call(d,entry.target.value,args);};entry.cache.set(d.method.id,cached);}
        return cached;
    };
    public readonly resolveConversion:SerializableEventConversionResolver=(id,from,to)=>{
        const c=this.converters.get(id);
        if(this.disposed||!c||c.from!==from||c.to!==to)return undefined;
        return value=>{
            if(this.disposed||!acceptsEventScalar(from,value))fail('converter unavailable or invalid input');
            const result=c.convert(value);
            if(!acceptsEventScalar(to,result))fail('converter returned incompatible scalar');
            return result;
        };
    };
    /** Check signature and converter metadata for every row (including disabled)
     * before replacing event data. No target constructors/callables execute. */
    public configureEvent<TArgs extends SerializableEventTuple>(event:SerializableEvent<TArgs>,input:unknown):void{
        const doc=this.validateDocument(input);
        event.configure(doc,this.resolve,this.resolveConversion);
    }
    /** Populate resolution caches without invoking gameplay or converters. */
    public prewarmDocument(input:unknown):void {
        const doc=this.validateDocument(input);
        for(const row of doc.bindings){
            if(!row.enabled)continue;
            this.resolve(row.target,row.method); // unavailable/disabled target remains inert
            for(const arg of row.arguments)if(arg.source==='converted'){
                const from=doc.declaration.parameters.find(p=>p.id===arg.eventParameterId)!;
                const to=row.method.parameters.find(p=>p.id===arg.parameterId)!;
                this.resolveConversion(arg.converterId,from.type,to.type);
            }
        }
    }
    public validateDocument(input:unknown):SerializableEventDocument{
        if(this.disposed)fail('registry disposed');
        const doc=validateEventDocument(input);
        for(const row of doc.bindings){
            if(!this.definition(row.target,row.method))fail('unknown callable, signature or target kind');
            for(const arg of row.arguments)if(arg.source==='converted'){
                const from=doc.declaration.parameters.find(p=>p.id===arg.eventParameterId)!.type;
                const to=row.method.parameters.find(p=>p.id===arg.parameterId)!.type;
                if(!this.resolveConversion(arg.converterId,from,to))fail('missing or incompatible converter');
            }
        }
        return doc;
    }
    /** Generated type guard only; does not attach or call a target. */
    public acceptsTarget(target:SerializableEventTarget,method:SerializableEventMethod,value:object):boolean{
        const d=this.definition(target,method);
        return !!d&&target.kind!=='static'&&!!d.matches?.(value);
    }
    public dispose():void{
        if(this.disposed)return;this.disposed=true;
        for(const entry of this.targets.values()){entry.active=false;entry.cache.clear();this.targetIds.delete(entry.target.value);}
        this.targets.clear();this.statics.clear();
    }
}
