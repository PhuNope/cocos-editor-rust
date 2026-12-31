'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const ts = require('typescript');
const { prepareGeneratedWeb } = require('./generated-pipeline.cjs');
const { GENERATED, createVirtualModuleSystem } = require('./virtual-modules.cjs');
const A = 'if_11111111-1111-4111-8111-111111111111';
const bindings = "import type { ManagedClassBinding, ManagedFields } from 'cc'; export const managedBindings: readonly ManagedClassBinding[] = []; export const hostSchemas: ReadonlyMap<string, ManagedFields> = new Map();";
const cc = `declare module 'cc' {
    export class Component { node: Node; }
    export class Node { getComponent<T>(ctor: new () => T): T | null; getComponent<T>(): T | null; }
    export function getComponentByInterface<T>(node: Node, id: string): T | null;
    export function registerInterfaces(map: Record<string,string[]>): void;
    export interface ManagedClassBinding { classId: string; }
    export type ManagedFields = Record<string, unknown>;
    export interface ExternalReferenceOptions { scope: string; }
    export class ManagedGraphCodec { constructor(bindings: readonly ManagedClassBinding[], external?: ExternalReferenceOptions); }
}`;
function fixture(t) {
    const root=fs.mkdtempSync(path.join(os.tmpdir(),'cocos-virtual-'));
    t.after(()=>fs.rmSync(root,{recursive:true,force:true}));
    const write=(id,source)=>{const file=path.join(root,id);fs.mkdirSync(path.dirname(file),{recursive:true});fs.writeFileSync(file,source);};
    write('types/cc.d.ts',cc);
    const source = `import { Node, Component } from 'cc';
// #if EDITOR
import 'node:fs';
// #endif
export interface IAttack { attack(): void; }
export class Enemy extends Component implements IAttack { attack(){} }
export function query(node: Node) { return [node.getComponent<Enemy>(), node.getComponent<IAttack>()]; }`;
    write('assets/enemy.ts',source);
    const index={version:3,bindingReady:true,warnings:[],ids:{'assets/enemy.ts#IAttack':A},interfaces:[{key:'assets/enemy.ts#IAttack',id:A}],classes:[{classId:'Enemy',category:'component',file:'assets/enemy.ts',interfaces:[A]}]};
    return {root,write,source,index};
}
test('virtual files resolve without disk writes and reject path collisions',t=>{
    const {root,write}=fixture(t);
    const generated=GENERATED.map(id=>({id,source:'export {};'}));
    const sys=createVirtualModuleSystem(root,generated,new Map([['assets/enemy.ts','export const n=1;']]),ts.sys);
    assert.equal(sys.readFile(path.join(root,GENERATED[0])),'export {};');
    assert.equal(sys.directoryExists(path.join(root,'temp/generated')),true);
    assert.equal(sys.fileExists(path.join(root,GENERATED[2])),true);
    assert.equal(sys.readFile(path.join(root,'assets/enemy.ts')),'export const n=1;');
    assert.ok(!fs.existsSync(path.join(root,'temp')));
    assert.throws(()=>createVirtualModuleSystem(root,generated,new Map([['../x.ts','']]),ts.sys),/Invalid virtual module/);
    write(GENERATED[0],'// user file');
    assert.throws(()=>createVirtualModuleSystem(root,generated,new Map(),ts.sys),/Generated path already exists/);
    assert.equal(fs.readFileSync(path.join(root,GENERATED[0]),'utf8'),'// user file');
});
test('prepares bootstrap graph, lowers both query types and rechecks generated sources',t=>{
    const {root,index,source}=fixture(t);
    const result=prepareGeneratedWeb(ts,root,index,bindings,{declarations:['types/cc.d.ts']});
    assert.equal(result.entry,GENERATED[2]);
    assert.deepEqual(result.graph.modules.map(m=>m.id),['assets/enemy.ts',...GENERATED].sort());
    assert.equal(result.typecheck.checkedFiles,4);
    assert.deepEqual(result.lowering,{classQueries:1,interfaceQueries:1,requiredInterfaceIds:[A]});
    const transformed=result.system.readFile(path.join(root,'assets/enemy.ts'));
    assert.match(transformed,/getComponent<Enemy>\(Enemy\)/);
    assert.ok(transformed.includes(A));assert.doesNotMatch(transformed,/node:fs/);
    assert.equal(fs.readFileSync(path.join(root,'assets/enemy.ts'),'utf8'),source);
    assert.ok(!fs.existsSync(path.join(root,'temp')));
});
test('rejects authored runtime imports of generated bootstrap and invalid generated types',t=>{
    const {root,index,write,source}=fixture(t);
    write('assets/enemy.ts',source+'\nimport "../temp/generated/runtime-bootstrap";');
    assert.throws(()=>prepareGeneratedWeb(ts,root,index,bindings,{declarations:['types/cc.d.ts']}),/Authored module may not import generated/);
    write('assets/enemy.ts',source);
    assert.throws(()=>prepareGeneratedWeb(ts,root,index,bindings+'\nconst n: number = "wrong";',{declarations:['types/cc.d.ts']}),/Web typecheck failed:.*TS2322/s);
});

test('canonical project alias still lowers authored class and interface queries',t=>{
    const {root,index}=fixture(t);
    const parent=fs.mkdtempSync(path.join(os.tmpdir(),'cocos-alias-'));
    const alias=path.join(parent,'project');
    t.after(()=>{if(fs.existsSync(alias)) fs.unlinkSync(alias);fs.rmSync(parent,{recursive:true,force:true});});
    fs.symlinkSync(root,alias,process.platform==='win32'?'junction':'dir');
    const result=prepareGeneratedWeb(ts,alias,index,bindings,{declarations:['types/cc.d.ts']});
    assert.deepEqual(result.lowering,{classQueries:1,interfaceQueries:1,requiredInterfaceIds:[A]});
    assert.match(result.sources.get('assets/enemy.ts'),/getComponent<Enemy>\(Enemy\)/);
    assert.ok(result.sources.get('assets/enemy.ts').includes(A));
});
test('EV3 native event schema cannot silently enter unintegrated Web production pipeline',t=>{
    const {root,index}=fixture(t);
    index.classes[0].fields=[{name:'events',schema:{kind:'array',element:{kind:'event',declaration:{version:1,eventId:'e',parameters:[]}}}}];
    assert.throws(()=>prepareGeneratedWeb(ts,root,index,bindings,{declarations:['types/cc.d.ts']}),/EV3 event graph requires native artifact bootstrap/);
    assert.ok(!fs.existsSync(path.join(root,'temp')));
});
