'use strict';
// Compile actual managed graph + generated callables from one checked fixture
// project. Rust consumes the exact semantic catalog to construct native tables.
const fs=require('node:fs'),os=require('node:os'),path=require('node:path'),ts=require('typescript'),esbuild=require('esbuild');
const {snapshot}=require('./snapshot.cjs'),{bundleCallableFixture}=require('./callable-index.cjs');
async function main(){
 const destination=process.argv[2]&&fs.realpathSync(process.argv[2]);
 if(!destination||!fs.statSync(destination).isDirectory())throw Error('Usage: ev3-native-fixture.cjs <existing-fixture-directory>');
 const root=fs.mkdtempSync(path.join(os.tmpdir(),'ev3-native-'));
 try {
  const write=(p,s)=>{p=path.join(root,p);fs.mkdirSync(path.dirname(p),{recursive:true});fs.writeFileSync(p,s);return p;};
  write('cc-features.d.ts',fs.readFileSync(path.join(__dirname,'../../cocos-shared/engine-features/cc-features.d.ts'),'utf8'));
  write('cc-native.d.ts',`declare module 'cc' {
      export class Component { enabled:boolean; }
      export class Asset {}
      export class Node {}
      export interface ISerializable {}
      export namespace _decorator { function ccclass(id:string):ClassDecorator; }
  }`);
  const config=write('tsconfig.json',JSON.stringify({compilerOptions:{strict:true,skipLibCheck:true,experimentalDecorators:true,target:'ES2015',module:'esnext',moduleResolution:'node',types:[]},include:['assets/**/*.ts','*.d.ts']}));
  write('assets/events.ts',`import {Component,ScriptableObject,_decorator,SerializableEvent,SerializableMap,SerializeEvent,SerializeReference,SerializeRecord,SerializeMap,EventListener,EventConverter} from 'cc';
import type {ISerializable} from 'cc';
const {ccclass}=_decorator;
@ccclass('EV3.Receiver') export class Receiver extends Component {
 public sum=0; public flag=false; public text=""; public count=0; public Add(n:number):void{this.sum+=n;}
 public Flag(v:boolean):void{this.flag=v;this.count++;} public Text(v:string):void{this.text=v;this.count++;} public Ping():void{this.count++;}
}
@ccclass('EV7.Owner') export class MigrationOwner extends Component {
 @SerializeEvent() public changed=new SerializableEvent<[text:string]>();
}
@ccclass('EV3.Service') export class Service {
 public static message=''; public static Show(value:string):void{this.message=value;}
 @EventConverter({id:'EV3.Format'}) public static Format(n:number):string{return 'value:'+n;}
}
@ccclass('EV3.State') export class State implements ISerializable {
 @SerializeEvent() public pulse=new SerializableEvent<[amount:number]>();
 @SerializeReference() public next:State|null=null;
}
@ccclass('EV3.Config') export class Config extends ScriptableObject {
 @SerializeEvent() public changed=new SerializableEvent<[amount:number]>();
 public total=0; public ready=false;
 public Add(n:number):void{this.total+=n;}
 public onAfterDeserialize():void{if(!this.changed.persistentDocument)throw Error('EV3 SO before hydration');this.ready=true;}
}
@ccclass('EV3.Host') export class Host extends Component {
 @SerializeEvent() public hit=new SerializableEvent<[amount:number]>();
 @SerializeReference() public first:State|null=null;
 @SerializeReference() public same:State|null=null;
 @SerializeRecord() public record:Record<string,SerializableEvent<[amount:number]>>={};
 @SerializeMap() public map=new SerializableMap<string,SerializableEvent<[amount:number]>>();
 public own=0;public after=0;public loaded=0;
 @EventListener({id:'own'}) private AddOwn(n:number):void{this.own+=n;}
 public onAfterDeserialize():void{
   if(!this.hit.persistentDocument||!this.first||this.first!==this.same||this.first.next!==this.first||!this.first.pulse.persistentDocument||!this.record.one.persistentDocument||!this.map.get('one')?.persistentDocument)throw Error('EV3 graph not linked');
   this.after++;
 }
 public onLoad():void{if(!this.after)throw Error('EV3 onLoad before hydration');this.loaded++;this.hit.invoke(2);}
}
`);
  const stage=path.join(root,'stage'),checkStage=path.join(root,'check-stage'),idFile=path.join(root,'settings/interface-ids.json');
  fs.mkdirSync(stage);fs.mkdirSync(checkStage);
  snapshot(config,idFile,stage,ts,require.resolve('typescript'));
  snapshot(config,idFile,checkStage,ts,require.resolve('typescript'),true);
  const fingerprint=fs.readFileSync(path.join(stage,'fingerprint.txt'),'utf8');
  if(fingerprint!==fs.readFileSync(path.join(checkStage,'fingerprint.txt'),'utf8'))throw Error('EV3 semantic snapshot fingerprint changed');
  const index=JSON.parse(fs.readFileSync(path.join(stage,'index.json'),'utf8')),a=index.eventArtifacts;
  const binding=fs.readFileSync(path.join(stage,'bindings.ts.txt'),'utf8');
  if(!a||!a.catalog.methods.length||!a.overlays.length)throw Error('EV3 staged generated artifacts missing');
  const code=await bundleCallableFixture(esbuild,root,a,{externalCc:true,extraModules:[['temp/generated/serialization-bindings.ts',binding]],entrySource:`export {createCallableRegistry} from './event-callables'; export {managedBindings,hostSchemas} from './serialization-bindings'; export {Host,Receiver,State,Config,Service} from '../../assets/events';`});
  fs.writeFileSync(path.join(destination,'ev3-semantic.json'),JSON.stringify(index,null,2)+'\n',{flag:'wx'});
  fs.writeFileSync(path.join(destination,'ev3-runtime.mjs'),code,{flag:'wx'});
  fs.writeFileSync(path.join(destination,'ev3-bindings.ts.txt'),binding,{flag:'wx'});
  fs.writeFileSync(path.join(destination,'ev3-fingerprint.txt'),fingerprint,{flag:'wx'});
  console.log('EV3 checked semantic classes '+index.classes.length+', callable methods '+a.catalog.methods.length);
  if(process.env.COCOS_REQUIRE_EV5==='1'){
   // Separate listener-only modules are not imported by the authored scene
   // module. Production discovery retains their registered callables while
   // utility-only candidate modules are never executed.
   write('assets/listener-only.ts',`import {_decorator,EventListener} from 'cc';
@_decorator.ccclass('EV5.ListenerOnly') export class ListenerOnly {
 public static total=0;
 @EventListener({id:'only'}) private static Run(n:number):void{this.total+=n;}
}`);
   write('assets/converter-only.ts',`import {_decorator,EventConverter} from 'cc';
@_decorator.ccclass('EV5.ConverterOnly') export class ConverterOnly {
 @EventConverter({id:'EV5.Format'}) public static Format(n:number):string{return 'ev5:'+n;}
}`);
   write('assets/unused.ts',"throw Error('EV5 unused utility must not execute'); export {};");
   const out=path.join(destination,'ev5-compiler');fs.mkdirSync(out);
   const request=path.join(destination,'ev5-request.json');
   const input={version:1,target:'web',projectRoot:root,entries:['assets/events.ts'],previousIds:index.ids,options:{
      declarations:['cc-features.d.ts','cc-native.d.ts'],defines:['BUILD','WEB'],nativeEvents:true,
      discovery:['assets/events.ts','assets/listener-only.ts','assets/converter-only.ts','assets/unused.ts']}};
   fs.writeFileSync(request,JSON.stringify(input));
   const {stageWebCompilation}=require('./build-stage.cjs'),{compileAnalyzedWeb}=require('./module-bundler.cjs');
   await stageWebCompilation(request,out,(r,e,p,o)=>compileAnalyzedWeb(ts,esbuild,r,e,p,o,ts.sys));
   const report=JSON.parse(fs.readFileSync(path.join(out,'report.json'),'utf8'));
   if(!report.optimized||!report.nativeEvents||report.graph.modules.some(m=>m.id==='assets/unused.ts'))throw Error('EV5 optimized graph did not retain correct roots');
   fs.cpSync(root,path.join(destination,'ev5-project'),{recursive:true,errorOnExist:true,force:false});
   const before=JSON.parse(fs.readFileSync(path.join(out,'index.json'),'utf8'));
   const old=before.eventArtifacts.catalog.methods.find(m=>m.method.declaringTypeId==='EV5.ListenerOnly').method;
   const oldFile=path.join(root,'assets/listener-only.ts'),newFile=path.join(root,'assets/listener-moved.ts');
   fs.writeFileSync(newFile,fs.readFileSync(oldFile,'utf8').replace('static Run(n:number)','static Renamed(n:number)'));
   fs.rmSync(oldFile);
   const movedOut=path.join(destination,'ev5-moved-compiler');fs.mkdirSync(movedOut);
   input.previousIds=before.ids;input.options.discovery=input.options.discovery.map(f=>f==='assets/listener-only.ts'?'assets/listener-moved.ts':f);
   const movedRequest=path.join(destination,'ev5-moved-request.json');fs.writeFileSync(movedRequest,JSON.stringify(input));
   await stageWebCompilation(movedRequest,movedOut,(r,e,p,o)=>compileAnalyzedWeb(ts,esbuild,r,e,p,o,ts.sys));
   const moved=JSON.parse(fs.readFileSync(path.join(movedOut,'index.json'),'utf8')).eventArtifacts.catalog.methods.find(m=>m.method.declaringTypeId==='EV5.ListenerOnly');
   if(JSON.stringify(moved.method)!==JSON.stringify(old)||moved.name!=='Renamed')throw Error('EV5 source move / explicit rename changed callable ABI');
   console.log('EV5 staged production bundle; roots '+report.entries.join(', '));
  }
 }finally{fs.rmSync(root,{recursive:true,force:true});}
}
main().catch(e=>{console.error(e.stack);process.exitCode=1});
