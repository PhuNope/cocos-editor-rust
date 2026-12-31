'use strict';
const test=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),os=require('node:os'),ts=require('typescript'),esbuild=require('esbuild');
const {analyzeCallables,stageCallables,bundleCallableFixture}=require('./callable-index.cjs');
const feature=path.resolve(__dirname,'../../cocos-shared/engine-features');
function fixture(t,source){
 const root=fs.mkdtempSync(path.join(os.tmpdir(),'ev2-compiler-'));t.after(()=>fs.rmSync(root,{recursive:true,force:true}));
 const dir=path.join(root,'node_modules/cc');fs.mkdirSync(dir,{recursive:true});fs.mkdirSync(path.join(root,'assets'));
 // Actual shared implementation, native types only replaced by test classes.
 for(const name of ['SerializableEvent.ts','CallableRegistry.ts'])fs.copyFileSync(path.join(feature,name),path.join(dir,name));
 fs.writeFileSync(path.join(dir,'index.ts'),"export * from './SerializableEvent'; export * from './CallableRegistry'; export class Component{} export class ScriptableObject{} export namespace _decorator { export function ccclass(_id:string):ClassDecorator{return ()=>{};} }");
 const config=path.join(root,'tsconfig.json');fs.writeFileSync(config,JSON.stringify({compilerOptions:{strict:true,experimentalDecorators:true,target:'ES2015',module:'commonjs',moduleResolution:'node',types:[]},include:['assets/**/*.ts']}));
 const file=path.join(root,'assets/game.ts');fs.writeFileSync(file,source);
 return {root,config,file};
}
const src=`import {Component,ScriptableObject,_decorator,EventListener as Expose,EventConverter,SerializableEvent} from 'cc';
const {ccclass}= _decorator;
@ccclass('Game.Actor') export class Actor extends Component {
 damage=new SerializableEvent<[amount:number,critical:boolean]>();
 total=0; public Add(n:number):void {this.total+=n;}
 @Expose({id:'stable',parameterIds:['value'],aliases:['OldName']}) private Secret(n:number):void {this.total+=n*2;}
 @Expose() protected set Amount(n:number){this.total=n;}
 @Expose() public Return(n:number):number{return this.total+=n;}
 @Expose({pure:true}) public Pure(n:number):number{return n;}
 public Query():number{return this.total;}
 public get Data():number{return this.total;}
 private Hidden():void {} public async Later():Promise<void>{}
 public Generic<T>(x:T):void {} public Rest(...n:number[]):void {}
 public Optional(n?:number):void {} public Narrow(n:1|2):void {}
 public onLoad():void {} public Over(n:number):void; public Over(n:string):void; public Over(n:number|string):void{}
}
@ccclass('Game.Derived') export class Derived extends Actor {}
@ccclass('Game.Sounds') export class Sounds { static value=''; public static Play(v:string):void{this.value=v;}
 @EventConverter({id:'Game.Format'}) private static Format(n:number):string {return '#'+n;}
}
@ccclass('Game.Data') export class Data extends ScriptableObject { value=''; public SetValue(s:string):void{this.value=s;} }
`;
const method=(catalog,name)=>catalog.methods.find(r=>r.name===name);
test('EV2 checked compiler public/explicit non-public/setter/static/inherited/side-effect metadata; stable IDs across source move and explicit rename',t=>{
 const f=fixture(t,src),a=analyzeCallables(ts,f.config);
 assert.deepEqual(a.catalog.methods.map(x=>x.name).sort(),['Add','Amount','Play','Return','Secret','SetValue']);
 assert.equal(method(a.catalog,'Secret').exposure,'explicit');assert.equal(method(a.catalog,'Amount').member,'setter');
 assert.equal(a.catalog.types.find(t=>t.id==='Game.Derived').baseIds[0],'Game.Actor');
 assert.equal(a.catalog.converters[0].id,'Game.Format');assert.equal(a.catalog.events.length,1);assert.deepEqual(a.catalog.events[0].parameterNames,['amount','critical']);assert.equal(method(a.catalog,'Secret').aliases.length,1);
 assert.equal(fs.readFileSync(f.file,'utf8'),src);
 fs.renameSync(f.file,path.join(f.root,'assets/moved.ts'));fs.writeFileSync(path.join(f.root,'assets/moved.ts'),src.replace('private Secret(n:number)','private Renamed(value:number)').replace('this.total+=n*2','this.total+=value*2'));
 const b=analyzeCallables(ts,f.config);assert.deepEqual(method(a.catalog,'Secret').method,method(b.catalog,'Renamed').method);
 assert.deepEqual(method(a.catalog,'Add').method,method(b.catalog,'Add').method);assert.notEqual(method(a.catalog,'Secret').file,method(b.catalog,'Renamed').file);
});
test('EV2 actual generated legal wrappers run in bundled code, never invoke during compiler enumeration',async t=>{
 const f=fixture(t,src),a=analyzeCallables(ts,f.config),code=await bundleCallableFixture(esbuild,f.root,a,{externalCc:false,entrySource:`import {createCallableRegistry} from './event-callables'; import {Actor,Derived,Sounds,Data} from '../../assets/game'; import {SerializableEvent} from 'cc'; export {Actor,Derived,Sounds,Data,SerializableEvent,createCallableRegistry};`});
 const file=path.join(f.root,'run.cjs');fs.writeFileSync(file,code);const {createCallableRegistry,Actor,Derived,Data,Sounds,SerializableEvent}=require(file);
 const registry=createCallableRegistry(),actor=new Derived(),other=new Actor(),data=new Data();
 registry.attachTarget({kind:'component',id:'a',value:actor,isLive:()=>true});registry.attachTarget({kind:'component',id:'b',value:other,isLive:()=>true});registry.attachTarget({kind:'scriptable',id:'so',value:data,isLive:()=>true});
 const m=name=>method(a.catalog,name).method, row=(name,kind,id,argument)=>({listenerId:name,enabled:true,target:{kind,id},method:m(name),arguments:[{parameterId:m(name).parameters[0].id,...argument}]});
 const document={declaration:{version:1,eventId:'ev',parameters:[{id:'n',type:'number'}]},bindings:[
 row('Add','component','a',{source:'event',eventParameterId:'n'}),row('Secret','component','a',{source:'event',eventParameterId:'n'}),
 row('Amount','component','b',{source:'constant',value:20}),row('Return','component','a',{source:'constant',value:2}),
 row('Play','static','Game.Sounds',{source:'converted',eventParameterId:'n',converterId:'Game.Format'}),
 row('SetValue','scriptable','so',{source:'constant',value:'ready'})]};
 const ev=new SerializableEvent();registry.configureEvent(ev,document);assert.equal(actor.total,0);assert.equal(data.value,'');assert.equal(Sounds.value,'');
 ev.invoke(4);assert.equal(actor.total,14);assert.equal(other.total,20);assert.equal(data.value,'ready');assert.equal(Sounds.value,'#4');
 assert.equal(registry.resolve({kind:'component',id:'a'},m('Add')),registry.resolve({kind:'component',id:'a'},m('Add')));
});
test('EV2 explicit invalid exposure fails closed, no forged decorator grants private access, aliases collisions rejected',t=>{
 const f=fixture(t,src);
 for(const [bad,pattern] of [
 [src.replace('public Generic<T>(x:T):void {}','@Expose() public Generic<T>(x:T):void {}'),/generic/i],
 [src.replace('public Rest(...n:number[]):void {}','@Expose() public Rest(...n:number[]):void {}'),/rest/i],
 [src.replace('public async Later():Promise<void>{}','@Expose() public async Later():Promise<void>{}'),/async/i],
 [src.replace('private Hidden():void {}','@Expose() private #Hidden():void {}'),/diagnostic|modifier|private/i],
 [src.replace('public onLoad():void {}','@Expose() public onLoad():void {}'),/lifecycle/i],
 [src.replace('@Expose() public Return','@Expose({aliases:["OldName"]}) public Return'),/alias/i],
 [src.replace('@Expose() public Return','@Expose({id:"stable"}) public Return'),/duplicate/i],
 [src.replace('@Expose() public Return','@Expose() @Expose() public Return'),/duplicate/i],
 [src.replace('private static Format(n:number):string','private static Format(n:number):Promise<string>').replace("return '#'+n;","return Promise.resolve('#'+n);"),/return/i],
 ]){fs.writeFileSync(f.file,bad);assert.throws(()=>analyzeCallables(ts,f.config),pattern);}
 fs.writeFileSync(f.file,src.replace('private Hidden():void {}','@Fake() private Hidden():void {}').replace("const {ccclass}= _decorator;","const {ccclass}= _decorator; const Fake=():MethodDecorator=>()=>{};"));
 assert.equal(method(analyzeCallables(ts,f.config).catalog,'Hidden'),undefined);
});
test('EV2 staged producer writes only exclusive external outputs and deterministic catalog',t=>{
 const f=fixture(t,src),stage=fs.mkdtempSync(path.join(os.tmpdir(),'ev2-stage-'));t.after(()=>fs.rmSync(stage,{recursive:true,force:true}));
 const a=stageCallables(ts,f.config,stage);assert.equal(a.catalog.version,1);
 assert.deepEqual(fs.readdirSync(stage).sort(),['callables.json','event-callables.ts.txt','manifest.json','overlays.json']);
 assert.throws(()=>stageCallables(ts,f.config,stage),/empty/i);
 assert.equal(fs.readFileSync(f.file,'utf8'),src);assert.equal(fs.existsSync(path.join(f.root,'temp/generated/event-callables.ts')),false);
 const bad=path.join(f.root,'stage');fs.mkdirSync(bad);assert.throws(()=>stageCallables(ts,f.config,bad),/outside/i);
});
