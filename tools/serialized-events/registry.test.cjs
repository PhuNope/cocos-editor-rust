'use strict';
const {test}=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),os=require('node:os'),{spawnSync}=require('node:child_process');
const root=path.resolve(__dirname,'../..'),tmp=fs.mkdtempSync(path.join(os.tmpdir(),'cocos-ev2-'));
const features=fs.existsSync(path.join(root,'cocos-shared/engine-features/CallableRegistry.ts'))?path.join(root,'cocos-shared/engine-features'):path.join(root,'engine-features');
for(const file of ['SerializableEvent.ts','CallableRegistry.ts'])fs.copyFileSync(path.join(features,file),path.join(tmp,file));
const tsc=process.env.COCOS_EVENT_TSC||path.join(root,'tools/semantic-index/node_modules/typescript/bin/tsc');
const compile=spawnSync(process.execPath,[tsc,'--strict','--target','ES2015','--module','commonjs','--declaration','--experimentalDecorators','SerializableEvent.ts','CallableRegistry.ts'],{cwd:tmp,encoding:'utf8'});
assert.equal(compile.status,0,compile.stdout+compile.stderr);
const {SerializableEvent,validateEventDocument}=require(path.join(tmp,'SerializableEvent.js'));
const {CallableRegistry}=require(path.join(tmp,'CallableRegistry.js'));
test.after(()=>fs.rmSync(tmp,{recursive:true,force:true}));
const m=(id,type='number')=>({id,declaringTypeId:'Game.Actor',signatureId:'sig-'+id,parameters:[{id:'p',type}]});
const doc=(method,kind='component',id='scene/one',arg={parameterId:'p',source:'event',eventParameterId:'x'})=>({declaration:{version:1,eventId:'damage',parameters:[{id:'x',type:'number'}]},bindings:[{listenerId:'one',enabled:true,target:{kind,id},method,arguments:[arg]}]});
class Actor{constructor(){this.total=0;} Add(n){this.total+=n;}}
class Other{}
const method=m('add');
const definition={method,kind:'component',aliases:['old-add'],matches:v=>v instanceof Actor,invoke:(target,args)=>Actor.prototype.Add.call(target,args[0])};
test('EV2 exact scoped component/derived target, cache, disable, unregister and replacement never invoke during configuration',()=>{
 const registry=new CallableRegistry([definition]),a=new Actor(),b=new Actor(),other=new Other(),notices=[],e=new SerializableEvent(n=>notices.push(n));
 let live=true;
 const sub=registry.attachTarget({kind:'component',id:'scene/one',value:a,isLive:()=>live});
 registry.attachTarget({kind:'component',id:'scene/two',value:b,isLive:()=>true});
 registry.attachTarget({kind:'component',id:'scene/other',value:other,isLive:()=>true});
 registry.configureEvent(e,doc(method));assert.equal(a.total,0);
 assert.equal(registry.resolve({kind:'component',id:'scene/one'},method),registry.resolve({kind:'component',id:'scene/one'},method));
 assert.equal(registry.resolve({kind:'component',id:'scene/other'},method),undefined);
 assert.throws(()=>registry.attachTarget({kind:'component',id:'scene/one',value:b,isLive:()=>true}));
 assert.throws(()=>registry.attachTarget({kind:'component',id:'alias',value:a,isLive:()=>true}));
 e.invoke(3);assert.equal(a.total,3);assert.equal(b.total,0);
 live=false;e.invoke(4);assert.equal(a.total,3);assert.equal(notices.at(-1).kind,'unresolved');
 live=true;const captured=registry.resolve({kind:'component',id:'scene/one'},method);sub.dispose();assert.throws(()=>captured(10),/unavailable/);
 registry.attachTarget({kind:'component',id:'scene/one',value:new Actor(),isLive:()=>true});
 e.invoke(7);assert.equal(a.total,3);registry.dispose();e.invoke(2);assert.equal(notices.at(-1).kind,'unresolved');
});
test('EV2 signature/parameter/target scope validation and explicit aliases are repair only',()=>{
 const registry=new CallableRegistry([definition]);const e=new SerializableEvent();
 for(const alter of [x=>x.bindings[0].method.signatureId='wrong',x=>x.bindings[0].method.declaringTypeId='Wrong',x=>{x.bindings[0].method.id='old-add';},x=>x.bindings[0].target.kind='scriptable']){
  const d=doc(structuredClone(method));alter(d);assert.throws(()=>registry.configureEvent(e,d),/callable|signature|target/i);
 }
 assert.equal(registry.repairAlias('old-add').id,'add');assert.equal(registry.resolve({kind:'component',id:'1'},{...method,id:'old-add'}),undefined);
 assert.throws(()=>new CallableRegistry([definition,{...definition,method:m('old-add'),aliases:[]}]),/duplicate|alias/i);
 assert.throws(()=>new CallableRegistry([definition,{...definition,method:m('add')}]),/duplicate/i);
});
test('EV2 static and scriptable, explicit conversion and bounds, no implicit conversion',()=>{
 const text=m('text','string'),staticMethod={...m('static-text','string'),declaringTypeId:'Game.Sound'};
 const hits=[],registry=new CallableRegistry([{method:staticMethod,kind:'static',aliases:[],invoke:(_t,args)=>hits.push(args[0])},{method:text,kind:'scriptable',aliases:[],matches:t=>t instanceof Actor,invoke:(t,args)=>{t.total=args[0];}}],[{id:'Game.Format',from:'number',to:'string',convert:v=>'#'+v}]);
 const e=new SerializableEvent(),d=doc(staticMethod,'static','Game.Sound',{parameterId:'p',source:'converted',eventParameterId:'x',converterId:'Game.Format'});
 registry.configureEvent(e,d);assert.deepEqual(hits,[]);e.invoke(5);assert.deepEqual(hits,['#5']);
 const bad=doc(staticMethod,'static','Game.Sound');assert.throws(()=>validateEventDocument(bad),/mismatch/);
 const wrong=structuredClone(d);wrong.bindings[0].arguments[0].converterId='ev2:bool-to-string';assert.throws(()=>registry.configureEvent(e,wrong),/converter/i);e.invoke(6);assert.deepEqual(hits,['#5','#6']);
 const converted=structuredClone(d);converted.bindings[0].arguments[0].converterId='ev2:number-to-string';registry.configureEvent(e,converted);e.invoke(2);assert.equal(hits.at(-1),'2');
 const a=new Actor();registry.attachTarget({kind:'scriptable',id:'asset/one',value:a,isLive:()=>true});
 registry.configureEvent(e,doc(text,'scriptable','asset/one',{parameterId:'p',source:'constant',value:'fixed'}));e.invoke(1);assert.equal(a.total,'fixed');
});
test('EV2 converter failure isolates listener, does not mutate established document',()=>{
 let calls=0,notices=[];const def={method:m('text','string'),kind:'component',aliases:[],matches:t=>t instanceof Actor,invoke:()=>calls++};
 const registry=new CallableRegistry([def],[{id:'bad',from:'number',to:'string',convert:()=>Infinity}]);registry.attachTarget({kind:'component',id:'scene/one',value:new Actor(),isLive:()=>true});
 const e=new SerializableEvent(n=>notices.push(n));registry.configureEvent(e,doc(def.method,'component','scene/one',{parameterId:'p',source:'converted',eventParameterId:'x',converterId:'bad'}));e.subscribe(()=>calls++);e.invoke(2);assert.equal(calls,1);assert.equal(notices[0].kind,'listener-failed');
 assert.throws(()=>new CallableRegistry([def],[{id:'ev2:number-to-string',from:'number',to:'string',convert:()=>''}]),/duplicate/i);
});
