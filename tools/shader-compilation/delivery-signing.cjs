'use strict';
// Host-only detached Ed25519 signatures. No networking, package activation,
// private key storage, trust-on-first-use or implicit key discovery.
const crypto = require('node:crypto');
const fs = require('node:fs');

const MAX_MANIFEST = 16 * 1024 * 1024;
const MAX_POLICY = 128 * 1024;
const MAX_ENVELOPE = 4096;
const MAX_KEY = 8192;
const DOMAIN = 'cocos.shader-delivery.signature.v1';
const SHA = /^[0-9a-f]{64}$/;
const ID = /^[A-Za-z0-9][A-Za-z0-9_.-]{0,127}$/;

function requireValue(condition, message) {
    if (!condition) throw new Error(message);
}
function shape(value, keys, label) {
    requireValue(value !== null && typeof value === 'object' && !Array.isArray(value)
        && Object.keys(value).sort().join(',') === [...keys].sort().join(','), 'Invalid ' + label + ' shape');
}
function digest(bytes) {
    return crypto.createHash('sha256').update(bytes).digest('hex');
}
function parse(bytes, label) {
    try { return JSON.parse(new TextDecoder('utf-8', {fatal:true}).decode(bytes)); }
    catch { throw new Error('Invalid ' + label + ' JSON'); }
}
function boundedFile(path, max) {
    // Refuse final-component symlinks and cap bytes even if file grows.
    const before = fs.lstatSync(path);
    requireValue(before.isFile() && before.size > 0 && before.size <= max, 'Invalid input file or size');
    const fd = fs.openSync(path, fs.constants.O_RDONLY | (fs.constants.O_NOFOLLOW || 0));
    try {
        const stat = fs.fstatSync(fd);
        // Windows Node/libuv can report different identities for lstat and
        // fstat. Compare handle identity on POSIX and path snapshots on all
        // hosts. Signing paths are trusted local inputs, not sandbox paths.
        const after = fs.lstatSync(path);
        requireValue(stat.isFile() && stat.size > 0 && stat.size <= max &&
            after.isFile() && before.size === stat.size && after.size === stat.size &&
            before.dev === after.dev && before.ino === after.ino &&
            before.mtimeMs === after.mtimeMs &&
            (process.platform === 'win32' || (stat.dev === before.dev && stat.ino === before.ino)),
            'Input file changed');
        const data = Buffer.alloc(stat.size + 1);
        let count = 0;
        while (count < data.length) {
            const n = fs.readSync(fd, data, count, data.length-count, null);
            if (!n) break;
            count += n;
        }
        requireValue(count === stat.size, 'Input size changed');
        return data.subarray(0,count);
    } finally { fs.closeSync(fd); }
}
function manifestIdentity(bytes) {
    requireValue(Buffer.isBuffer(bytes) && bytes.length > 0 && bytes.length <= MAX_MANIFEST, 'Invalid manifest bytes');
    const m = parse(bytes, 'delivery manifest');
    // Signature authenticates exact bytes, not full artifact semantics.
    requireValue(m && m.version === 2 && m.status === 'shader-delivery-published'
        && m.target === 'linux-vulkan' && typeof m.toolchainSha256 === 'string'
        && SHA.test(m.toolchainSha256) && m.buildQualified === false && m.runtimeQualified === false,
        'Expected artifact-only v2 shader delivery');
    return {manifestSha256:digest(bytes), manifestBytes:bytes.length};
}
function identity(publisher, channel, sequence) {
    requireValue(typeof publisher === 'string' && ID.test(publisher)
        && typeof channel === 'string' && ID.test(channel)
        && Number.isSafeInteger(sequence) && sequence >= 1, 'Invalid publisher, channel or sequence');
}
function publicKeyId(key) {
    requireValue(key.type === 'public' && key.asymmetricKeyType === 'ed25519', 'Expected Ed25519 public key');
    return digest(key.export({type:'spki',format:'der'}));
}
function payload(envelope) {
    // Array of typed scalars with fixed positions; no arbitrary object ordering.
    return Buffer.from(JSON.stringify([DOMAIN,envelope.version,envelope.algorithm,
        envelope.publisher,envelope.channel,envelope.sequence,envelope.keyId,
        envelope.manifestSha256,envelope.manifestBytes]),'utf8');
}
function signDelivery(bytes, expectedSha, privateKeyPem, publisher, channel, sequence) {
    identity(publisher,channel,sequence);
    const manifest = manifestIdentity(bytes);
    requireValue(typeof expectedSha === 'string' && SHA.test(expectedSha)
        && manifest.manifestSha256 === expectedSha, 'Trusted manifest digest mismatch');
    const key = crypto.createPrivateKey(privateKeyPem);
    requireValue(key.type === 'private' && key.asymmetricKeyType === 'ed25519', 'Expected Ed25519 private key');
    const envelope = {version:1,algorithm:'Ed25519',publisher,channel,sequence,
        keyId:publicKeyId(crypto.createPublicKey(key)), ...manifest};
    return {...envelope,signature:crypto.sign(null,payload(envelope),key).toString('base64')};
}

function trustedKeys(policy) {
    shape(policy,['version','publisher','channel','minimumSequence','keys'],'trust policy');
    requireValue(policy.version===1,'Unsupported trust policy version');
    identity(policy.publisher,policy.channel,policy.minimumSequence);
    requireValue(Array.isArray(policy.keys)&&policy.keys.length>0&&policy.keys.length<=32,'Invalid trusted key count');
    const keys=new Map();
    for (const record of policy.keys) {
        shape(record,['keyId','publicKeyPem'],'trusted key');
        requireValue(typeof record.keyId==='string'&&SHA.test(record.keyId)&&!keys.has(record.keyId),'Invalid or duplicate trusted key ID');
        requireValue(typeof record.publicKeyPem==='string'&&record.publicKeyPem.length<=MAX_KEY
            && /^-----BEGIN PUBLIC KEY-----\r?\n[A-Za-z0-9+/=\r\n]+-----END PUBLIC KEY-----\r?\n?$/.test(record.publicKeyPem),
            'Expected SPKI public key PEM');
        const key=crypto.createPublicKey(record.publicKeyPem);
        requireValue(publicKeyId(key)===record.keyId,'Trusted key fingerprint mismatch');
        keys.set(record.keyId,key);
    }
    return keys;
}

function verifyDelivery(bytes, envelope, policy) {
    shape(envelope,['version','algorithm','publisher','channel','sequence','keyId','manifestSha256','manifestBytes','signature'],'signature envelope');
    requireValue(envelope.version===1&&envelope.algorithm==='Ed25519','Unsupported signature version or algorithm');
    identity(envelope.publisher,envelope.channel,envelope.sequence);
    requireValue(typeof envelope.keyId==='string'&&SHA.test(envelope.keyId),'Invalid signing key ID');
    const keys=trustedKeys(policy);
    requireValue(envelope.publisher===policy.publisher&&envelope.channel===policy.channel
        &&envelope.sequence>=policy.minimumSequence,'Publisher, channel or sequence rejected');
    const key=keys.get(envelope.keyId);
    requireValue(key,'Publisher key is not trusted');
    const manifest=manifestIdentity(bytes);
    requireValue(manifest.manifestSha256===envelope.manifestSha256&&manifest.manifestBytes===envelope.manifestBytes,
        'Signed manifest digest or length mismatch');
    requireValue(typeof envelope.signature==='string'&&envelope.signature.length===88,'Invalid signature encoding');
    const signature=Buffer.from(envelope.signature,'base64');
    requireValue(signature.length===64&&signature.toString('base64')===envelope.signature,'Noncanonical signature encoding');
    requireValue(crypto.verify(null,payload(envelope),key,signature),'Signature verification failed');
    return {version:1,status:'shader-delivery-signature-verified',publisher:envelope.publisher,
        channel:envelope.channel,sequence:envelope.sequence,keyId:envelope.keyId,...manifest,
        artifactIntegrityVerified:false,runtimeQualified:false};
}

function main(args) {
    if (args[0]==='sign'&&args.length===7) {
        const [,manifest,sha,key,publisher,channel,sequence]=args;
        requireValue(/^[1-9][0-9]{0,15}$/.test(sequence),'Invalid sequence');
        const pem=boundedFile(key,MAX_KEY);
        try {
            return signDelivery(boundedFile(manifest,MAX_MANIFEST),sha,pem,publisher,channel,Number(sequence));
        } finally { pem.fill(0); }
    }
    if (args[0]==='verify'&&args.length===4) {
        const [,manifest,envelope,policy]=args;
        return verifyDelivery(boundedFile(manifest,MAX_MANIFEST),
            parse(boundedFile(envelope,MAX_ENVELOPE),'signature envelope'),
            parse(boundedFile(policy,MAX_POLICY),'trust policy'));
    }
    if (args[0]==='key-id'&&args.length===2) {
        const pem=boundedFile(args[1],MAX_KEY);
        requireValue(pem.toString('utf8').startsWith('-----BEGIN PUBLIC KEY-----'),'Expected public key PEM');
        return {algorithm:'Ed25519',keyId:publicKeyId(crypto.createPublicKey(pem))};
    }
    throw new Error('Usage: sign <manifest> <trusted-sha256> <private-key.pem> <publisher> <channel> <sequence> | verify <manifest> <signature.json> <trusted-policy.json> | key-id <public-key.pem>');
}
if (require.main===module) {
    try { process.stdout.write(JSON.stringify(main(process.argv.slice(2)))+'\n'); }
    catch (error) {
        // Do not print key contents or an OpenSSL stack trace.
        process.stderr.write('Shader delivery signing: '+error.message+'\n');
        process.exitCode=1;
    }
}
module.exports={signDelivery,verifyDelivery,publicKeyId,main};
