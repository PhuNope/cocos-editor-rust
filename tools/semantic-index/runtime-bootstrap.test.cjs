'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const vm = require('node:vm');
const ts = require('typescript');
const { generateRuntimeBootstrap } = require('./runtime-bootstrap.cjs');
const A = 'if_11111111-1111-4111-8111-111111111111';
function metadata() {
    return {version:3,bindingReady:true,warnings:[],ids:{'assets/a.ts#I':A},interfaces:[{key:'assets/a.ts#I',id:A}],classes:[
        {classId:'Z',category:'component',file:'assets/z.ts',interfaces:[A]},
        {classId:'A',category:'plain',file:'assets/a.ts',interfaces:[]},
        {classId:'B',category:'component',file:'assets/a.ts',interfaces:[]},
    ]};
}
function load(source, resolve) {
    const output = ts.transpileModule(source,{reportDiagnostics:true,compilerOptions:{target:ts.ScriptTarget.ES2020,module:ts.ModuleKind.CommonJS,strict:true}});
    assert.deepEqual(output.diagnostics.filter(d=>d.category===ts.DiagnosticCategory.Error),[]);
    const exports = {};
    vm.runInNewContext(output.outputText,{exports,require:resolve},{timeout:5000});
    return exports;
}
function setup(fail = false) {
    const generated = generateRuntimeBootstrap(metadata(),[A]);
    const events = [], bindings = [], hostSchemas = new Map();
    class ManagedGraphCodec { constructor(b,external) { assert.equal(b,bindings);this.external=external;events.push('codec'); } }
    const cc = {ManagedGraphCodec,installNativeManagedRuntime(b,s){assert.equal(b,bindings);assert.equal(s,hostSchemas);events.push('native-install');},registerInterfaces(map){assert.equal(map[A][0],'Z');events.push('register');}};
    const registry = load(generated.files[0].source,()=>cc);
    const runtime = load(generated.files[1].source,spec=>{
        if(spec==='cc') return cc;
        if(spec==='./interface-registry') return registry;
        events.push(spec);
        if(spec==='../../assets/a' && fail) throw Error('class load failed');
        if(spec==='./serialization-bindings') return {managedBindings:bindings,hostSchemas};
        return {};
    });
    return {runtime,events,hostSchemas};
}
test('deterministic files, deduplicated class modules and invalid paths',()=>{
    const index=metadata(), first=generateRuntimeBootstrap(index,[A]);
    assert.deepEqual(first.classModules,['assets/a.ts','assets/z.ts']);
    index.classes.reverse();assert.deepEqual(generateRuntimeBootstrap(index,[A]),first);
    for(const file of ['../x.ts','assets/editor/x.ts','assets/a.d.ts','assets/node_modules/x.ts','assets/x.js']) {
        const bad=metadata();bad.classes[1].file=file;assert.throws(()=>generateRuntimeBootstrap(bad),/Unsupported bootstrap class module/);
    }
});
test('registration precedes class evaluation and binding validation, concurrent callers share readiness',async()=>{
    const {runtime,events,hostSchemas}=setup();
    assert.deepEqual(events,[]);
    const a=runtime.initializeGeneratedRuntime(), b=runtime.initializeGeneratedRuntime();
    assert.equal(a,b);
    const ready=await a;assert.equal(await b,ready);
    assert.deepEqual(events,['register','../../assets/a','../../assets/z','./serialization-bindings','codec']);
    assert.equal(ready.hostSchemas,hostSchemas);
    const external={scope:'scene'};
    assert.equal(ready.createCodec(external).external,external);
    assert.notEqual(ready.createCodec(),ready.createCodec());
});
test('failure is sticky and prevents loading later modules or exposing a codec',async()=>{
    const {runtime,events}=setup(true);
    const a=runtime.initializeGeneratedRuntime();await assert.rejects(a,/class load failed/);
    assert.equal(runtime.initializeGeneratedRuntime(),a);
    await assert.rejects(runtime.initializeGeneratedRuntime(),/class load failed/);
    assert.deepEqual(events,['register','../../assets/a']);
});

test('S6 explicitly activates generated bindings once after readiness',async()=>{
    const {runtime,events}=setup();
    const first=runtime.initializeNativeManagedRuntime();assert.equal(first,runtime.initializeNativeManagedRuntime());
    await first;assert.equal(events.filter(e=>e==='native-install').length,1);
    assert.ok(events.indexOf('native-install')>events.indexOf('codec'));
});
