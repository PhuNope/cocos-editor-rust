'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const ts = require('typescript');
const { webDefines, prepareSource, createPreparedWebSystem } = require('./module-preparation.cjs');
const { buildPortableModuleGraph } = require('./module-capabilities.cjs');
const { checkWebTypes } = require('./module-typecheck.cjs');

function fixture(t, files) {
    const root = fs.mkdtempSync(path.join(os.tmpdir(), 'cocos-preparation-'));
    t.after(() => fs.rmSync(root, { recursive: true, force: true }));
    for (const [name, source] of Object.entries(files)) {
        const file = path.join(root, name);
        fs.mkdirSync(path.dirname(file), { recursive: true });
        fs.writeFileSync(file, source);
    }
    return root;
}

test('nested conditions preserve offsets and CRLF, EDITOR is always false', () => {
    const source = ['// #if EDITOR', 'bad 🧪', '// #elif WEB && (DEBUG || PREVIEW)', 'const live = 1;',
        '// #if !false && BUILD', 'const nested = 2;', '// #else', 'bad nested', '// #endif',
        '// #else', 'bad release', '// #endif', 'const tail = 3;'].join('\r\n');
    const prepared = prepareSource('main.ts', source, webDefines(['EDITOR', 'DEBUG']));
    assert.equal(prepared.source.length, source.length);
    assert.equal(prepared.source.split('\r\n').length, source.split('\r\n').length);
    assert.equal(prepared.source.indexOf('const tail'), source.indexOf('const tail'));
    assert.match(prepared.source, /const live = 1;/);
    assert.match(prepared.source, /const nested = 2;/);
    assert.doesNotMatch(prepared.source, /bad|#if|🧪/);
    assert.equal(prepared.removedLines, 10);
    assert.match(prepareSource('main.ts',source,webDefines()).source,/bad release/);
});

test('strict grammar rejects malformed, inactive and unbalanced directives', () => {
    for (const source of ['// #if WEB || ???\n// #endif', '// #if EDITOR\n// #if (WEB\n// #endif\n// #endif',
        '// #else', '// #endif x', '// #if WEB\n// #else\n// #elif DEBUG\n// #endif',
        '// #if WEB\n// #else\n// #else\n// #endif', '// #if WEB'])
        assert.throws(()=>prepareSource('bad.ts',source,webDefines()), /bad\.ts:/);
    assert.throws(()=>webDefines(['bad flag']), /Invalid build define/);
    assert.throws(()=>webDefines('DEBUG'), /array/);
    assert.equal(prepareSource('main.ts','const text = "// #if WEB";',webDefines()).removedLines,0);
});

test('prepared graph and strict checker see selected branches, not editor dependencies', t => {
    const root = fixture(t, {
        'assets/main.ts': '// #if EDITOR\nimport "node:fs";\nimport "./Editor/tool";\n// #else\nimport { n } from "./value";\n// #endif\nexport const result: number = n;',
        'assets/value.ts': '// #if DEBUG\nexport const n = 7;\n// #else\nexport const n = 9;\n// #endif',
        'assets/Editor/tool.ts': 'process.exit(1);',
    });
    const prep = createPreparedWebSystem(root,['DEBUG'],ts.sys);
    const sources = new Map();
    const graph = buildPortableModuleGraph(ts,root,'web',['assets/main.ts'],prep.sys,{inspectModule({id,source}) {sources.set(id,source);}});
    assert.deepEqual(graph.modules.map(m=>m.id),['assets/main.ts','assets/value.ts']);
    assert.match(sources.get('assets/value.ts'),/n = 7/);
    assert.equal(checkWebTypes(ts,root,graph,sources,[],prep.sys).checkedFiles,2);
    assert.equal(prep.summary().preparedFiles,2);
    assert.deepEqual(prep.summary().defines,['BUILD','DEBUG','WEB']);
    assert.match(fs.readFileSync(path.join(root,'assets/main.ts'),'utf8'),/node:fs/);
});

test('overlay caches prepared assets but leaves packages and declarations untouched', t => {
    const source = '// #if EDITOR\nexport const n = 0;\n// #else\nexport const n = 1;\n// #endif';
    const root = fixture(t, {'assets/main.ts':source,'assets/types.d.ts':source,'node_modules/pkg/index.js':source});
    const prep = createPreparedWebSystem(root,[],ts.sys);
    const file = path.join(root,'assets/main.ts');
    const first = prep.sys.readFile(file);
    fs.writeFileSync(file,'export const n = 2;');
    assert.equal(prep.sys.readFile(file),first);
    assert.equal(prep.sys.readFile(path.join(root,'assets/types.d.ts')),source);
    assert.equal(prep.sys.readFile(path.join(root,'node_modules/pkg/index.js')),source);
    assert.equal(prep.summary().preparedFiles,1);
});
