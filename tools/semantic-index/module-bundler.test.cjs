'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const vm = require('node:vm');
const ts = require('typescript');
const esbuild = require('esbuild');
const { bundleWeb } = require('./module-bundler.cjs');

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
