import test from 'node:test';
import assert from 'node:assert/strict';
import { mkdtemp, mkdir, writeFile, readFile, rm } from 'node:fs/promises';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import { packageWindowsPreview, verifyWindowsPreview } from './package-windows-preview.mjs';

const sha = '1234567890abcdef1234567890abcdef12345678';
function pe(machine = 0x8664) {
    // Synthetic PE header only; this is not a build or executable smoke test.
    const b = Buffer.alloc(512); b.write('MZ'); b.writeUInt32LE(128, 60);
    b.write('PE\0\0',128); b.writeUInt16LE(machine,132);
    b.writeUInt16LE(240,148); b.writeUInt16LE(0x22,150); b.writeUInt16LE(0x20b,152);
    return b;
}
async function fixture(t) {
    const root = await mkdtemp(join(tmpdir(),'cocos Windows test '));
    t.after(()=>rm(root,{recursive:true,force:true}));
    const repo=join(root,'repo'), exe=join(root,'editor.exe'), out=join(root,'preview Unicode bố cục');
    for(const file of ['data/profile.json','extensions/example/package.json','sample-project/assets/scenes/main.scene', 'sample-project/assets/scenes/runtime-shared-mesh.scene',
        'cocos-shared/engine-features/SerializableMap.ts','tools/semantic-index/package.json','tools/semantic-index/package-lock.json','tools/semantic-index/node_modules/ignored.js',
        'tools/serialization-runtime/runtime.test.cjs','tools/serialized-events/runtime.test.cjs','tools/shader-compilation/fixture.cjs','sample-project/temp/ignored.js',
        'tests/fixtures/viewer-layout-v1.json']) {
        const path=join(repo,file);await mkdir(join(path,'..'),{recursive:true});await writeFile(path,file);
    }
    await mkdir(join(repo,'sample-project/settings'),{recursive:true});
    await writeFile(join(repo,'sample-project/settings/project.json'), JSON.stringify({engine_path:'D:/developer/engine',design_width:1280}));
    await writeFile(exe,pe());
    return {repo,exe,out,sha};
}
test('package Windows x64 preview, provenance, launcher, clean assets, integrity',async t=>{
    const opts=await fixture(t);
    const manifest=await packageWindowsPreview(opts);
    assert.equal(manifest.commit,sha);
    assert.equal(manifest.target,'x86_64-pc-windows-msvc');
    assert.equal(manifest.files.some(f=>f.path==='tools/semantic-index/node_modules/ignored.js'),false);
    assert.equal(manifest.files.some(f=>f.path==='sample-project/temp/ignored.js'),false);
    assert.deepEqual(await verifyWindowsPreview(opts.out),manifest);
    assert.match(await readFile(join(opts.out,'Run-Editor.cmd'),'utf8'),/--project "%~dp0sample-project"/);
    assert.ok(manifest.files.some(f=>f.path==='Native-Layout.json'));
    assert.ok(manifest.files.some(f=>f.path==='tools/semantic-index/package-lock.json'));
    assert.ok(manifest.files.some(f=>f.path==='tools/serialized-events/runtime.test.cjs'));
    assert.match(await readFile(join(opts.out,'Run-Shared-Mesh.cmd'),'utf8'), /--project "%~dp0sample-project" --scene "db:\/\/assets\/scenes\/runtime-shared-mesh.scene" --select "Left" %\*/);
    const settings = JSON.parse(await readFile(join(opts.out,'sample-project/settings/project.json'),'utf8'));
    assert.equal(settings.engine_path,'');
    assert.equal(settings.design_width,1280);
    assert.equal(JSON.parse(await readFile(join(opts.repo,'sample-project/settings/project.json'),'utf8')).engine_path,'D:/developer/engine');
    await writeFile(join(opts.out,'cocos_editor_rs.exe'),pe(0x14c));
    await assert.rejects(verifyWindowsPreview(opts.out));
});
test('reject non-Windows input, x86 binary, pre-existing output and missing resources',async t=>{
    const opts=await fixture(t);
    await writeFile(opts.exe,'ELF');
    await assert.rejects(packageWindowsPreview(opts),/PE/);
    await writeFile(opts.exe,pe(0x14c));
    await assert.rejects(packageWindowsPreview(opts),/x64/);
    await writeFile(opts.exe,pe());
    await mkdir(opts.out);
    await assert.rejects(packageWindowsPreview(opts),/exist/i);
    await rm(opts.out,{recursive:true});
    await rm(join(opts.repo,'data'),{recursive:true});
    await assert.rejects(packageWindowsPreview(opts));
});

test('missing direct scene or invalid sample settings reject before creating package',async t=>{
    const opts=await fixture(t);
    const scene=join(opts.repo,'sample-project/assets/scenes/runtime-shared-mesh.scene');
    await rm(scene);
    await assert.rejects(packageWindowsPreview(opts));
    await assert.rejects(readFile(join(opts.out,'BuildInfo.json')), {code:'ENOENT'});
    await writeFile(scene,'fixture');
    await writeFile(join(opts.repo,'sample-project/settings/project.json'),'[]');
    await assert.rejects(packageWindowsPreview(opts),/settings object/);
    await assert.rejects(readFile(join(opts.out,'BuildInfo.json')), {code:'ENOENT'});
});
