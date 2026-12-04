'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const ts = require('typescript');
const { GENERATED, createVirtualModuleSystem } = require('./virtual-modules.cjs');

function fixture(t) {
    const parent = fs.mkdtempSync(path.join(os.tmpdir(), 'cocos-overlay-'));
    const root = path.join(parent, 'project');
    const alias = path.join(parent, 'alias');
    fs.mkdirSync(path.join(root, 'assets'), {recursive:true});
    fs.writeFileSync(path.join(root, 'assets/game.ts'), 'original');
    fs.symlinkSync(root, alias, process.platform === 'win32' ? 'junction' : 'dir');
    t.after(() => fs.rmSync(parent, {recursive:true, force:true}));
    return {root, alias, parent, generated:GENERATED.map(id=>({id,source:'export {};'}))};
}
test('virtual lookups through canonical and alias roots agree even when generated parents do not exist', t => {
    const {root,alias,generated}=fixture(t);
    const canonical=path.resolve(ts.sys.realpath(root));
    const overrides=new Map([['assets/game.ts','transformed']]);
    for(const entryRoot of [root,alias,canonical]) {
        const sys=createVirtualModuleSystem(entryRoot,generated,overrides,ts.sys);
        for(const lookupRoot of [root,alias,canonical]) {
            const file=path.join(lookupRoot,GENERATED[0]);
            assert.equal(sys.readFile(file),'export {};');
            assert.equal(sys.fileExists(file),true);
            assert.equal(sys.realpath(file),path.join(canonical,GENERATED[0]));
            assert.equal(sys.directoryExists(path.join(lookupRoot,'temp/generated')),true);
            assert.equal(sys.realpath(path.join(lookupRoot,'temp/generated')),path.join(canonical,'temp/generated'));
            assert.equal(sys.readFile(path.join(lookupRoot,'assets/game.ts')),'transformed');
            assert.equal(sys.fileExists(path.join(lookupRoot,'temp/generated/missing.ts')),false);
        }
    }
    assert.equal(fs.readFileSync(path.join(root,'assets/game.ts'),'utf8'),'original');
    assert.equal(fs.existsSync(path.join(root,'temp')),false);
});
test('canonical lookup does not relax generated parent or override validation',t=>{
    const {root,parent,generated}=fixture(t);
    const outside=path.join(parent,'outside');fs.mkdirSync(outside);
    fs.writeFileSync(path.join(outside,'game.ts'),'outside');
    fs.symlinkSync(outside,path.join(root,'temp'),process.platform==='win32'?'junction':'dir');
    assert.throws(()=>createVirtualModuleSystem(root,generated,new Map(),ts.sys),/Invalid generated parent/);
    fs.rmSync(path.join(root,'temp'),{recursive:true,force:true});
    fs.symlinkSync(outside,path.join(root,'assets/linked'),process.platform==='win32'?'junction':'dir');
    assert.throws(()=>createVirtualModuleSystem(root,generated,new Map([['assets/linked/game.ts','bad']]),ts.sys),/existing canonical project file/);
    assert.equal(fs.readFileSync(path.join(outside,'game.ts'),'utf8'),'outside');
});
