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
  write('assets/events.ts',`import {Component,ScriptableObject,ISerializable,_decorator,SerializableEvent,SerializableMap,SerializeEvent,SerializeReference,SerializeRecord,SerializeMap,EventListener,EventConverter} from 'cc';
const {ccclass}=_decorator;
@ccclass('EV3.Receiver') export class Receiver extends Component {
 public sum=0; public flag=false; public text=""; public count=0; public Add(n:number):void{this.sum+=n;}
 public Flag(v:boolean):void{this.flag=v;this.count++;} public Text(v:string):void{this.text=v;this.count++;}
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
 }finally{fs.rmSync(root,{recursive:true,force:true});}
}
main().catch(e=>{console.error(e.stack);process.exitCode=1});
