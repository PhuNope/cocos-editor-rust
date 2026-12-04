'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const ts = require('typescript');
const { validateWebSource, buildPortableModuleGraph } = require('./module-capabilities.cjs');
const { buildModuleGraph } = require('./module-graph.cjs');
const { createModuleResolver } = require('./module-resolver.cjs');
function fixture(t, files) {
    const root = fs.mkdtempSync(path.join(os.tmpdir(), 'cocos-capabilities-'));
    t.after(() => fs.rmSync(root, { recursive: true, force: true }));
    for (const [name, source] of Object.entries(files)) {
        const file = path.join(root, name);
        fs.mkdirSync(path.dirname(file), { recursive: true });
        fs.writeFileSync(file, source);
    }
    return root;
}
test('Web policy detects Node globals and unsupported global members', () => {
    for (const source of ['process.env.NODE_ENV', 'Buffer.from("x")', 'typeof global', '__dirname', '__filename', 'setImmediate(f)', 'const x = {Buffer}'])
        assert.throws(() => validateWebSource(ts,'bad.ts',source), /bad\.ts:1:\d+: WEB_NODE_GLOBAL/);
    for (const source of ['globalThis.process', 'window["Buffer"]', 'self.require("x")'])
        assert.throws(() => validateWebSource(ts,'bad.ts',source), /WEB_GLOBAL_MEMBER/);
    assert.doesNotThrow(() => validateWebSource(ts,'good.ts','type X = Buffer; const obj = {Buffer: 1, process: 2}; obj.Buffer; window.document; fetch("/"); new Uint8Array(1);'));
});
test('Web policy accepts static CommonJS but rejects unsupported loader forms', () => {
    assert.doesNotThrow(() => validateWebSource(ts,'good.cjs','const x = require("pkg"); module.exports = x; exports.foo = 1; module["exports"] = x;'));
    for (const source of ['const r = require;', 'require.resolve("pkg")', 'require?.("pkg")', 'module.require("pkg")', 'module["require"]("pkg")', 'const m = module;', 'eval("x")', 'new Function("x")', 'import.meta.resolve("pkg")'])
        assert.throws(() => validateWebSource(ts,'bad.ts',source), /WEB_DYNAMIC_LOADER/);
});
test('strict graph checks only reachable browser branch and reports dependency chain', t => {
    const root = fixture(t, {
        'assets/main.ts': 'import "dual";',
        'node_modules/dual/package.json': JSON.stringify({name:'dual',exports:{browser:'./web.js',default:'./node.js'}}),
        'node_modules/dual/web.js': 'export const n = 1;',
        'node_modules/dual/node.js': 'process.exit(1);',
        'assets/unused.ts': 'Buffer.from("x");',
    });
    const graph = buildPortableModuleGraph(ts, root, 'web', ['assets/main.ts']);
    assert.deepEqual(graph.modules.map(m=>m.id), ['assets/main.ts','node_modules/dual/web.js']);
    fs.writeFileSync(path.join(root,'node_modules/dual/web.js'),'export const n = process.pid;');
    assert.equal(buildModuleGraph(ts,root,'web',['assets/main.ts']).modules.length,2);
    assert.throws(()=>buildPortableModuleGraph(ts,root,'web',['assets/main.ts']), /web\.js:1:\d+: WEB_NODE_GLOBAL.*web: assets\/main\.ts -> node_modules\/dual\/web\.js/);
});
test('strict graph rejects editor-only folders and explicit native addons', t => {
    const root = fixture(t, {'assets/main.ts':'import "./Editor/tool";', 'assets/Editor/tool.ts':'', 'assets/private/.editor-only':'', 'assets/private/tool.ts':'', 'assets/native.node':''});
    for (const spec of ['./Editor/tool', './private/tool']) {
        fs.writeFileSync(path.join(root,'assets/main.ts'), `import "${spec}";`);
        assert.throws(()=>buildPortableModuleGraph(ts,root,'web',['assets/main.ts']),/WEB_EDITOR_ONLY/);
    }
    fs.writeFileSync(path.join(root,'assets/main.ts'),'require("./native.node");');
    assert.throws(()=>buildPortableModuleGraph(ts,root,'web',['assets/main.ts']),/Native Node addon is not portable/);
    const resolver = createModuleResolver(ts,root,'web');
    for (const spec of ['.\\native.node', 'bad\0name']) assert.throws(()=>resolver.resolve(spec,'assets/main.ts'),/Invalid module specifier/);
});
