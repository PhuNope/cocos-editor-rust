'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const ts = require('typescript');
const { createModuleResolver, targetOptions } = require('./module-resolver.cjs');
function fixture(t) {
    const root = fs.mkdtempSync(path.join(os.tmpdir(), 'cocos-m2-'));
    t.after(() => fs.rmSync(root, { recursive: true, force: true }));
    const write = (name, text = '') => { const file = path.join(root, name); fs.mkdirSync(path.dirname(file), { recursive: true }); fs.writeFileSync(file, text); };
    write('assets/main.ts'); write('assets/local.mts'); write('assets/data.json', '{}');
    const pkg = 'node_modules/dual/';
    write(pkg+'package.json', JSON.stringify({ name:'dual', exports:{ '.':{ types:'./index.d.ts', browser:{ import:'./web.mjs', require:'./web.cjs' }, default:'./node.js' }, './public':'./public.js' } }));
    for (const name of ['index.d.ts','web.mjs','web.cjs','node.js','public.js','private.js']) write(pkg+name);
    write(pkg+'node_modules/inner/package.json', JSON.stringify({name:'inner',main:'index.js'})); write(pkg+'node_modules/inner/index.js');
    write('node_modules/type-only/package.json', JSON.stringify({name:'type-only',types:'index.d.ts'})); write('node_modules/type-only/index.d.ts');
    return { root, resolver:createModuleResolver(ts,root,'web') };
}
test('web conditional exports distinguish runtime import, require and declarations', t => {
    const {resolver:r}=fixture(t);
    assert.deepEqual(r.resolve('dual','assets/main.ts'),{kind:'file',runtime:'node_modules/dual/web.mjs',types:'node_modules/dual/index.d.ts'});
    assert.equal(r.resolve('dual','assets/main.ts','require').runtime,'node_modules/dual/web.cjs');
    assert.equal(r.resolve('dual/public','assets/main.ts').runtime,'node_modules/dual/public.js');
    assert.throws(()=>r.resolve('dual/private','assets/main.ts'),/No runtime module/);
    assert.equal(r.resolve('inner','node_modules/dual/web.mjs').runtime,'node_modules/dual/node_modules/inner/index.js');
});
test('local aliases, JSON and engine external are resolved without executing modules', t => {
    const {resolver:r}=fixture(t);
    assert.equal(r.resolve('./local.mjs','assets/main.ts').runtime,'assets/local.mts');
    assert.equal(r.resolve('db://assets/local.mts','assets/main.ts').runtime,'assets/local.mts');
    assert.equal(r.resolve('./data.json','assets/main.ts').runtime,'assets/data.json');
    assert.deepEqual(r.resolve('cc','assets/main.ts'),{kind:'engine-external',specifier:'cc'});
});
test('unsupported targets, Node builtins, missing and type-only runtime fail closed', t => {
    const {resolver:r}=fixture(t);
    assert.throws(()=>targetOptions(ts,'android'),/Unsupported module resolution target/);
    for (const spec of ['node:fs','fs','type-only','missing','db://assets/../secret','https://example.com/x.js'])
        assert.throws(()=>r.resolve(spec,'assets/main.ts'), /assets\/main\.ts ->/);
    assert.throws(()=>r.resolve('dual','../outside.ts'),/outside project/);
});
