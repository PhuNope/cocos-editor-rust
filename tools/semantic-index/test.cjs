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
    write('decorators.ts',`export function ccclass(id:string):ClassDecorator{return ()=>{}}; export function SerializeReference():PropertyDecorator{return ()=>{}}`);
    write('attack.ts','export interface IAttack { attack():void } export interface IAdvanced extends IAttack { extra():void }');
    write('other.ts','export interface IAttack { other():void }');
    write('game.ts',`import {ccclass as cc,SerializeReference as Ref} from './decorators'; import type {IAttack as Attack,IAdvanced} from './attack'; import type {IAttack as Other} from './other'; @cc('Base') abstract class Base implements IAdvanced { attack(){} extra(){} } @cc('Melee') class Melee extends Base {} @cc('Other') class OtherAttack implements Other { other(){} } @cc('Enemy') class Enemy { @Ref() strategy: Attack|null=null; @Ref() list:(Attack|null)[]=[]; }`);
    return {config:path.join(root,'tsconfig.json'),write};
}
test('semantic aliases, inheritance, distinct names, nullable array and persistent IDs',t=>{
    const f=fixture(t), a=analyze(ts,f.config), b=analyze(ts,f.config,a.ids);
    assert.deepEqual(a,b);
    const id=a.ids['attack.ts#IAttack'], other=a.ids['other.ts#IAttack'];
    assert.notEqual(id,other);
    const cls=name=>a.classes.find(c=>c.classId===name);
    assert.equal(cls('Base').abstract,true);
    assert.deepEqual(cls('Melee').interfaces,[id,a.ids['attack.ts#IAdvanced']].sort());
    assert.deepEqual(cls('Other').interfaces,[other]);
    assert.deepEqual(cls('Enemy').fields,[{name:'list',schema:{kind:'array',nullable:false,element:{kind:'managed-reference',nullable:true,interfaceId:id}}},{name:'strategy',schema:{kind:'managed-reference',nullable:true,interfaceId:id}}]);
});
test('duplicate class IDs and invalid persistent IDs fail',t=>{
    const f=fixture(t);
    assert.throws(()=>analyze(ts,f.config,{'a':'bad'}),/Invalid or duplicate/);
    f.write('duplicate.ts',`import {ccclass} from './decorators'; @ccclass('Melee') class Duplicate {}`);
    assert.throws(()=>analyze(ts,f.config),/Duplicate ccclass ID/);
});
test('ambiguous field fails rather than guessing',t=>{
    const f=fixture(t);
    f.write('ambiguous.ts',`import {ccclass,SerializeReference} from './decorators'; import type {IAttack} from './attack'; import type {IAttack as Other} from './other'; @ccclass('Ambiguous') class Ambiguous { @SerializeReference() field: IAttack|Other|null=null; }`);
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
