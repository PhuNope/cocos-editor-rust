'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const ts = require('typescript');
const { collectEdges, buildModuleGraph } = require('./module-graph.cjs');
function fixture(t, files) {
    const root = fs.mkdtempSync(path.join(os.tmpdir(), 'cocos-graph-'));
    t.after(() => fs.rmSync(root, { recursive: true, force: true }));
    for (const [name, source] of Object.entries(files)) {
        const file = path.join(root, name);
        fs.mkdirSync(path.dirname(file), { recursive: true });
        fs.writeFileSync(file, source);
    }
    return root;
}
test('AST edges distinguish explicit type-only, re-exports, require and dynamic import', () => {
    const edges = collectEdges(ts, 'main.ts', [
        'import type { T } from "missing";', 'export type { U } from "missing";',
        'type V = import("missing").V;', '// require("ignored")',
        'const text = "import(\"ignored\")";', 'import "./side";',
        'export * from "./barrel";', 'import x = require("pkg");',
        'const y = require("pkg2");', 'const z = import(`./lazy`);',
    ].join('\n').replace('"import("ignored")"', "'import(\"ignored\")'"));
    assert.deepEqual(edges.map(e => [e.kind, e.specifier]), [['import','./side'],['re-export','./barrel'],['require','pkg'],['require','pkg2'],['dynamic-import','./lazy']]);
    assert.equal(edges[0].line, 6);
});
test('graph traverses package branches, deduplicates aliases and detects SCCs deterministically', t => {
    const root = fixture(t, {
        'assets/main.ts': 'import "./a"; import "db://assets/a.ts"; import "dual"; require("dual"); import("./lazy"); import "cc";',
        'assets/a.ts': 'export * from "./b";', 'assets/b.ts': 'import "./a";',
        'assets/lazy.ts': 'import "./lazy"; import "./data.json";', 'assets/data.json': '{}',
        'node_modules/dual/package.json': JSON.stringify({ name:'dual', exports:{browser:{import:'./web.mjs',require:'./web.cjs'},default:'./node.js'} }),
        'node_modules/dual/web.mjs': 'import "inner";', 'node_modules/dual/web.cjs': 'require("inner");',
        'node_modules/dual/node.js': 'require("node:fs");',
        'node_modules/dual/node_modules/inner/package.json': '{"name":"inner","main":"index.js"}',
        'node_modules/dual/node_modules/inner/index.js': 'module.exports = 1;',
    });
    const graph = buildModuleGraph(ts,root,'web',['assets/main.ts']);
    assert.equal(graph.modules.length, 8);
    assert.deepEqual(graph.cycles, [['assets/a.ts','assets/b.ts'],['assets/lazy.ts']]);
    const edges = graph.modules.find(m => m.id === 'assets/main.ts').edges;
    assert.equal(edges[0].resolution.runtime, edges[1].resolution.runtime);
    assert.equal(edges[2].resolution.runtime, 'node_modules/dual/web.mjs');
    assert.equal(edges[3].resolution.runtime, 'node_modules/dual/web.cjs');
    assert.equal(edges[5].resolution.kind, 'engine-external');
    assert.deepEqual(graph, buildModuleGraph(ts,root,'web',['assets/main.ts','assets/main.ts']));
});
test('graph fails closed on computed dependencies, syntax errors and reachable missing modules', t => {
    for (const source of ['require(name)', 'import(`./${name}`)', 'import("x", {})'])
        assert.throws(() => collectEdges(ts,'bad.ts',source), /bad\.ts:1:1:/);
    assert.throws(() => collectEdges(ts,'bad.ts','const ='), /bad\.ts:1:/);
    const root = fixture(t, {'assets/main.ts':'import "./child";', 'assets/child.ts':'require("node:fs");'});
    assert.throws(() => buildModuleGraph(ts,root,'web',['assets/main.ts']), /assets\/child\.ts:1:1:.*Node builtin/);
    assert.throws(() => buildModuleGraph(ts,root,'web',['assets/missing.ts']), /Missing module/);
    assert.throws(() => buildModuleGraph(ts,root,'web',['../escape.ts']), /outside project/);
});
test('explicit type-only edges do not require a runtime file; malformed JSON fails', t => {
    const root = fixture(t, {'assets/main.ts':'import type { T } from "missing"; import "./data.json";', 'assets/data.json':'{bad'});
    assert.throws(() => buildModuleGraph(ts,root,'web',['assets/main.ts']), /Invalid JSON module/);
    fs.writeFileSync(path.join(root,'assets/data.json'),'{}');
    const graph = buildModuleGraph(ts,root,'web',['assets/main.ts']);
    assert.equal(graph.modules.length,2);
});
