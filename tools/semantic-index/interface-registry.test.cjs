'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const ts = require('typescript');
const { generateInterfaceRegistry } = require('./interface-registry.cjs');
const A = 'if_11111111-1111-4111-8111-111111111111';
const B = 'if_22222222-2222-4222-8222-222222222222';
const C = 'if_33333333-3333-4333-8333-333333333333';
const D = 'if_44444444-4444-4444-8444-444444444444';
function fixture() {
    const ids = {'assets/a.ts#IAttack': A, 'assets/b.ts#IAttack': B, 'assets/c.ts#IUnused': C, 'assets/deleted.ts#IOld': D};
    return {version:3,bindingReady:true,warnings:[],ids,
        interfaces:Object.entries(ids).slice(0,3).map(([key,id])=>({key,id,name:key.split('#')[1]})),
        classes:[
            {classId:'ZAttack',category:'component',file:'assets/a.ts',abstract:false,interfaces:[A]},
            {classId:'BaseAttack',category:'component',file:'assets/base.ts',abstract:true,interfaces:[A]},
            {classId:'OtherAttack',category:'component',file:'assets/b.ts',abstract:false,interfaces:[B]},
            {classId:'PlainAttack',category:'plain',file:'assets/plain.ts',abstract:false,interfaces:[A,B]},
            {classId:'Unrelated',category:'component',file:'assets/other.ts',abstract:false,interfaces:[]},
        ]};
}
function execute(source, cc) {
    const result = ts.transpileModule(source,{reportDiagnostics:true,compilerOptions:{strict:true,target:ts.ScriptTarget.ES2020,module:ts.ModuleKind.CommonJS}});
    assert.deepEqual(result.diagnostics.filter(d=>d.category===ts.DiagnosticCategory.Error),[]);
    const exports = {};
    vm.runInNewContext(result.outputText,{exports,require(spec){assert.equal(spec,'cc');return cc;}},{timeout:5000});
    return exports;
}
test('registry maps active IDs to sorted component class IDs, retaining abstract classes and empty entries', () => {
    const index = fixture();
    const result = generateInterfaceRegistry(index,[A,B,C]);
    assert.deepEqual(result.implementations,{[A]:['BaseAttack','ZAttack'],[B]:['OtherAttack'],[C]:[]});
    assert.deepEqual(result.componentModules,['assets/a.ts','assets/b.ts','assets/base.ts']);
    assert.ok(!Object.hasOwn(result.implementations,D));
    index.interfaces.reverse(); index.classes.reverse();
    assert.deepEqual(generateInterfaceRegistry(index,[C,A]),result);
});
test('invalid metadata, missing active IDs and duplicate class references fail closed', () => {
    assert.throws(()=>generateInterfaceRegistry(fixture(),[D]),/not active/);
    for (const [change, error] of [
        [x=>x.bindingReady=false,/strict binding metadata/],
        [x=>x.ids['assets/duplicate.ts#I']=A,/duplicate persistent/],
        [x=>x.interfaces[0].id=B,/active interface metadata/],
        [x=>x.classes.push(x.classes[0]),/duplicate class/],
        [x=>x.classes[0].interfaces.push(A),/class interface reference/],
        [x=>x.classes[0].interfaces=[D],/class interface reference/],
        [x=>x.classes[0].file='../outside.ts',/component module path/],
    ]) {const index=fixture();change(index);assert.throws(()=>generateInterfaceRegistry(index),error);}
});
test('generated registration works with shared ComponentQuery runtime, including inheritance and inactive children', () => {
    class Node { constructor(active=true){this.components=[];this.children=[];this.activeInHierarchy=active;} }
    class Component { constructor(node){this.node=node;node.components.push(this);} }
    class Base extends Component {}
    class Derived extends Base {}
    class Other extends Component {}
    const names=new Map([[Base,'BaseAttack'],[Other,'OtherAttack']]);
    const cc={Node,Component,js:{getClassName:ctor=>names.get(ctor)||'',getSuper:ctor=>Object.getPrototypeOf(ctor)}};
    const runtimeSource=fs.readFileSync(path.resolve(__dirname,'../../cocos-shared/engine-features/ComponentQuery.ts'),'utf8');
    const runtime=execute(runtimeSource,cc);
    const generated=execute(generateInterfaceRegistry(fixture(),[A,B,C]).source,runtime);
    const node=new Node(), child=new Node(false); node.children.push(child);
    const derived=new Derived(node), other=new Other(child);
    assert.equal(runtime.getComponentByInterface(node,A),null); // explicit registration only
    generated.registerGeneratedInterfaces();
    assert.equal(runtime.getComponentByInterface(node,A),derived);
    assert.equal(runtime.getComponentByInterface(derived,A),derived);
    assert.equal(runtime.getComponentByInterface(node,B),null);
    assert.equal(runtime.getComponentInChildrenByInterface(node,B),null);
    assert.equal(runtime.getComponentInChildrenByInterface(node,B,true),other);
    assert.deepEqual(Array.from(runtime.getComponentsInChildrenByInterface(node,B,true)),[other]);
    assert.deepEqual(Array.from(runtime.getComponentsByInterface(node,C)),[]);
});
