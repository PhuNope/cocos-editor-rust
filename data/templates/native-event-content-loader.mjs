// EV6 data-only signed content admission. Executable registration comes solely
// from the base verified EV5 bundle; downloaded content can never add code.
const DOMAIN='cocos.native-event-content.signature.v1',ABI='cocos-native-event-content-v1';
const SHA=/^[0-9a-f]{64}$/,NAME=/^[A-Za-z0-9][A-Za-z0-9_.-]{0,127}$/;
const UUID=/^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}(?:@[A-Za-z0-9]{1,64})?$/;
const MAX_FILE=32*1024*1024,MAX_BYTES=128*1024*1024;
const encoder=new TextEncoder(),decoder=new TextDecoder('utf-8',{fatal:true});
function fail(s){throw Error('EV6 '+s);}
function shape(o,fields){if(!o||typeof o!=='object'||Array.isArray(o)||Object.keys(o).sort().join(',')!==[...fields].sort().join(','))fail('invalid manifest/signature/policy shape');}
function same(a,b){return JSON.stringify(a)===JSON.stringify(b);}
function sorted(xs){return Array.from(new Set(xs)).sort();}
function pathFor(id){return 'import/'+id.slice(0,2)+'/'+id+'.json';}
const sha=async bytes=>Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',bytes)),x=>x.toString(16).padStart(2,'0')).join('');
function b64(s,max){if(typeof s!=='string'||s.length>max*2||!/^[A-Za-z0-9+/]+={0,2}$/.test(s))fail('invalid base64');const b=Uint8Array.from(atob(s),x=>x.charCodeAt(0));if(b.length>max||btoa(String.fromCharCode(...b))!==s)fail('noncanonical base64');return b;}
async function fetchBytes(base,path,limit,exact){
    const response=await fetch(new URL(path,base),{cache:'no-store',redirect:'error',credentials:'omit'});
    if(!response.ok||!response.body)fail('missing content artifact '+path);
    const reader=response.body.getReader(),parts=[];let count=0;
    try{for(;;){const {done,value}=await reader.read();if(done)break;count+=value.byteLength;if(count>limit)fail('bounded artifact too large '+path);parts.push(value);}}
    catch(e){await reader.cancel().catch(()=>{});throw e;}finally{reader.releaseLock();}
    if(exact!==undefined&&count!==exact)fail('artifact byte mismatch '+path);
    const bytes=new Uint8Array(count);let at=0;for(const p of parts){bytes.set(p,at);at+=p.length;}return bytes;
}
async function authenticate(bytes,envelope,policy,last){
    shape(envelope,['version','algorithm','publisher','channel','sequence','keyId','manifestSha256','manifestBytes','signature']);
    shape(policy,['version','publisher','channel','minimumSequence','keys']);
    if(envelope.version!==1||envelope.algorithm!=='Ed25519'||policy.version!==1||!NAME.test(envelope.publisher)||!NAME.test(envelope.channel)||
        envelope.publisher!==policy.publisher||envelope.channel!==policy.channel||!Number.isSafeInteger(envelope.sequence)||envelope.sequence<1||
        !Number.isSafeInteger(policy.minimumSequence)||policy.minimumSequence<1||envelope.sequence<policy.minimumSequence||
        !SHA.test(envelope.keyId)||!SHA.test(envelope.manifestSha256)||envelope.manifestBytes!==bytes.length||
        !Array.isArray(policy.keys)||!policy.keys.length||policy.keys.length>32)fail('publisher/channel/sequence or trust rejected');
    if(last&&(last.publisher!==envelope.publisher||last.channel!==envelope.channel||envelope.sequence<=last.sequence))fail('rollback/replay or channel change rejected');
    const keys=new Map();
    for(const pin of policy.keys){
        shape(pin,['keyId','spki']);const der=b64(pin.spki,1024);
        if(!SHA.test(pin.keyId)||keys.has(pin.keyId)||await sha(der)!==pin.keyId)fail('invalid or duplicate trusted key pin');
        keys.set(pin.keyId,der);
    }
    const der=keys.get(envelope.keyId);if(!der)fail('publisher key is not trusted');
    if(await sha(bytes)!==envelope.manifestSha256)fail('signed manifest hash mismatch');
    const sig=b64(envelope.signature,64);if(sig.length!==64)fail('invalid Ed25519 signature');
    const payload=encoder.encode(JSON.stringify([DOMAIN,1,'Ed25519',envelope.publisher,envelope.channel,envelope.sequence,envelope.keyId,envelope.manifestSha256,bytes.length]));
    const key=await crypto.subtle.importKey('spki',der,{name:'Ed25519'},false,['verify']);
    if(!await crypto.subtle.verify({name:'Ed25519'},key,sig,payload))fail('signature verification failed');
}
function inspectNative(v,types,deps,depth=0){
    if(depth>64)fail('native table depth');
    if(!v||typeof v!=='object')return;
    if(Object.hasOwn(v,'__type__')&&(typeof v.__type__!=='string'||!types.has(v.__type__)))fail('unpreserved native class '+v.__type__);
    if(Object.hasOwn(v,'__uuid__')){if(!UUID.test(v.__uuid__))fail('invalid native dependency UUID');deps.add(v.__uuid__);}
    for(const child of Object.values(v))inspectNative(child,types,deps,depth+1);
}
function manifestShape(m,signed,baseHash,capHash,capability){
    shape(m,['version','abi','registryAbi','baseManifestSha256','capabilitySha256','bundleId','publisher','channel','sequence','roots','assets','baseDependencies','requiredMethods','requiredConverters','requiredEvents','requiredFeatures','uses']);
    if(m.version!==1||m.abi!==ABI||m.registryAbi!==1||m.baseManifestSha256!==baseHash||m.capabilitySha256!==capHash||
        !NAME.test(m.bundleId)||m.publisher!==signed.publisher||m.channel!==signed.channel||m.sequence!==signed.sequence||
        !Array.isArray(m.assets)||!m.assets.length||m.assets.length>4096||!Array.isArray(m.roots)||!m.roots.length||m.roots.length>4096||
        !Array.isArray(m.baseDependencies)||!Array.isArray(m.requiredMethods)||!Array.isArray(m.requiredConverters)||!Array.isArray(m.requiredEvents)||
        !Array.isArray(m.requiredFeatures)||!Array.isArray(m.uses)||m.uses.length>100000||
        !same(sorted(m.requiredFeatures),m.requiredFeatures)||!m.requiredFeatures.includes('serialized-event-content')||
        m.requiredFeatures.some(f=>!capability.features.includes(f)))fail('incompatible base/registry/feature manifest');
    const assets=new Map();let bytes=0;
    for(const a of m.assets){
        shape(a,['uuid','path','classId','bytes','sha256','dependencies']);
        if(!UUID.test(a.uuid)||a.path!==pathFor(a.uuid)||assets.has(a.uuid)||!['cc.SceneAsset','cc.Prefab','cc.ManagedScriptableAsset','cc.JsonAsset'].includes(a.classId)||
            !Number.isSafeInteger(a.bytes)||a.bytes<1||a.bytes>MAX_FILE||!SHA.test(a.sha256)||!Array.isArray(a.dependencies)||a.dependencies.length>4096||
            a.dependencies.some(d=>!UUID.test(d))||!same(sorted(a.dependencies),a.dependencies))fail('invalid native asset inventory');
        bytes+=a.bytes;if(bytes>MAX_BYTES)fail('bundle byte quota exceeded');assets.set(a.uuid,a);
    }
    if(m.roots.some(r=>!assets.has(r))||!same(sorted(m.roots),m.roots)||!same(sorted(m.baseDependencies),m.baseDependencies))fail('invalid content roots');
    const reachable=new Set(),pending=[...m.roots],external=new Set();
    while(pending.length){const id=pending.pop();if(reachable.has(id))continue;const a=assets.get(id);if(!a){external.add(id);continue;}reachable.add(id);pending.push(...a.dependencies);}
    if(reachable.size!==assets.size||!same(sorted(external),m.baseDependencies))fail('bundle dependency closure mismatch');
    return assets;
}
/** Host supplies an already verified base package and the trusted registry
 * validator. All mutations below happen only after authenticated closure,
 * hashes, ABI and prototype-only native managed graph validation succeed. */
export function createNativeEventContentSession(options){
    const {baseHash,capHash,capability,baseAssets,allAssets,tableBytes,tables,mount,inspect,validate}=options;
    if(!capability.preserveRemoteEvents||capability.abi!=='cocos-native-event-content-capabilities-v1')fail('base did not preserve remote events');
    const types=new Set(capability.nativeTypes);let last=null,busy=false,active=null;
    return Object.freeze({
        activeBundle:()=>active,
        install:async(base,policy)=>{
            if(busy)fail('content admission already in progress');busy=true;
            try{
                const root=new URL(base,location.href);
                if(!root.pathname.endsWith('/')||root.search||root.hash||root.username||root.password||
                    !(root.protocol==='https:'||root.protocol==='http:'&&['localhost','127.0.0.1','[::1]'].includes(root.hostname)))fail('content endpoint must be HTTPS or loopback HTTP');
                // Caller-provisioned configuration is captured before first await.
                const trusted=JSON.parse(JSON.stringify(policy));
                const bytes=await fetchBytes(root,'manifest.json',16*1024*1024);
                const signature=JSON.parse(decoder.decode(await fetchBytes(root,'signature.json',4096)));
                await authenticate(bytes,signature,trusted,last);
                const manifest=JSON.parse(decoder.decode(bytes)),incoming=manifestShape(manifest,signature,baseHash,capHash,capability);
                for(const dep of manifest.baseDependencies)if(!baseAssets.has(dep))fail('dependency not part of immutable base '+dep);
                const nextAssets=new Map(allAssets),nextTables=new Map(tables),nextText=new Map(tableBytes),add=[];
                for(const a of incoming.values()){
                    const data=await fetchBytes(root,a.path,a.bytes,a.bytes);
                    if(await sha(data)!==a.sha256)fail('artifact SHA-256 mismatch '+a.uuid);
                    const text=decoder.decode(data),table=JSON.parse(text);
                    const deps=new Set();inspectNative(table,types,deps);
                    if(!same(sorted(deps),a.dependencies))fail('native dependency declaration mismatch '+a.uuid);
                    if(baseAssets.has(a.uuid)||nextText.has(a.uuid)&&nextText.get(a.uuid)!==text)fail('immutable UUID conflict '+a.uuid);
                    nextAssets.set(a.uuid,a);nextTables.set(a.uuid,table);nextText.set(a.uuid,text);
                    if(!tableBytes.has(a.uuid))add.push([a.uuid,text]);
                }
                const found={methods:new Set(),converters:new Set(),events:new Set()};
                for(const a of incoming.values())inspect(nextTables.get(a.uuid),a,nextAssets,found);
                if(!same(sorted(found.methods),manifest.requiredMethods.map(m=>JSON.stringify([m.id,m.signatureId,m.kind])).sort())||
                    !same(sorted(found.converters),manifest.requiredConverters)||!same(sorted(found.events),manifest.requiredEvents))fail('callable requirements mismatch');
                // No native constructors or asset activation during validation.
                validate(Array.from(nextTables.entries()));
                mount.add(add); // exact engine route replacement is atomic
                for(const [id,asset] of incoming){allAssets.set(id,asset);tables.set(id,nextTables.get(id));tableBytes.set(id,nextText.get(id));}
                last={publisher:signature.publisher,channel:signature.channel,sequence:signature.sequence};
                active=Object.freeze({bundleId:manifest.bundleId,sequence:manifest.sequence,manifestSha256:signature.manifestSha256,roots:Object.freeze([...manifest.roots])});
                return active;
            }finally{busy=false;}
        }
    });
}
