'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const {createBuildCache} = require('./build-cache.cjs');
const A = 'if_11111111-1111-4111-8111-111111111111';
const B = 'if_22222222-2222-4222-8222-222222222222';
const entries = ['assets/main.ts'];
function fixture() {
    let calls=0, revision=0, fail=false;
    const cache=createBuildCache(async (entries,previous,options)=>{
        ++calls;
        if(fail) throw Error('compile failed');
        const fingerprint=String(revision);
        return {result:{index:{ids:{'assets/main.ts#I':A,...previous}},fingerprint,graph:{entries:[...entries]},defines:options.defines},revalidate:()=>String(revision)};
    });
    return {cache,calls:()=>calls,edit:()=>++revision,fail:()=>{fail=true;},recover:()=>{fail=false;}};
}
test('hit requires accepted IDs and isolates caller mutations',async()=>{
    const {cache,calls}=fixture();
    const first=await cache.build(entries); assert.equal(first.cache.status,'miss');
    const ids=structuredClone(first.index.ids);
    first.graph.entries.push('bad'); first.index.ids['bad']=B;
    const hit=await cache.build(entries,ids);assert.equal(hit.cache.status,'hit');
    assert.deepEqual(hit.graph.entries,entries);assert.deepEqual(hit.index.ids,ids);
    hit.graph.entries.push('bad');assert.deepEqual((await cache.build(entries,ids)).graph.entries,entries);
    assert.equal(calls(),1);
    assert.equal((await cache.build(entries,{})).cache.status,'miss');
    assert.equal(calls(),2);
});
test('changed inputs, options and mapping miss; failed compilation never serves stale result',async()=>{
    const f=fixture(),{cache}=f;
    const first=await cache.build(entries);const ids=first.index.ids;
    f.edit();const changed=await cache.build(entries,ids);assert.equal(changed.cache.status,'miss');assert.notEqual(changed.fingerprint,first.fingerprint);
    assert.equal((await cache.build(entries,ids,{defines:['DEBUG']})).cache.status,'miss');
    assert.equal((await cache.build(entries,{...ids,'assets/b.ts#I':B},{defines:['DEBUG']})).cache.status,'miss');
    f.edit();f.fail();await assert.rejects(cache.build(entries,ids),/compile failed/);
    f.recover();assert.equal((await cache.build(entries,ids)).cache.status,'miss');
    cache.clear();assert.equal((await cache.build(entries,ids)).cache.status,'miss');
});
test('concurrent builds and clear are rejected, request values are captured',async()=>{
    let release;
    const cache=createBuildCache(async (entries,previous,options)=>{
        await new Promise(resolve=>{release=resolve;});
        return {result:{index:{ids:previous},fingerprint:'x',entries,defines:options.defines},revalidate:()=> 'x'};
    });
    const roots=['assets/main.ts'],options={defines:['DEBUG']};
    const pending=cache.build(roots,{},options);
    roots.push('assets/other.ts');options.defines.push('PREVIEW');
    await assert.rejects(cache.build(entries),/busy/);assert.throws(()=>cache.clear(),/busy/);
    release();const result=await pending;
    assert.deepEqual(result.entries,entries);assert.deepEqual(result.defines,['DEBUG']);
    await assert.rejects(cache.build(entries,{}, {unknown:true}),/Unsupported cache build options/);
});
