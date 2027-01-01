// GD15 standalone loopback server. Explicit invocation only, no project code,
// no directory listing or mutable file serving after receipt verification.
import { createServer } from 'node:http';
import { createHash } from 'node:crypto';
import { lstat, readFile, readdir } from 'node:fs/promises';
import { resolve, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawn } from 'node:child_process';
import {gzipSync,brotliCompressSync,constants as zc} from 'node:zlib';
const digest = b => createHash('sha256').update(b).digest('hex');
const fail = msg => { throw new Error(msg); };
const pathOk = p => typeof p==='string' && p.length<=240 && p.split('/').every(s=>/^[a-z0-9][a-z0-9._-]*$/.test(s)&&!s.endsWith('.')&&!/^(con|prn|aux|nul|com[0-9]|lpt[0-9])(?:\.|$)/.test(s));
const MAX_TOTAL=256*1024*1024, MAX_FILE=32*1024*1024;
async function plain(path,limit){
    const stat=await lstat(path);if(!stat.isFile()||stat.isSymbolicLink()||stat.size>limit)fail('Invalid receipt or artifact');
    const b=await readFile(path);if(b.length!==stat.size||b.length>limit)fail('Changed artifact');return b;
}
// FC4 verified content-addressed aliases. The package is data-only; no
// dynamic path lookup or fallback to source files is permitted.
function verifyFc4(files,receipt){
    const raw=files.get('fc4-plan.json');if(!raw)return;
    if(!receipt.feature_profile||raw.length>4*1024*1024)fail('Unexpected FC4 resource plan');
    for(const [path,bytes] of files){
        if(/\.(dll|exe|so(?:\.\d+)*|dylib|node|wasm|a|lib|obj|o|apk|aar|ipa|jar|dex)$/i.test(path)||/^(0061736d|7f454c46|4d5a|feedface|feedfacf|cefaedfe|cffaedfe|cafebabe|bebafeca|213c617263683e0a)/.test(bytes.subarray(0,8).toString('hex')))fail('FC4 native/WASM payload not admitted');
    }

    const text=raw.toString('utf8'),p=JSON.parse(text);
    const end=',"fingerprint":"'+p.fingerprint+'"}';
    if(!/^[a-f0-9]{64}$/.test(p.fingerprint)||!text.endsWith(end)||digest(text.slice(0,-end.length)+'}')!==p.fingerprint)fail('FC4 plan fingerprint mismatch');
    if(p.version!==1||p.status!=='physical-resource-plan'||p.target!=='web-webgl2'||p.profileId!==receipt.feature_profile.profile_id||p.cacheKey!==receipt.feature_profile.cache_key||receipt.scene_url!=='db://'+p.scene||!Array.isArray(p.rows)||p.rows.length>4096)fail('FC4 receipt binding mismatch');
    const aliases=JSON.parse(files.get('resource-manifest.json').toString('utf8'));
    if(!Array.isArray(aliases)||aliases.length>4096)fail('FC4 invalid aliases');
    const expected=new Map(),objects=new Map(),ids=new Set();let sourceBytes=0,retainedBytes=0,last='';
    for(const r of p.rows){
        if(typeof r.path!=='string'||r.path<=last||!/^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/.test(r.uuid)||ids.has(r.uuid)||!/^[a-f0-9]{64}$/.test(r.sha256)||!Number.isSafeInteger(r.bytes)||r.bytes<0)fail('FC4 invalid row');
        last=r.path;ids.add(r.uuid);sourceBytes+=r.bytes;
        if(r.decision==='keep'){
            if(r.artifact!=='resources/shared/'+r.sha256+'.bin')fail('FC4 invalid object path');
            const b=files.get(r.artifact);if(!b||b.length!==r.bytes||digest(b)!==r.sha256)fail('FC4 missing or changed object');
            expected.set(r.uuid,r);objects.set(r.artifact,b.length);retainedBytes+=r.bytes;
        }else if(r.decision!=='prune'||r.artifact!==null||p.conservative||p.packs.includes(r.bundle))fail('FC4 invalid prune');
    }
    const seen=new Set();for(const a of aliases){
        const r=expected.get(a.uuid);if(!r||seen.has(a.uuid)||a.url!=='db://'+r.path||a.bundle!==r.bundle||a.path!==r.artifact||a.bytes!==r.bytes||a.sha256!==r.sha256)fail('FC4 alias mismatch');
        seen.add(a.uuid);
    }
    if(seen.size!==expected.size||![...expected.values()].some(r=>r.path===p.scene)||[...files.keys()].filter(x=>x.startsWith('resources/')).some(x=>!objects.has(x)))fail('FC4 resource inventory mismatch');
    const physicalBytes=[...objects.values()].reduce((a,b)=>a+b,0);
    const metrics={sourceBytes,retainedBytes,physicalBytes,prunedBytes:sourceBytes-retainedBytes,deduplicatedBytes:retainedBytes-physicalBytes,sourceCount:p.rows.length,retainedCount:expected.size,objectCount:objects.size};
    if(Object.keys(metrics).some(k=>p.summary?.[k]!==metrics[k]))fail('FC4 measured size mismatch');
}
function verifyFc5(files,receipt){
    const raw=files.get('fc5-installed.json');if(!raw)return;
    if(raw.length>4*1024*1024||!receipt.feature_profile||!files.has('fc4-plan.json')||!files.has('fc3-receipt.json'))fail('FC5 installed package incomplete');
    const i=JSON.parse(raw),p=JSON.parse(files.get('fc4-plan.json')),c=JSON.parse(files.get('fc3-receipt.json')),config=JSON.parse(files.get('config.json'));
    const canon=v=>JSON.stringify(v,(_k,x)=>x&&typeof x==='object'&&!Array.isArray(x)?Object.fromEntries(Object.keys(x).sort().map(k=>[k,x[k]])):x);
    const actual=path=>{const b=files.get(path);if(!b)fail('Missing FC5 artifact '+path);return {path,bytes:b.length,sha256:digest(b)};};
    const enabled=c.requested.includes('remote-content');
    const expected={version:1,abi:'cocos-fc5-installed-v1',enabled,profileId:c.profileId,cacheKey:c.cacheKey,discoveryFingerprint:c.discoveryFingerprint,
      toolchain:Object.fromEntries(['target','architecture','distribution','mode','catalogFingerprint','mappingSha256','compilerSourceSha256','ccConfigSha256','engineToolVersion','typescriptVersion','flags'].map(k=>[k,c[k]])),
      capabilities:{logical:c.requested,compiler:c.features,exports:c.publicExports},engine:actual('engine/cc.js'),
      loaders:enabled?[actual('fc5-contract.mjs'),actual('fc5-resource-loader.mjs')]:[],resourceManifestSha256:digest(files.get('resource-manifest.json')),resourcePlanSha256:digest(files.get('fc4-plan.json')),
      resources:p.rows.filter(r=>r.decision==='keep').map(r=>({uuid:r.uuid,source:r.path,bundle:r.bundle,bytes:r.bytes,sha256:r.sha256,dependencies:r.dependencies})).sort((a,b)=>a.uuid<b.uuid?-1:1)};
    if(canon(expected)!==canon(i)||c.remoteContent!==enabled||canon(c.engineFile)!==canon(expected.engine)||i.profileId!==receipt.feature_profile.profile_id||i.cacheKey!==receipt.feature_profile.cache_key||
      (enabled?config.fc5InstalledSha256!==digest(raw):Object.hasOwn(config,'fc5InstalledSha256')||files.has('fc5-resource-loader.mjs')||files.has('fc5-contract.mjs')))fail('FC5 installed ABI or exact config pin mismatch');
}
export async function loadExport(root,expectedReceipt){
    const dir=await lstat(root);if(!dir.isDirectory()||dir.isSymbolicLink())fail('Invalid export root');
    const raw=await plain(join(root,'export-receipt.json'),2*1024*1024);
    if(expectedReceipt!==undefined&&(!/^[0-9a-f]{64}$/.test(expectedReceipt)||digest(raw)!==expectedReceipt))fail("Export receipt changed since publication");
    const receipt=JSON.parse(raw);
    if(receipt.version!==1||receipt.target!=='webgl2'||!Array.isArray(receipt.files)||receipt.files.length>8192)fail('Invalid export receipt');
    const files=new Map();let total=0,previous='';
    for(const f of receipt.files){
        if(!pathOk(f.path)||f.path<=previous||!Number.isSafeInteger(f.bytes)||f.bytes<0||f.bytes>MAX_FILE||!/^[0-9a-f]{64}$/.test(f.sha256))fail('Invalid artifact record');
        previous=f.path;total+=f.bytes;if(total>MAX_TOTAL)fail('Export exceeds byte budget');
        let parent=root;for(const segment of f.path.split('/').slice(0,-1)){parent=join(parent,segment);const d=await lstat(parent);if(!d.isDirectory()||d.isSymbolicLink())fail('Invalid artifact directory');}
        const bytes=await plain(join(root,f.path),f.bytes);if(bytes.length!==f.bytes||digest(bytes)!==f.sha256)fail('Artifact receipt mismatch: '+f.path);
        files.set(f.path,bytes);
    }
    for(const name of ['index.html','game-entry.mjs','config.json','scene.json','export-server.mjs','run-web.cmd','resource-manifest.json'])if(!files.has(name))fail('Missing required artifact');
    const seen=new Set();let entries=0;
    async function walk(dir,prefix=''){
        for(const e of await readdir(dir,{withFileTypes:true})){
            if(++entries>16384)fail('Export inventory too large');
            const p=prefix+e.name;if(e.isSymbolicLink()||!pathOk(p))fail('Invalid export inventory');
            if(e.isDirectory())await walk(join(dir,e.name),p+'/');
            else if(e.isFile()&&(files.has(p)||p==='export-receipt.json'))seen.add(p);
            else fail('Unexpected export file: '+p);
        }
    }
    await walk(root);if(seen.size!==files.size+1||receipt.total_bytes!==total)fail('Export inventory mismatch');
    verifyFc4(files,receipt);
    verifyFc5(files,receipt);
    return {files,receipt,receiptSha256:digest(raw)};
}
const types={html:'text/html; charset=utf-8',mjs:'text/javascript; charset=utf-8',js:'text/javascript; charset=utf-8',json:'application/json',wasm:'application/wasm',png:'image/png',wav:'audio/wav',bin:'application/octet-stream'};
// FC6 actual encoded representation, fixed settings. A larger compressed
// representation is never reported or served instead of identity.
export const compressionPolicy=Object.freeze({gzipLevel:6,brotliQuality:5});
export function encodeArtifact(bytes,kind){
    if(kind==='identity')return {encoding:'identity',bytes};
    const encoded=kind==='gzip'?gzipSync(bytes,{level:compressionPolicy.gzipLevel}):kind==='br'?brotliCompressSync(bytes,{params:{[zc.BROTLI_PARAM_QUALITY]:compressionPolicy.brotliQuality}}):null;
    if(!encoded)fail('Unknown content encoding');
    return encoded.length<bytes.length?{encoding:kind,bytes:encoded}:{encoding:'identity',bytes};
}
export function servedPath(path){return !['run-web.cmd','export-server.mjs','export-receipt.json'].includes(path);}
function encodingPreference(header){
    const scores=new Map();for(const token of String(header??'').split(',')){
        const [k,...params]=token.trim().toLowerCase().split(';');let q=1;
        for(const param of params){const m=/^q=(0(?:\.\d{0,3})?|1(?:\.0{0,3})?)$/.exec(param.trim());if(!m){q=0;break;}q=Number(m[1]);}
        if(k)scores.set(k,q);
    }
    const score=k=>scores.get(k)??scores.get('*')??0;
    return ['br','gzip'].filter(k=>score(k)>0).sort((a,b)=>score(b)-score(a));
}
export async function serveExport(root,expectedReceipt){
    const sealed=await loadExport(root,expectedReceipt);
    const server=createServer((req,res)=>{
        const address=server.address();const host='127.0.0.1:'+address.port;
        const path=req.url==='/'?'index.html':req.url?.slice(1);
        // Literal verified routes only; no decoding, query routing or filesystem lookup.
        if(req.headers.host!==host||!['GET','HEAD'].includes(req.method)||!req.url?.startsWith('/')||!sealed.files.has(path)||!servedPath(path)){
            res.writeHead(404,{'Cache-Control':'no-store'});res.end();return;
        }
        const bytes=sealed.files.get(path);
        const shared=/^resources\/shared\/[a-f0-9]{64}\.bin$/.test(path)&&sealed.files.has('fc4-plan.json');
        const headers={'Content-Type':types[path.split('.').at(-1)]||'application/octet-stream','Content-Length':bytes.length,'Cache-Control':'no-store','X-Content-Type-Options':'nosniff','Referrer-Policy':'no-referrer'};
        // Optional single-range streaming from sealed immutable bytes only.
        // Never accept suffix, multi-range, out-of-bounds or dynamic paths.
        if(shared){
            headers['Accept-Ranges']='bytes';
            if(req.headers.range!==undefined){
                const m=/^bytes=(\d+)-(\d*)$/.exec(req.headers.range),start=m?Number(m[1]):-1,end=m&&m[2]?Number(m[2]):bytes.length-1;
                if(!Number.isSafeInteger(start)||!Number.isSafeInteger(end)||start<0||end<start||end>=bytes.length){res.writeHead(416,{'Content-Range':'bytes */'+bytes.length,'Cache-Control':'no-store'});res.end();return;}
                headers['Content-Range']='bytes '+start+'-'+end+'/'+bytes.length;headers['Content-Length']=end-start+1;
                res.writeHead(206,headers);res.end(req.method==='HEAD'?undefined:bytes.subarray(start,end+1));return;
            }
        }
        let encoded={encoding:'identity',bytes};
        for(const kind of encodingPreference(req.headers['accept-encoding'])){
            encoded=encodeArtifact(bytes,kind);if(encoded.encoding!=='identity')break;
        }
        headers['Vary']='Accept-Encoding';headers['Content-Length']=encoded.bytes.length;
        if(encoded.encoding!=='identity')headers['Content-Encoding']=encoded.encoding;
        res.writeHead(200,headers);res.end(req.method==='HEAD'?undefined:encoded.bytes);
    });
    await new Promise((ok,bad)=>{server.once('error',bad);server.listen(0,'127.0.0.1',ok);});
    return {server,url:'http://127.0.0.1:'+server.address().port+'/',receipt:sealed.receipt,receiptSha256:sealed.receiptSha256};
}
if(process.argv[1]&&resolve(process.argv[1])===fileURLToPath(import.meta.url)){
    try{
        const args=process.argv.slice(2);
        if(args.length!==0&&!(args.length===1&&args[0]==='--open')&&!(args.length===3&&args[0]==='--open'&&args[1]==='--receipt'&&/^[0-9a-f]{64}$/.test(args[2])))fail('Usage: node export-server.mjs [--open [--receipt <sha256>]]');
        const {server,url}=await serveExport(dirname(fileURLToPath(import.meta.url)),args[2]);
        console.log('Verified Web export: '+url+' (Ctrl+C to stop)');
        if(process.argv[2]==='--open'&&process.platform==='win32'){
            const child=spawn('explorer.exe',[url],{stdio:'ignore',detached:true});child.on('error',()=>console.log('Open the URL above manually.'));child.unref();
        }
        process.on('SIGINT',()=>server.close(()=>process.exit(0)));process.on('SIGTERM',()=>server.close(()=>process.exit(0)));
    }catch(e){console.error(e.message);process.exitCode=1;}
}
