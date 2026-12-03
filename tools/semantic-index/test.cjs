'use strict';
const test=require('node:test');
const assert=require('node:assert/strict');
const fs=require('node:fs');
const path=require('node:path');
const os=require('node:os');
const ts=require(process.env.TYPESCRIPT_MODULE||'typescript');
const {analyze}=require('./index.cjs');
function fixture(t){
    const root=fs.mkdtempSync(path.join(os.tmpdir(),'cocos-semantic-'));
    t.after(()=>fs.rmSync(root,{recursive:true,force:true}));
    const write=(name,content)=>fs.writeFileSync(path.join(root,name),content);
    write('tsconfig.json',JSON.stringify({compilerOptions:{strict:true,experimentalDecorators:true,target:'ES2020',module:'ESNext',moduleResolution:'Bundler',types:[]},include:['*.ts']}));
    write('cc.d.ts',`declare module 'cc' {
        export namespace _decorator { function ccclass(id:string):ClassDecorator; }
        export function ccclass(id:string):ClassDecorator;
        export function SerializeReference():PropertyDecorator;
        export function SerializeRecord():PropertyDecorator;
        export function SerializeMap():PropertyDecorator;
        export interface ISerializable {}
        export class SerializableMap<K,V> extends Map<K,V>{}
        export class Asset{} export class SpriteFrame extends Asset{} export class Prefab extends Asset{}
        export class Component{} export class Node{} export abstract class ScriptableObject{}
    }`);
    write('attack.ts','export interface IAttack { attack():void } export interface IAdvanced extends IAttack { extra():void }');
    write('other.ts','export interface IAttack { other():void }');
    write('game.ts',`import {ccclass as cc,SerializeReference as Ref,ISerializable} from 'cc'; import type {IAttack as Attack,IAdvanced} from './attack'; import type {IAttack as Other} from './other'; @cc('Base') abstract class Base implements IAdvanced, ISerializable { attack(){} extra(){} } @cc('Melee') class Melee extends Base {} @cc('Other') class OtherAttack implements Other, ISerializable { other(){} } @cc('Enemy') class Enemy { @Ref() strategy: Attack|null=null; @Ref() list:(Attack|null)[]=[]; }`);
    return {config:path.join(root,'tsconfig.json'),write};
}
test('semantic aliases, inheritance, distinct names, nullable array and persistent IDs',t=>{
    const f=fixture(t), a=analyze(ts,f.config), b=analyze(ts,f.config,a.ids);
    assert.deepEqual(a,b);
    const id=a.ids['attack.ts#IAttack'], other=a.ids['other.ts#IAttack'];
    assert.notEqual(id,other);
    const cls=name=>a.classes.find(c=>c.classId===name);
    assert.equal(cls('Base').abstract,true);
    assert.deepEqual(cls('Melee').baseClassIds,['Base']);
    assert.deepEqual(cls('Melee').interfaces,[id,a.ids['attack.ts#IAdvanced']].sort());
    assert.deepEqual(cls('Other').interfaces,[other]);
    assert.deepEqual(cls('Enemy').fields,[{name:'list',schema:{kind:'array',nullable:false,element:{kind:'managed-reference',nullable:true,interfaceId:id}}},{name:'strategy',schema:{kind:'managed-reference',nullable:true,interfaceId:id}}]);
});
test('duplicate class IDs and invalid persistent IDs fail',t=>{
    const f=fixture(t);
    assert.throws(()=>analyze(ts,f.config,{'a':'bad'}),/Invalid or duplicate/);
    f.write('duplicate.ts',`import {ccclass} from 'cc'; @ccclass('Melee') class Duplicate {}`);
    assert.throws(()=>analyze(ts,f.config),/Duplicate ccclass ID/);
});
test('ambiguous field fails rather than guessing',t=>{
    const f=fixture(t);
    f.write('ambiguous.ts',`import {ccclass,SerializeReference} from 'cc'; import type {IAttack} from './attack'; import type {IAttack as Other} from './other'; @ccclass('Ambiguous') class Ambiguous { @SerializeReference() field: IAttack|Other|null=null; }`);
    assert.throws(()=>analyze(ts,f.config),/Ambiguous SerializeReference/);
});
test('CLI persists IDs and leaves previous index on failed analysis',t=>{
    const f=fixture(t), root=path.dirname(f.config), out=path.join(root,'index.json'), ids=path.join(root,'ids.json');
    const {spawnSync}=require('node:child_process');
    const run=()=>spawnSync(process.execPath,[path.join(__dirname,'index.cjs'),f.config,out,ids,require.resolve(process.env.TYPESCRIPT_MODULE||'typescript')],{encoding:'utf8'});
    assert.equal(run().status,0);
    const before=fs.readFileSync(out,'utf8'), mapping=fs.readFileSync(ids,'utf8');
    assert.equal(run().status,0);
    assert.equal(fs.readFileSync(out,'utf8'),before);
    assert.equal(fs.readFileSync(ids,'utf8'),mapping);
    f.write('broken.ts','const x: string = 42;');
    assert.notEqual(run().status,0);
    assert.equal(fs.readFileSync(out,'utf8'),before);
    assert.equal(fs.readFileSync(ids,'utf8'),mapping);
});

test('recursive record, partial finite keys, map and abstract references',t=>{
    const f=fixture(t);
    f.write('collections.ts',`import {ccclass,SerializeReference,SerializeRecord,SerializeMap,SerializableMap,ISerializable} from 'cc'; import type {IAttack} from './attack';
        @ccclass('Config') class Config implements ISerializable { @SerializeReference() attack:IAttack|null=null; }
        @ccclass('CollectionOwner') class Owner {
            @SerializeReference() base:Base|null=null;
            @SerializeRecord() counters:Record<string,number>={};
            @SerializeRecord() nested:Partial<Record<'a'|'b',Record<string,(IAttack|null)[]>>>={};
            @SerializeMap() weights=new SerializableMap<IAttack,Record<string,boolean>>();
            @SerializeMap() objects=new SerializableMap<Config,Config[]>();
        }
        @ccclass('AbstractBase') abstract class Base implements ISerializable { abstract run():void; }
    `);
    const r=analyze(ts,f.config), fields=Object.fromEntries(r.classes.find(c=>c.classId==='CollectionOwner').fields.map(x=>[x.name,x.schema]));
    const ref={kind:'managed-reference',nullable:false,interfaceId:r.ids['attack.ts#IAttack']};
    assert.deepEqual(fields.base,{kind:'managed-reference',nullable:true,classId:'AbstractBase'});
    assert.deepEqual(fields.counters,{kind:'record',nullable:false,partial:false,key:{kind:'string'},value:{kind:'number',nullable:false}});
    assert.deepEqual(fields.nested,{kind:'record',nullable:false,partial:true,key:{kind:'literal-keys',values:['a','b']},value:{kind:'record',nullable:false,partial:false,key:{kind:'string'},value:{kind:'array',nullable:false,element:{...ref,nullable:true}}}});
    assert.deepEqual(fields.weights,{kind:'map',nullable:false,key:ref,value:{kind:'record',nullable:false,partial:false,key:{kind:'string'},value:{kind:'boolean',nullable:false}}});
    assert.deepEqual(fields.objects,{kind:'map',nullable:false,key:{kind:'managed-reference',nullable:false,classId:'Config'},value:{kind:'array',nullable:false,element:{kind:'object',nullable:false,classId:'Config'}}});
});
test('unsafe record key, nullable map key and external class reference are rejected',t=>{
    const f=fixture(t);
    const prefix=`import {ccclass,SerializeReference,SerializeRecord,SerializeMap,SerializableMap,Component} from 'cc';`;
    f.write('invalid.ts',prefix+`@ccclass('Invalid') class Invalid { @SerializeRecord() record:Partial<Record<'__proto__',number>>={}; }`);
    assert.throws(()=>analyze(ts,f.config),/Unsafe record key/);
    f.write('invalid.ts',prefix+`@ccclass('Invalid') class Invalid { @SerializeMap() map=new SerializableMap<string|null,number>(); }`);
    assert.throws(()=>analyze(ts,f.config),/Nullable collection key/);
    f.write('invalid.ts',prefix+`@ccclass('External') class External extends Component{} @ccclass('Invalid') class Invalid { @SerializeReference() ref:External|null=null; }`);
    assert.throws(()=>analyze(ts,f.config),/Unsupported serialization type/);
});

test('numeric enum keys, non-generic record aliases and unsupported undefined',t=>{
    const f=fixture(t);
    const prefix=`import {ccclass,SerializeRecord} from 'cc'; enum Kind { Fire=1, Ice=2 } type Counts=Record<Kind,number>;`;
    f.write('enum.ts',prefix+`@ccclass('EnumOwner') class Owner { @SerializeRecord() counts:Counts={1:2,2:3}; }`);
    const schema=analyze(ts,f.config).classes.find(c=>c.classId==='EnumOwner').fields[0].schema;
    assert.deepEqual(schema.key,{kind:'literal-keys',values:['1','2']});
    f.write('enum.ts',prefix+`@ccclass('EnumOwner') class Owner { @SerializeRecord() counts:Record<string,number|undefined>={}; }`);
    assert.throws(()=>analyze(ts,f.config),/Undefined serialization value/);
});


test('canonical cc symbols, aliases and serializable eligibility',t=>{
    const f=fixture(t);
    f.write('origin.ts',`import {_decorator, ISerializable as Serializable, SerializeReference as Ref} from 'cc';
        const {ccclass: register} = _decorator;
        function ccclass(id:string):ClassDecorator{return ()=>{}}
        function SerializeReference():PropertyDecorator{return ()=>{}}
        class Component{}
        @ccclass('Fake') class Fake{}
        @register('Local') class Local extends Component implements Serializable{}
        @register('Required') class Required implements Serializable{constructor(public x:number){}}
        @register('Private') class Private implements Serializable{private constructor(){}}
        @register('NoMarker') class NoMarker{}
        @register('Holder') class Holder{ @SerializeReference() ignored:any; @Ref() ref:Local|null=null; }
    `);
    const r=analyze(ts,f.config), cls=id=>r.classes.find(c=>c.classId===id);
    assert.equal(cls('Fake'),undefined);
    assert.equal(cls('Local').category,'plain');
    assert.equal(cls('Local').managedEligible,true);
    assert.equal(cls('Required').managedEligible,false);
    assert.equal(cls('Private').managedEligible,false);
    assert.equal(cls('NoMarker').managedEligible,false);
    assert.deepEqual(cls('Holder').fields,[{name:'ref',schema:{kind:'managed-reference',nullable:true,classId:'Local'}}]);
});
test('external keys and values use canonical category and class IDs',t=>{
    const f=fixture(t);
    f.write('external.ts',`import {ccclass,SerializeMap,SerializeRecord,SerializableMap,ScriptableObject,Component,Node,SpriteFrame} from 'cc';
        @ccclass('Item') class Item extends ScriptableObject{}
        @ccclass('Player') class Player extends Component{}
        @ccclass('Owner') class Owner extends Component{
            @SerializeMap() inventory=new SerializableMap<Item,number>();
            @SerializeMap() targets=new SerializableMap<Node,Player>();
            @SerializeRecord() sprites:Record<string,SpriteFrame|null>={};
        }
    `);
    const r=analyze(ts,f.config), fields=Object.fromEntries(r.classes.find(c=>c.classId==='Owner').fields.map(x=>[x.name,x.schema]));
    assert.deepEqual(fields.inventory.key,{kind:'external-reference',nullable:false,classId:'Item',referenceKind:'scriptable'});
    assert.deepEqual(fields.targets.key,{kind:'external-reference',nullable:false,classId:'cc.Node',referenceKind:'node'});
    assert.deepEqual(fields.targets.value,{kind:'external-reference',nullable:false,classId:'Player',referenceKind:'component'});
    assert.deepEqual(fields.sprites.value,{kind:'external-reference',nullable:true,classId:'cc.SpriteFrame',referenceKind:'asset'});
});
test('scriptable host scene refs, unmarked managed classes and fake Map reject',t=>{
    const f=fixture(t);
    const prefix=`import {ccclass,SerializeMap,SerializeReference,SerializableMap as RealMap,ScriptableObject,Node} from 'cc';`;
    f.write('bad.ts',prefix+`@ccclass('Owner') class Owner extends ScriptableObject{ @SerializeMap() targets=new RealMap<Node,number>(); }`);
    assert.throws(()=>analyze(ts,f.config),/ScriptableObject cannot reference scene/);
    f.write('bad.ts',prefix+`@ccclass('Plain') class Plain{} @ccclass('Owner') class Owner{ @SerializeReference() ref:Plain|null=null; }`);
    assert.throws(()=>analyze(ts,f.config),/Unsupported serialization type/);
    f.write('bad.ts',prefix+`class SerializableMap<K,V> extends Map<K,V>{} @ccclass('Owner') class Owner{ @SerializeMap() map=new SerializableMap<string,number>(); }`);
    assert.throws(()=>analyze(ts,f.config),/Generic reference types/);
});
