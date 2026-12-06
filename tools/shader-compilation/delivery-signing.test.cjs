'use strict';
const test=require('node:test');
const assert=require('node:assert/strict');
const crypto=require('node:crypto');
const fs=require('node:fs');
const os=require('node:os');
const path=require('node:path');
const {spawnSync}=require('node:child_process');
const {signDelivery,verifyDelivery,publicKeyId}=require('./delivery-signing.cjs');

function fixture(){
    const {privateKey,publicKey}=crypto.generateKeyPairSync('ed25519');
    const privatePem=privateKey.export({type:'pkcs8',format:'pem'});
    const record={keyId:publicKeyId(publicKey),publicKeyPem:publicKey.export({type:'spki',format:'pem'})};
    const policy={version:1,publisher:'studio',channel:'stable',minimumSequence:5,keys:[record]};
    const bytes=Buffer.from(JSON.stringify({version:2,status:'shader-delivery-published',target:'linux-vulkan',
        toolchainSha256:'a'.repeat(64),buildQualified:false,runtimeQualified:false}));
    const sha=crypto.createHash('sha256').update(bytes).digest('hex');
    const envelope=signDelivery(bytes,sha,privatePem,'studio','stable',7);
    return {bytes,sha,privatePem,policy,envelope,record};
}

test('detached signature deterministic and binds exact manifest bytes',()=>{
    const {bytes,sha,privatePem,policy,envelope}=fixture();
    assert.deepEqual(signDelivery(bytes,sha,privatePem,'studio','stable',7),envelope);
    const result=verifyDelivery(bytes,envelope,policy);
    assert.equal(result.manifestSha256,sha);
    assert.equal(result.artifactIntegrityVerified,false);
    assert.equal(result.runtimeQualified,false);
    assert.throws(()=>signDelivery(bytes,'0'.repeat(64),privatePem,'studio','stable',7),/digest mismatch/);
    assert.throws(()=>verifyDelivery(Buffer.concat([bytes,Buffer.from('\n')]),envelope,policy),/digest or length/);
    for(const change of [{signature:'A'.repeat(88)},{algorithm:'none'},{sequence:8},{publisher:'other'},{channel:'beta'},
        {manifestBytes:1},{keyId:'0'.repeat(64)},{unexpected:true}]){
        assert.throws(()=>verifyDelivery(bytes,{...envelope,...change},policy));
    }
});
test('policy independently pins keys, channel and minimum accepted sequence',()=>{
    const {bytes,envelope,policy,record}=fixture();
    const other=fixture();
    assert.throws(()=>verifyDelivery(bytes,envelope,{...policy,keys:[other.record]}),/not trusted/);
    assert.throws(()=>verifyDelivery(bytes,envelope,{...policy,minimumSequence:8}),/sequence rejected/);
    assert.throws(()=>verifyDelivery(bytes,envelope,{...policy,channel:'beta'}),/channel or sequence/);
    assert.throws(()=>verifyDelivery(bytes,envelope,{...policy,keys:[{...record,keyId:other.record.keyId}]}),/fingerprint mismatch/);
    assert.throws(()=>verifyDelivery(bytes,envelope,{...policy,keys:[record,record]}),/duplicate/);
    assert.throws(()=>verifyDelivery(bytes,envelope,{...policy,keys:[]}),/key count/);
    assert.equal(verifyDelivery(bytes,envelope,{...policy,keys:[record,other.record]}).keyId,record.keyId);
});
test('CLI roundtrip, wrong trust, oversized input and no unsigned fallback',()=>{
    const dir=fs.mkdtempSync(path.join(os.tmpdir(),'cocos-sign-test-'));
    try{
        const {bytes,sha,privatePem,policy,record}=fixture();
        const put=(name,data)=>{const file=path.join(dir,name);fs.writeFileSync(file,data,{mode:0o600});return file;};
        const manifest=put('manifest.json',bytes);
        const privateKey=put('private.pem',privatePem);
        const publicKey=put('public.pem',record.publicKeyPem);
        const trust=put('trust.json',JSON.stringify(policy));
        const run=(...args)=>spawnSync(process.execPath,[path.join(__dirname,'delivery-signing.cjs'),...args],{encoding:'utf8'});
        const key=run('key-id',publicKey);
        assert.equal(key.status,0,key.stderr);
        assert.equal(JSON.parse(key.stdout).keyId,record.keyId);
        const signed=run('sign',manifest,sha,privateKey,'studio','stable','7');
        assert.equal(signed.status,0,signed.stderr);
        assert.ok(!signed.stdout.includes('PRIVATE KEY'));
        const envelope=put('signature.json',signed.stdout);
        const verified=run('verify',manifest,envelope,trust);
        assert.equal(verified.status,0,verified.stderr);
        assert.equal(JSON.parse(verified.stdout).manifestSha256,sha);
        fs.writeFileSync(envelope,Buffer.alloc(4097,65));
        assert.equal(run('verify',manifest,envelope,trust).status,1);
        fs.writeFileSync(envelope,'{}');
        assert.equal(run('verify',manifest,envelope,trust).status,1);
        assert.equal(run('sign',manifest,sha,privateKey,'studio','stable','0').status,1);
    }finally{fs.rmSync(dir,{recursive:true,force:true});}
});
