// EV3 managed graph event bridge. Native host owns this scope, not the
// SerializableEvent wire. All targets arrive through already-resolved Cocos refs.
import { CallableRegistry, EventCallableDefinition } from './CallableRegistry';
import { SerializableEvent, SerializableEventDocument, SerializableEventDeclaration, SerializableEventTarget, SerializableEventTuple, validateEventDocument } from './SerializableEvent';

export interface ManagedEventTarget { readonly target: SerializableEventTarget; readonly value: object; }
export interface ManagedEventPort {
    self(kind:'component'|'scriptable',classId:string):object;
    validate(document:SerializableEventDocument,targets:readonly ManagedEventTarget[]):void;
    hydrate(document:SerializableEventDocument,targets:readonly ManagedEventTarget[]):SerializableEvent<SerializableEventTuple>;
}
let nativeFactory:((native?:readonly EventCallableDefinition[])=>CallableRegistry)|undefined;
/** Explicit generated bootstrap only. New project registry means new player. */
export function installNativeEventRuntime(factory:(native?:readonly EventCallableDefinition[])=>CallableRegistry):void {
    if(typeof factory!=='function')throw Error('EV3 invalid callable factory');
    if(nativeFactory&&nativeFactory!==factory)throw Error('EV3 callable runtime already installed');
    nativeFactory=factory;
}
export function nativeEventRuntimeInstalled():boolean{return !!nativeFactory;}
export function checkedEventDeclaration(input:unknown):SerializableEventDeclaration {
    return validateEventDocument({declaration:input,bindings:[]}).declaration;
}
export function checkedManagedEvent(input:unknown,declaration:SerializableEventDeclaration):SerializableEventDocument {
    const checked=validateEventDocument(input),a=checked.declaration,b=declaration;
    if(a.version!==b.version||a.eventId!==b.eventId||a.parameters.length!==b.parameters.length||!a.parameters.every((p,i)=>p.id===b.parameters[i].id&&p.type===b.parameters[i].type))
        throw Error('EV3 event declaration/signature changed; explicit repair required');
    return checked;
}
/** Each carrier (including each prefab clone) gets its own registry/targets.
 * The preflight instance has no live attached targets or event subscriptions. */
export class NativeEventScope implements ManagedEventPort {
    private registry?:CallableRegistry;
    private readonly attached=new Map<string,object>();
    private readonly events:SerializableEvent<SerializableEventTuple>[]=[];
    private disposed=false;
    public constructor(private readonly owner:()=>object,private readonly scope:'scene'|'asset',
        private readonly assignable:(target:object,classId:string)=>boolean,
        private readonly ownerLive:()=>boolean,
        private readonly targetLive:(target:object,kind:'component'|'scriptable')=>boolean,
        private readonly nativeCallables?:()=>readonly EventCallableDefinition[]){}
    private getRegistry():CallableRegistry{
        if(this.disposed||!nativeFactory)throw Error('EV3 generated callable registry missing or scope disposed');
        if(!this.registry)this.registry=nativeFactory(this.nativeCallables?.());
        return this.registry;
    }
    public self(kind:'component'|'scriptable',classId:string):object{
        const self=this.owner();
        if((kind==='scriptable')!==(this.scope==='asset')||!this.assignable(self,classId))throw Error('EV3 incompatible self target');
        return self;
    }
    public validate(document:SerializableEventDocument,targets:readonly ManagedEventTarget[]):void{
        const registry=this.getRegistry();registry.validateDocument(document);
        const byKey=new Map(targets.map(t=>[t.target.kind+'|'+t.target.id,t.value]));
        for(const row of document.bindings)if(row.target.kind!=='static'){
            const value=byKey.get(row.target.kind+'|'+row.target.id);
            if(!value||!registry.acceptsTarget(row.target,row.method,value))throw Error('EV3 exact target class/signature mismatch');
        }
    }
    public hydrate(document:SerializableEventDocument,targets:readonly ManagedEventTarget[]):SerializableEvent<SerializableEventTuple>{
        this.validate(document,targets);
        if(this.events.length>=4096)throw Error('EV3 owner event quota exceeded');
        const registry=this.getRegistry();
        for(const {target,value} of targets){
            if(target.kind==='static')throw Error('EV3 static target has no object');
            const kind=target.kind,key=kind+'|'+target.id,old=this.attached.get(key);
            if(old&&old!==value)throw Error('EV3 conflicting exact target');
            if(!old){
                registry.attachTarget({kind,id:target.id,value,isLive:()=>this.ownerLive()&&this.targetLive(value,kind)});
                this.attached.set(key,value);
            }
        }
        const event=new SerializableEvent<SerializableEventTuple>(undefined,this.ownerLive);
        registry.configureEvent(event,document);registry.prewarmDocument(document);this.events.push(event);return event;
    }
    public dispose():void{
        this.disposed=true;
        for(const event of this.events)event.dispose();
        this.events.length=0;this.registry?.dispose();this.attached.clear();
    }
}
