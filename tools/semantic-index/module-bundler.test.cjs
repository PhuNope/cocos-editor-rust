'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const vm = require('node:vm');
const ts = require('typescript');
const esbuild = require('esbuild');
const { bundleWeb, bundleCheckedWeb, bundlePreparedWeb, bundleGeneratedWeb, bundleAnalyzedWeb, createAnalyzedWebCache } = require('./module-bundler.cjs');

function fixture(t, files) {
    const root = fs.mkdtempSync(path.join(os.tmpdir(), 'cocos-bundle-'));
    t.after(() => fs.rmSync(root, { recursive: true, force: true }));
    for (const [name, source] of Object.entries(files)) {
        const file = path.join(root, name);
        fs.mkdirSync(path.dirname(file), { recursive: true });
        fs.writeFileSync(file, source);
    }
    return root;
}

// Trusted fixtures only. Node's VM supplies ESM semantics without exposing
// process, Buffer or Node require. This is not a security sandbox or browser.
async function execute(code) {
    const context = vm.createContext({});
    const module = new vm.SourceTextModule(code, { context });
    await module.link(spec => { throw Error('Unexpected runtime import: ' + spec); });
    await module.evaluate({ timeout: 5000 });
    return module.namespace;
}

test('bundles and executes TS, ESM, CommonJS, JSON, aliases, cycles and dynamic import', async t => {
    const root = fixture(t, {
        'assets/main.ts': [
            'import dual from "dual";',
            'import value from "./cycle-a.cjs";',
            'import data from "./data.json";',
            'import { token as first } from "./shared";',
            'import { token as second } from "db://assets/shared.ts";',
            'const cjs = require("dual");',
            'export const identity = first === second;',
            'export const result: number = dual + cjs + value.total + data.n;',
            'export const lazy = import("./lazy.mts").then(m => m.n);',
        ].join('\n'),
        'assets/shared.ts': 'export const token = {};',
        'assets/cycle-a.cjs': 'exports.n = 3; const b = require("./cycle-b.cjs"); exports.total = b.n;',
        'assets/cycle-b.cjs': 'const a = require("./cycle-a.cjs"); exports.n = a.n + 1;',
        'assets/data.json': '{"n":5}',
        'assets/lazy.mts': 'export const n: number = 8;',
        'node_modules/dual/package.json': JSON.stringify({ name:'dual', exports:{browser:{import:'./web.mjs',require:'./web.cjs'},default:'./node.js'} }),
        'node_modules/dual/web.mjs': 'export default 10;',
        'node_modules/dual/web.cjs': 'module.exports = 20;',
        'node_modules/dual/node.js': 'require("node:fs");',
    });
    const bundle = await bundleWeb(ts, esbuild, root, 'assets/main.ts');
    const ns = await execute(bundle.code);
    assert.equal(ns.result, 39);
    assert.equal(ns.identity, true);
    assert.equal(await ns.lazy, 8);
    assert.deepEqual(bundle.graph.cycles, [['assets/cycle-a.cjs','assets/cycle-b.cjs']]);
    assert.deepEqual(bundle.externalImports, []);
    const map = JSON.parse(bundle.sourceMap);
    assert.equal(map.version, 3);
    assert.ok(map.sources.some(s => s.includes('assets/main.ts')));
    assert.ok(map.sourcesContent.some(s => s.includes('export const result')));
    assert.ok(bundle.code.includes('sourceMappingURL=bundle.mjs.map'));
    assert.ok(!fs.existsSync(path.join(root,'bundle.mjs')));
    assert.ok(!fs.existsSync(path.join(root,'bundle.mjs.map')));
});

test('preserves legacy decorator execution and leaves cc as an explicit ESM external', async t => {
    const root = fixture(t, {
        'assets/main.ts': 'import { marker } from "cc"; export const count = marker;',
        'assets/decorated.ts': 'function tag(c: any) { c.mark = 7; } @tag class Demo {} export const count = (Demo as any).mark;',
    });
    const external = await bundleWeb(ts,esbuild,root,'assets/main.ts');
    assert.deepEqual(external.externalImports,['cc']);
    const decorated = await bundleWeb(ts,esbuild,root,'assets/decorated.ts');
    assert.equal((await execute(decorated.code)).count,7);
    fs.writeFileSync(path.join(root,'assets/main.ts'),'const cc = require("cc"); export const count = cc.marker;');
    await assert.rejects(bundleWeb(ts,esbuild,root,'assets/main.ts'),/require\("cc"\) is unsupported/);
});

test('rejects policy violations before bundling and fails on unvalidated resolver requests', async t => {
    const root = fixture(t, {'assets/main.ts':'import "node:fs";'});
    await assert.rejects(bundleWeb(ts,esbuild,root,'assets/main.ts'), /Node builtin/);
    fs.writeFileSync(path.join(root,'assets/main.ts'),'export const n = 1;');
    // A deliberately misbehaving adapter exercises the no-fallback contract.
    const fake = { version: esbuild.version, async build(options) {
        let resolve;
        options.plugins[0].setup({ onResolve(_, fn) { resolve = fn; }, onLoad() {} });
        resolve({ namespace:'cocos-project', importer:'assets/main.ts', kind:'import-statement', path:'unknown', with:{} });
    } };
    await assert.rejects(bundleWeb(ts,fake,root,'assets/main.ts'), /unvalidated edge/);
});

test('bundler uses captured graph sources even if files change before onLoad', async t => {
    const root = fixture(t, {'assets/main.ts':'export const n = 1;'});
    const adapter = { version:esbuild.version, async build(options) {
        fs.writeFileSync(path.join(root,'assets/main.ts'),'export const n = 2;');
        return esbuild.build(options);
    } };
    const bundle = await bundleWeb(ts,adapter,root,'assets/main.ts');
    assert.equal((await execute(bundle.code)).n,1);
});

test('checked bundle typechecks the graph and explicit cc declarations before esbuild', async t => {
    const root = fixture(t, {
        'assets/main.ts': 'import { marker } from "cc"; import { n } from "db://assets/value.ts"; import amount from "dual"; export const result: number = marker + n + amount;',
        'assets/value.ts': 'export const n = 2;',
        'types/cc.d.ts': 'declare module "cc" { export const marker: number; }',
        'node_modules/dual/package.json': JSON.stringify({name:'dual', exports:{types:'./index.d.ts',browser:'./web.mjs',default:'./node.js'}}),
        'node_modules/dual/index.d.ts': 'declare const amount: number; export default amount;',
        'node_modules/dual/web.mjs': 'export default 5;',
        'node_modules/dual/node.js': 'require("node:fs");',
    });
    const options = { declarations:['types/cc.d.ts'] };
    const bundle = await bundleCheckedWeb(ts,esbuild,root,'assets/main.ts',options);
    assert.equal(bundle.typecheck.profile,'web-strict-v1');
    assert.equal(bundle.typecheck.checkedFiles,2);
    assert.deepEqual(bundle.externalImports,['cc']);
    const context = vm.createContext({});
    const module = new vm.SourceTextModule(bundle.code,{context});
    await module.link(spec => {
        assert.equal(spec,'cc');
        return new vm.SyntheticModule(['marker'],function(){this.setExport('marker',3);},{context});
    });
    await module.evaluate({timeout:5000});
    assert.equal(module.namespace.result,10);

    fs.writeFileSync(path.join(root,'assets/value.ts'),'export const n = "invalid";');
    const neverBuild = { version: esbuild.version, async build(){ assert.fail('esbuild must not run on type errors'); } };
    await assert.rejects(bundleCheckedWeb(ts,neverBuild,root,'assets/main.ts',options),/Web typecheck failed:.*TS2322/s);
    await assert.rejects(bundleCheckedWeb(ts,neverBuild,root,'assets/main.ts',{declarations:['assets/main.ts']}),/Expected declaration file/);
});

test('checked bundle rejects missing types, does not inject host Node types and preserves unchecked API', async t => {
    const root = fixture(t, {'assets/main.ts':'import { marker } from "cc"; export const n: number = marker;'});
    await assert.rejects(bundleCheckedWeb(ts,esbuild,root,'assets/main.ts'),/Web typecheck failed:.*TS2307/s);
    assert.equal((await bundleWeb(ts,esbuild,root,'assets/main.ts')).typecheck,undefined);
    fs.writeFileSync(path.join(root,'assets/main.ts'),'export const n: NodeJS.Timeout | null = null;');
    await assert.rejects(bundleCheckedWeb(ts,esbuild,root,'assets/main.ts'),/Web typecheck failed:.*TS2503/s);
});

test('typecheck consumes captured sources rather than changed runtime files', async t => {
    const { checkWebTypes } = require('./module-typecheck.cjs');
    const { buildPortableModuleGraph } = require('./module-capabilities.cjs');
    const root = fixture(t, {'assets/main.ts':'export const n: number = 1;'});
    const sources = new Map();
    const graph = buildPortableModuleGraph(ts,root,'web',['assets/main.ts'],ts.sys,{
        inspectModule({id,source}) { sources.set(id,source); },
    });
    fs.writeFileSync(path.join(root,'assets/main.ts'),'export const n: number = "changed";');
    assert.equal(checkWebTypes(ts,root,graph,sources).checkedFiles,1);
});

test('prepared bundle executes selected debug and release branches without editor-only imports', async t => {
    const main = '// #if EDITOR\nimport "node:fs";\nimport "./Editor/tool";\n// #else\nimport { n } from "./value";\n// #endif\nexport const result: number = n;';
    const root = fixture(t, {
        'assets/main.ts': main,
        'assets/value.ts': '// #if DEBUG\nexport const n = 7;\n// #else\nexport const n = 9;\n// #endif',
        'assets/Editor/tool.ts': 'process.exit(1);',
    });
    for (const [defines, expected] of [[['DEBUG','EDITOR'],7],[[],9]]) {
        const result = await bundlePreparedWeb(ts,esbuild,root,'assets/main.ts',{defines});
        assert.equal((await execute(result.code)).result,expected);
        assert.equal(result.typecheck.checkedFiles,2);
        assert.equal(result.preparation.profile,'web-conditional-v1');
        assert.equal(result.preparation.preparedFiles,2);
        assert.ok(!result.preparation.defines.includes('EDITOR'));
        assert.deepEqual(result.graph.modules.map(m=>m.id),['assets/main.ts','assets/value.ts']);
        assert.doesNotMatch(result.code,/node:fs|Editor\/tool/);
        assert.doesNotMatch(result.sourceMap,/node:fs|Editor\/tool/);
    }
    assert.equal(fs.readFileSync(path.join(root,'assets/main.ts'),'utf8'),main);
    await assert.rejects(bundleCheckedWeb(ts,esbuild,root,'assets/main.ts'),/Node builtin/);
    fs.writeFileSync(path.join(root,'assets/main.ts'),'// #if WEB\nexport const n = 1;');
    await assert.rejects(bundlePreparedWeb(ts,esbuild,root,'assets/main.ts'),/Unclosed #if/);
});

test('generated Web bundle initializes registry before lowered class and interface queries execute', async t => {
    const A = 'if_11111111-1111-4111-8111-111111111111';
    const source = [
        "import { Component, Node } from 'cc';",
        '// #if EDITOR', "import 'node:fs';", '// #endif',
        'export interface IAttack { attack(): void; }',
        'export class Enemy extends Component implements IAttack { attack(){} }',
        'const node = new Node();',
        'node.getComponent<Enemy>();',
        'node.getComponent<IAttack>();',
    ].join('\n');
    const root = fixture(t, {
        'assets/enemy.ts': source,
        'types/cc.d.ts': `declare module 'cc' {
            export class Component { node: Node; }
            export class Node { getComponent<T>(ctor: new () => T): T | null; getComponent<T>(): T | null; }
            export function getComponentByInterface<T>(node: Node, id: string): T | null;
            export function registerInterfaces(map: Record<string,string[]>): void;
            export interface ManagedClassBinding { classId: string; }
            export type ManagedFields = Record<string, unknown>;
            export interface ExternalReferenceOptions { scope: string; }
            export class ManagedGraphCodec { constructor(bindings: readonly ManagedClassBinding[], external?: ExternalReferenceOptions); }
        }`,
    });
    const index = {version:3,bindingReady:true,warnings:[],ids:{'assets/enemy.ts#IAttack':A},
        interfaces:[{key:'assets/enemy.ts#IAttack',id:A}],
        classes:[{classId:'Enemy',name:'Enemy',category:'component',file:'assets/enemy.ts',abstract:false,managedEligible:false,interfaces:[A],baseClassIds:[],fields:[]}]};
    const result = await bundleGeneratedWeb(ts,esbuild,root,index,{declarations:['types/cc.d.ts']});
    assert.deepEqual(result.lowering,{classQueries:1,interfaceQueries:1,requiredInterfaceIds:[A]});
    assert.equal(result.typecheck.checkedFiles,4);
    assert.deepEqual(result.externalImports,['cc']);
    assert.ok(!fs.existsSync(path.join(root,'temp')));
    assert.equal(fs.readFileSync(path.join(root,'assets/enemy.ts'),'utf8'),source);
    assert.doesNotMatch(result.code,/node:fs/);
    const events=[], context=vm.createContext({});
    let registered;
    const cc = {
        Component: class Component {},
        Node: class Node { getComponent(ctor){assert.equal(typeof ctor,'function');assert.equal(ctor.name,'Enemy');events.push('class');return null;} },
        registerInterfaces(map){registered=map;events.push('register');},
        getComponentByInterface(node,id){assert.equal(id,A);assert.equal(registered[id][0],'Enemy');events.push('interface');return null;},
        ManagedGraphCodec: class ManagedGraphCodec {constructor(bindings){assert.equal(bindings.length,0);events.push('codec');}},
    };
    const module = new vm.SourceTextModule(result.code,{context});
    await module.link(spec=>{
        assert.equal(spec,'cc');
        return new vm.SyntheticModule(Object.keys(cc),function(){for(const [name,value] of Object.entries(cc))this.setExport(name,value);},{context});
    });
    await module.evaluate({timeout:5000});
    assert.deepEqual(events,[]);
    const ready=await module.namespace.initializeGeneratedRuntime();
    assert.deepEqual(events,['register','class','interface','codec']);
    assert.ok(ready.hostSchemas.has('Enemy'));
    assert.ok(ready.createCodec() instanceof cc.ManagedGraphCodec);
});

test('analyzed bundle generates target metadata, loads explicit entry and detects edits during bundling', async t => {
    const root=fixture(t,{
        'assets/main.ts': "import {mark} from 'cc'; mark(); export interface IMarker {}",
        'types/cc.d.ts': "declare module 'cc' { export function mark():void; export function registerInterfaces(map:Record<string,string[]>):void; export type ManagedFields=Record<string,unknown>; export interface ManagedClassBinding { classId:string; } export interface ExternalReferenceOptions { scope:string; } export class ManagedGraphCodec { constructor(bindings:readonly ManagedClassBinding[], external?:ExternalReferenceOptions); } }",
    });
    const options={declarations:['types/cc.d.ts']};
    const first=await bundleAnalyzedWeb(ts,esbuild,root,['assets/main.ts'],{},options);
    const second=await bundleAnalyzedWeb(ts,esbuild,root,['assets/main.ts'],first.index.ids,options);
    assert.deepEqual(first.index,second.index);
    assert.equal(first.toolchain.profile,'web-generated-v1');
    assert.equal(first.index.eventArtifacts,undefined,'EV6 no event roots: generated registry omitted');
    assert.ok(!JSON.parse(first.sourceMap).sources.some(s=>s.includes('event-callables')),'EV6 no generated event module in ordinary bundle');
    assert.equal(first.fingerprint,second.fingerprint);
    assert.match(first.fingerprint,/^[0-9a-f]{64}$/);
    const context=vm.createContext({}),events=[];
    const cc={mark(){events.push('entry');},registerInterfaces(){events.push('register');},ManagedGraphCodec:class {constructor(){events.push('codec');}}};
    const module=new vm.SourceTextModule(second.code,{context});
    await module.link(spec=>{
        assert.equal(spec,'cc');
        return new vm.SyntheticModule(Object.keys(cc),function(){for(const [name,value] of Object.entries(cc))this.setExport(name,value);},{context});
    });
    await module.evaluate({timeout:5000});
    assert.deepEqual(events,[]);
    await module.namespace.initializeGeneratedRuntime();
    assert.deepEqual(events,['register','entry','codec']);
    assert.ok(!fs.existsSync(path.join(root,'temp')));
    const changing={version:esbuild.version,async build(opts){
        fs.appendFileSync(path.join(root,'assets/main.ts'),'\n// changed during compilation');
        return esbuild.build(opts);
    }};
    await assert.rejects(bundleAnalyzedWeb(ts,changing,root,['assets/main.ts'],first.index.ids,options),/inputs changed/);
});

test('analyzed Web cache replays real input observations and avoids recompiling unchanged bundles',async t=>{
    const root=fixture(t,{
        'assets/main.ts': "import {mark} from 'cc'; mark(); export interface IMarker {}",
        'types/cc.d.ts': "declare module 'cc' { export function mark():void; export function registerInterfaces(map:Record<string,string[]>):void; export type ManagedFields=Record<string,unknown>; export interface ManagedClassBinding { classId:string; } export interface ExternalReferenceOptions { scope:string; } export class ManagedGraphCodec { constructor(bindings:readonly ManagedClassBinding[], external?:ExternalReferenceOptions); } }",
    });
    const entries=['assets/main.ts'],options={declarations:['types/cc.d.ts']};
    let calls=0;
    const counted={version:esbuild.version,async build(opts){++calls;return esbuild.build(opts);}};
    const cache=createAnalyzedWebCache(ts,counted,root);
    const first=await cache.build(entries,{},options),ids=structuredClone(first.index.ids);
    assert.equal(first.cache.status,'miss');
    assert.equal(first.toolchain,undefined,'injected test adapter cannot claim a staged production receipt');
    first.index.ids['bad']='changed by caller';
    const hit=await cache.build(entries,ids,options);
    assert.equal(hit.cache.status,'hit');assert.equal(calls,1);assert.equal(hit.code,first.code);
    assert.deepEqual(hit.index.ids,ids);
    fs.appendFileSync(path.join(root,'types/cc.d.ts'),'\n// declaration edited');
    const changed=await cache.build(entries,ids,options);
    assert.equal(changed.cache.status,'miss');assert.equal(calls,2);assert.notEqual(changed.fingerprint,hit.fingerprint);
    fs.writeFileSync(path.join(root,'package-lock.json'),'{"lockfileVersion":3}');
    const lockChanged=await cache.build(entries,ids,options);
    assert.equal(lockChanged.cache.status,'miss');assert.equal(calls,3);assert.notEqual(lockChanged.fingerprint,changed.fingerprint);
    const debug=await cache.build(entries,ids,{...options,defines:['DEBUG']});
    assert.equal(debug.cache.status,'miss');assert.equal(calls,4);assert.notEqual(debug.fingerprint,lockChanged.fingerprint);
    fs.appendFileSync(path.join(root,'assets/main.ts'),'\nconst invalid: number = "error";');
    await assert.rejects(cache.build(entries,ids,{...options,defines:['DEBUG']}),/Web typecheck failed/);
    assert.equal(calls,4);
    assert.ok(!fs.existsSync(path.join(root,'temp')));
});

test('staged Web CLI runs in a child process and preserves persistent IDs between builds',t=>{
    const {spawnSync}=require('node:child_process');
    const {createHash}=require('node:crypto');
    const os=require('node:os');
    const root=fixture(t,{
        'assets/main.ts': "import {mark} from 'cc'; mark(); export interface IMarker {}",
        'types/cc.d.ts': "declare module 'cc' { export function mark():void; export function registerInterfaces(map:Record<string,string[]>):void; export type ManagedFields=Record<string,unknown>; export interface ManagedClassBinding { classId:string; } export interface ExternalReferenceOptions { scope:string; } export class ManagedGraphCodec { constructor(bindings:readonly ManagedClassBinding[], external?:ExternalReferenceOptions); } }",
    });
    const base=fs.mkdtempSync(path.join(os.tmpdir(),'cocos-cli-stage-'));
    t.after(()=>fs.rmSync(base,{recursive:true,force:true}));
    const requestFile=path.join(base,'request.json');
    const request={version:1,target:'web',projectRoot:root,entries:['assets/main.ts'],previousIds:{},options:{declarations:['types/cc.d.ts']}};
    const run=(name)=>{
        const stage=path.join(base,name);fs.mkdirSync(stage);
        fs.writeFileSync(requestFile,JSON.stringify(request));
        const raw=fs.readFileSync(requestFile);
        const child=spawnSync(process.execPath,[path.join(__dirname,'build-stage.cjs'),requestFile,stage],{encoding:'utf8',timeout:60000});
        assert.deepEqual(fs.readFileSync(requestFile),raw);
        return {child,stage,raw};
    };
    const sha=data=>createHash('sha256').update(data).digest('hex');
    const first=run('first');assert.equal(first.child.status,0,first.child.stderr);
    const manifest=JSON.parse(fs.readFileSync(path.join(first.stage,'manifest.json'),'utf8'));
    assert.equal(manifest.requestSha256,sha(first.raw));assert.equal(manifest.artifacts.length,5);
    for(const item of manifest.artifacts){const bytes=fs.readFileSync(path.join(first.stage,item.name));assert.equal(bytes.length,item.bytes);assert.equal(sha(bytes),item.sha256);}
    request.previousIds=JSON.parse(fs.readFileSync(path.join(first.stage,'ids.json'),'utf8'));
    assert.match(request.previousIds['assets/main.ts#IMarker'],/^if_/);
    const second=run('second');assert.equal(second.child.status,0,second.child.stderr);
    assert.deepEqual(JSON.parse(fs.readFileSync(path.join(second.stage,'ids.json'),'utf8')),request.previousIds);
    assert.equal(JSON.parse(fs.readFileSync(path.join(second.stage,'manifest.json'),'utf8')).fingerprint,manifest.fingerprint);
    fs.appendFileSync(path.join(root,'assets/main.ts'),'\nconst invalid: number = "wrong";');
    const failed=run('failed');assert.notEqual(failed.child.status,0);assert.match(failed.child.stderr,/Web typecheck failed/);
    assert.deepEqual(fs.readdirSync(failed.stage),[]);
    assert.ok(!fs.existsSync(path.join(root,'temp')));
});

test('S7 compiled Web source map resolves authored TypeScript exception location', async t=>{
    const root=fixture(t,{
        'assets/boom.ts': ['export function boom(): never {','  const marker: string = "S7_ORIGINAL";','  throw new Error(marker);','}'].join('\n'),
    });
    const bundle=await bundleWeb(ts,esbuild,root,'assets/boom.ts');
    const map=JSON.parse(bundle.sourceMap);
    assert.ok(map.sources.some(x=>x.includes('assets/boom.ts')));
    fs.writeFileSync(path.join(root,'bundle.mjs'),bundle.code);
    fs.writeFileSync(path.join(root,'bundle.mjs.map'),bundle.sourceMap);
    fs.writeFileSync(path.join(root,'run.mjs'),"import {boom} from './bundle.mjs'; try { boom(); } catch (e) { console.log(e.stack); }");
    const result=require('node:child_process').spawnSync(process.execPath,['--enable-source-maps',path.join(root,'run.mjs')],{encoding:'utf8',timeout:10000});
    assert.equal(result.status,0,result.stderr);
    assert.match(result.stdout,/S7_ORIGINAL/);assert.match(result.stdout,/assets[/\\]boom\.ts:3:\d+/);
});
