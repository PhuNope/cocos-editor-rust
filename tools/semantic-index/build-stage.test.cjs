'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const {createHash} = require('node:crypto');
const {stageWebCompilation} = require('./build-stage.cjs');
const toolchain={profile:'web-generated-v1',typescriptVersion:'5.8.3',esbuildVersion:'0.25.12'};
const A='if_11111111-1111-4111-8111-111111111111';
const B='if_22222222-2222-4222-8222-222222222222';
function fixture(t) {
    const base=fs.mkdtempSync(path.join(os.tmpdir(),'cocos-stage-'));
    t.after(()=>fs.rmSync(base,{recursive:true,force:true}));
    const root=path.join(base,'project'),stage=path.join(base,'stage'),file=path.join(base,'request.json');
    fs.mkdirSync(root);fs.mkdirSync(stage);
    const request={version:1,target:'web',projectRoot:root,entries:['assets/main.ts'],previousIds:{'assets/main.ts#I':A},options:{defines:['DEBUG']}};
    const save=()=>fs.writeFileSync(file,JSON.stringify(request));save();
    const result={version:1,target:'web',format:'esm',esbuild:'0.25.12',toolchain,code:'export {};',sourceMap:'{}',fingerprint:'a'.repeat(64),index:{version:3,bindingReady:true,ids:{...request.previousIds,'assets/next.ts#I':B}},entries:request.entries,graph:{},externalImports:['cc']};
    const compile=async()=>({result,revalidate:()=>result.fingerprint});
    return {root,stage,file,request,save,result,compile};
}
test('stages complete artifacts and verifies manifest digests without publishing IDs',async t=>{
    const f=fixture(t),raw=fs.readFileSync(f.file);
    await stageWebCompilation(f.file,f.stage,f.compile);
    const manifest=JSON.parse(fs.readFileSync(path.join(f.stage,'manifest.json'),'utf8'));
    const sha=data=>createHash('sha256').update(data).digest('hex');
    assert.equal(manifest.requestSha256,sha(raw));assert.equal(manifest.fingerprint,f.result.fingerprint);
    assert.equal(manifest.artifacts.length,5);
    for(const artifact of manifest.artifacts){const bytes=fs.readFileSync(path.join(f.stage,artifact.name));assert.equal(bytes.length,artifact.bytes);assert.equal(sha(bytes),artifact.sha256);}
    assert.deepEqual(JSON.parse(fs.readFileSync(path.join(f.stage,'ids.json'),'utf8')),f.result.index.ids);
    assert.deepEqual(JSON.parse(fs.readFileSync(path.join(f.stage,'report.json'),'utf8')).toolchain,toolchain);
    assert.deepEqual(fs.readFileSync(f.file),raw);assert.deepEqual(fs.readdirSync(f.root),[]);
    await assert.rejects(stageWebCompilation(f.file,f.stage,f.compile),/Fresh empty/);
});
test('stale inputs and changed request remove staged artifacts, compilation error leaves stage empty',async t=>{
    const f=fixture(t);
    await assert.rejects(stageWebCompilation(f.file,f.stage,async()=>({result:f.result,revalidate:()=>{throw Error('inputs changed');}})),/inputs changed/);
    assert.deepEqual(fs.readdirSync(f.stage),[]);
    await assert.rejects(stageWebCompilation(f.file,f.stage,async()=>{throw Error('compile failed');}),/compile failed/);
    assert.deepEqual(fs.readdirSync(f.stage),[]);
    await assert.rejects(stageWebCompilation(f.file,f.stage,async()=>({result:f.result,revalidate:()=>{fs.appendFileSync(f.file,' ');return f.result.fingerprint;}})),/inputs changed/);
    assert.deepEqual(fs.readdirSync(f.stage),[]);
});
test('rejects invalid requests, stages in project and changed existing IDs',async t=>{
    const f=fixture(t);
    f.request.version=2;f.save();await assert.rejects(stageWebCompilation(f.file,f.stage,f.compile),/Invalid Web build request/);
    f.request.version=1;f.save();const inner=path.join(f.root,'stage');fs.mkdirSync(inner);
    await assert.rejects(stageWebCompilation(f.file,inner,f.compile),/outside project root/);
    f.result.index.ids={'assets/main.ts#I':B};await assert.rejects(stageWebCompilation(f.file,f.stage,f.compile),/changed persistent IDs/);
    assert.deepEqual(fs.readdirSync(f.stage),[]);
});
