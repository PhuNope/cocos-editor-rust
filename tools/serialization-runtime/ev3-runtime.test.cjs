'use strict';
const {test}=require('node:test'),assert=require('node:assert/strict');
const {ManagedGraphCodec}=require('./dist/ManagedGraph');
const {SerializableEvent}=require('./dist/SerializableEvent');
const {CallableRegistry}=require('./dist/CallableRegistry');
const {installNativeEventRuntime,NativeEventScope}=require('./dist/ManagedEventRuntime');
const {hydrateNativeManagedOwners,installNativeManagedRuntime,captureNativeManagedClone,disposeNativeManagedEvents}=require('./dist/ManagedNativeRuntime');
class Target{constructor(){this.sum=0;this.live=true;}Add(n){this.sum+=n;}}
class State{constructor(){this.pulse=new SerializableEvent();this.next=null;}}
class Host{constructor(){this.hit=new SerializableEvent();this.first=null;this.same=null;this._managedGraphDocument='';this._managedGraphReferences=[];this.after=0;this.live=true;}
 onAfterDeserialize(){assert.ok(this.hit.persistentDocument);assert.equal(this.first,this.same);assert.equal(this.first.next,this.first);if(this.failAfter)throw Error('callback rejected');this.after++;}}
const declaration={version:1,eventId:'event',parameters:[{id:'n',type:'number'}]},rule={kind:'event',declaration};
const method={id:'add',signatureId:'v1',declaringTypeId:'Target',parameters:[{id:'p',type:'number'}]};
const doc={declaration,bindings:[{listenerId:'l',enabled:true,target:{kind:'component',id:'component:2'},method,arguments:[{parameterId:'p',source:'event',eventParameterId:'n'}]}]};
const wire={t:'event',v:doc},stateSchema={pulse:rule,next:{kind:'managed-reference',classId:'State',nullable:true}},schema={hit:rule,first:{kind:'managed-reference',classId:'State'},same:{kind:'managed-reference',classId:'State'}};
const bindings=[{classId:'State',ctor:State,fields:stateSchema}];
installNativeEventRuntime(()=>new CallableRegistry([{method,kind:'component',aliases:[],matches:t=>t instanceof Target,invoke:(t,args)=>t.Add(args[0])}]));
installNativeManagedRuntime(bindings,new Map([['Host',schema]]));
const raw={serialization_version:1,props:{hit:wire,first:{t:'managed_ref',v:'r1'},same:{t:'managed_ref',v:'r1'}},managed_objects:{r1:{type_id:'State',schema_version:1,fields:{pulse:wire,next:{t:'managed_ref',v:'r1'}}}}};
const carrier=(t)=>Object.assign(new Host(),{_managedGraphDocument:JSON.stringify({version:1,host:'Host',runtimeClass:'Host',scope:'scene',document:raw,references:[{kind:'component',id:'component:2'}]}),_managedGraphReferences:[t]});
const port={classForId:id=>({Host,State,Target}[id]),isScriptableCarrier:()=>false,isKind:(v,k)=>k==='component'&&v instanceof Target,assetUuid:()=>undefined,isDefaultAsset:()=>false,isEventOwnerLive:v=>v.live,isEventTargetLive:v=>v.live};
test('EV3 native event nested graph shares managed identity, scopes clones, excludes runtime subscriptions',()=>{
 const t=new Target(),h=carrier(t);hydrateNativeManagedOwners([h],port);assert.equal(h.after,1);assert.equal(t.sum,0);
 h.hit.invoke(3);h.first.pulse.invoke(4);assert.equal(t.sum,7);
 let runtime=0;h.hit.subscribe(()=>runtime++);h.hit.invoke(1);assert.equal(runtime,1);
 const other=new Target(),clone=carrier(other);
 captureNativeManagedClone(h,clone);hydrateNativeManagedOwners([clone],port);
 assert.notEqual(h.first,clone.first);assert.equal(clone.first,clone.same);assert.equal(clone.first.next,clone.first);
 clone.hit.invoke(2);assert.equal(other.sum,2);assert.equal(t.sum,8);assert.equal(runtime,1);
 disposeNativeManagedEvents(h);h.hit.invoke(9);assert.equal(t.sum,8);assert.equal(runtime,1);
});
test('EV3 malformed stale method, missing target or missing scope rejected before any event/callback',()=>{
 let t=new Target(),h=carrier(t),d=JSON.parse(h._managedGraphDocument);d.document.props.hit.v.bindings[0].method.signatureId='stale';h._managedGraphDocument=JSON.stringify(d);
 assert.throws(()=>hydrateNativeManagedOwners([h],port),/signature/);assert.equal(h.after,0);assert.equal(h.hit.persistentDocument,undefined);assert.equal(t.sum,0);
 h=carrier(t);h._managedGraphReferences=[];assert.throws(()=>hydrateNativeManagedOwners([h],port),/envelope/);
 assert.throws(()=>new ManagedGraphCodec(bindings).validate(raw,schema),/scope required/);
 h=carrier(t);h.failAfter=true;const prior=h.hit;assert.throws(()=>hydrateNativeManagedOwners([h],port),/callback rejected/);assert.equal(h.hit,prior);assert.equal(h.after,0);
 assert.throws(()=>hydrateNativeManagedOwners([h],port),/callback rejected/);
});
test('EV3 event declaration mismatch, explicit SO asset scope blocks scene target',()=>{
 const h=carrier(new Target()),bad=JSON.parse(h._managedGraphDocument);bad.document.props.hit.v.declaration.eventId='wrong';h._managedGraphDocument=JSON.stringify(bad);
 assert.throws(()=>hydrateNativeManagedOwners([h],port),/declaration/);
 const scope=new NativeEventScope(()=>({}),'asset',()=>true,()=>true,()=>true);
 const codec=new ManagedGraphCodec([], {scope:'asset',resolver:{resolve:()=>new Target(),identify:()=>'component:2',isAssignable:()=>true}},scope);
 assert.throws(()=>codec.validate({serialization_version:1,props:{hit:wire},managed_objects:{}},{hit:rule}),/cannot target scene/);
});

test('EV3 owner invalidated during dispatch stops remaining persistent and runtime callbacks',()=>{
 let alive=true,count=0;const event=new SerializableEvent(undefined,()=>alive),d=structuredClone(doc);
 d.bindings.push({...d.bindings[0],listenerId:'second'});
 event.configure(d,()=>()=>{count++;alive=false;});
 const sub=event.subscribe(()=>count++);event.invoke(1);
 assert.equal(count,1);assert.equal(sub.active,false);event.invoke(1);assert.equal(count,1);
});
