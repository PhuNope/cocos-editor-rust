'use strict';
// Generates a checked real callable fixture for the native Cocos Chromium
// oracle. The player bundle imports native cc; no TypeScript/Node in player.
const fs=require('node:fs'),os=require('node:os'),path=require('node:path');
const ts=require('typescript'),esbuild=require('esbuild');
const {analyzeCallables,bundleCallableFixture}=require('./callable-index.cjs');
async function main(){
 const destination=process.argv[2]&&fs.realpathSync(process.argv[2]);
 if(!destination||!fs.statSync(destination).isDirectory())throw Error('Usage: ev2-native-fixture.cjs <existing-fixture-directory>');
 const root=fs.mkdtempSync(path.join(os.tmpdir(),'ev2-native-'));
 try{
  const write=(p,s)=>{p=path.join(root,p);fs.mkdirSync(path.dirname(p),{recursive:true});fs.writeFileSync(p,s);return p;};
  write('cc-features.d.ts',fs.readFileSync(path.join(__dirname,'../../cocos-shared/engine-features/cc-features.d.ts'),'utf8'));
  write('cc-native.d.ts',`declare module 'cc' {
     export class Component { enabled:boolean; }
     export class Asset {}
     export class Node { constructor(name?:string); addComponent<T extends Component>(ctor:new()=>T):T; destroy():boolean; }
     export function isValid(value:unknown): boolean;
     export namespace _decorator { function ccclass(id:string):ClassDecorator; }
  }`);
  const config=write('tsconfig.json',JSON.stringify({compilerOptions:{strict:true,skipLibCheck:true,experimentalDecorators:true,target:'ES2015',module:'esnext',moduleResolution:'node',types:[]},include:['assets/**/*.ts','*.d.ts']}));
  write('assets/game.ts',`import {Node,Component,ScriptableObject,_decorator,EventListener,EventConverter,SerializableEvent,isValid} from 'cc';
  const {ccclass}=_decorator;
  @ccclass('EV2.Actor') export class Actor extends Component {
    damage=new SerializableEvent<[amount:number,critical:boolean]>();
    total=0;
    public Add(n:number):void {this.total+=n;}
    @EventListener({id:'secret-v1',parameterIds:['damage'],aliases:['OldSecret']}) private Secret(n:number):void {this.total+=n*2;}
    @EventListener() protected set Amount(n:number){this.total=n;}
    @EventListener() public Return(n:number):number{return this.total+=n;}
    private Hidden():void {}
    public Query():number{return this.total;}
  }
  @ccclass('EV2.Child') export class Child extends Actor {}
  @ccclass('EV2.Service') export class Service {
    public static value='';
    public static Play(cue:string):void{this.value=cue;}
    @EventConverter({id:'EV2.Format'}) private static Format(n:number):string{return 'hit:'+n;}
  }
  @ccclass('EV2.Config') export class Config extends ScriptableObject { public value=''; public SetValue(value:string):void{this.value=value;} }
  export function createTargets(){
    const node=new Node('EV2 target');
    const a=node.addComponent(Child),b=node.addComponent(Actor),asset=new Config();
    return {node,a,b,asset,isLiveA:()=>isValid(a)&&a.enabled,isLiveB:()=>isValid(b)&&b.enabled};
  }
  export {SerializableEvent};
  `);
  const a=analyzeCallables(ts,config);
  const code=await bundleCallableFixture(esbuild,root,a,{externalCc:true,entrySource:`export {createCallableRegistry} from './event-callables'; export {Actor,Child,Config,Service,createTargets,SerializableEvent} from '../../assets/game';`});
  const files={'ev2-runtime.mjs':code,'ev2-catalog.json':JSON.stringify(a.catalog,null,2)+'\n'};
  for(const [name,body] of Object.entries(files))fs.writeFileSync(path.join(destination,name),body,{flag:'wx'});
  console.log('EV2 generated native fixture:',a.catalog.methods.length,'callables;',a.catalog.converters.length,'converter');
 }finally{fs.rmSync(root,{recursive:true,force:true});}
}
main().catch(e=>{console.error(e.stack);process.exitCode=1});
