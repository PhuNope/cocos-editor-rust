// EV5 native production loader. The host supplies the matching compiled
// Cocos 'cc' ESM import (no Node/TS compiler or runtime property lookup).
import * as cc from 'cc';

const ABI='cocos-native-event-production-v1',UUID=/^[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}(?:@[A-Za-z0-9]{1,64})?$/;
const SHA=/^[0-9a-f]{64}$/;
const MAX_FILE=32*1024*1024,MAX_PACKAGE=128*1024*1024;
const STATIC=new Set(['bundle.mjs','bundle.mjs.map','event-catalog.json','loader.mjs','usage.json','content-capabilities.json','content-loader.mjs']);
const decoder=new TextDecoder('utf-8',{fatal:true});
const parse=bytes=>JSON.parse(decoder.decode(bytes));
const keys=(set)=>Array.from(set).sort();
const same=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
const sha=async bytes=>Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',bytes)),x=>x.toString(16).padStart(2,'0')).join('');
function fail(s){throw Error('EV5 '+s);}
function importPath(id){return 'import/'+id.slice(0,2)+'/'+id+'.json';}
function safePath(path){if(STATIC.has(path))return true;const m=/^import\/([0-9a-f]{2})\/([^/]+)\.json$/.exec(path);return !!m&&UUID.test(m[2])&&m[1]===m[2].slice(0,2);}
async function bytesAt(root,path,limit,exact){
    const response=await fetch(new URL(path,root),{cache:'no-store',redirect:'error',credentials:'same-origin'});
    if(!response.ok||!response.body)fail('missing artifact '+path);
    const reader=response.body.getReader(),chunks=[];let size=0;
    try{for(;;){const {done,value}=await reader.read();if(done)break;size+=value.byteLength;if(size>limit)fail('artifact byte limit '+path);chunks.push(value);}}
    catch(e){await reader.cancel().catch(()=>{});throw e;}
    finally{reader.releaseLock();}
    if(exact!==undefined&&size!==exact)fail('artifact byte length '+path);
    const all=new Uint8Array(size);let at=0;for(const part of chunks){all.set(part,at);at+=part.length;}return all;
}
function checkManifest(manifest){
    if(manifest?.version!==1||manifest.abi!==ABI||manifest.registryAbi!==1||!SHA.test(manifest.fingerprint)||manifest.compilerInPlayer!==false||!SHA.test(manifest.contentCapabilitySha256)||
       typeof manifest.optimized!=='boolean'||manifest.bootstrapExport!=='initializeNativeManagedRuntime'||!UUID.test(manifest.startupScene)||
       !Array.isArray(manifest.artifacts)||manifest.artifacts.length>4103||!Array.isArray(manifest.assets)||manifest.assets.length>4096||
       !Array.isArray(manifest.requiredMethods)||!Array.isArray(manifest.requiredConverters)||!Array.isArray(manifest.requiredEvents)||
       !manifest.hostRuntimeClasses||typeof manifest.hostRuntimeClasses!=='object'||Array.isArray(manifest.hostRuntimeClasses))fail('unsupported package ABI');
    for(const [id,actual] of Object.entries(manifest.hostRuntimeClasses))if(!id||actual!==id)fail('host registration mismatch');
    const files=new Map();let total=0;
    for(const file of manifest.artifacts){
        if(!file||typeof file.path!=='string'||!safePath(file.path)||files.has(file.path)||!Number.isSafeInteger(file.bytes)||file.bytes<=0||file.bytes>MAX_FILE||!SHA.test(file.sha256))fail('invalid artifact index');
        total+=file.bytes;if(total>MAX_PACKAGE)fail('package byte limit');files.set(file.path,file);
    }
    for(const path of STATIC)if(!files.has(path))fail('missing '+path);
    const assets=new Map();
    for(const a of manifest.assets){
        if(!a||!UUID.test(a.uuid)||assets.has(a.uuid)||a.path!==importPath(a.uuid)||!files.has(a.path)||!['cc.SceneAsset','cc.Prefab','cc.ManagedScriptableAsset','cc.JsonAsset'].includes(a.classId))fail('invalid native import index');
        assets.set(a.uuid,a);
    }
    if(assets.get(manifest.startupScene)?.classId!=='cc.SceneAsset'||files.size!==assets.size+STATIC.size)fail('import closure mismatch');
    return {files,assets};
}
function inspectTable(table,asset,assets,catalog,found,manifest){
    if(typeof cc.assertNoRetiredEventData!=='function')fail('engine lacks EV8 retired-event admission');
    cc.assertNoRetiredEventData(table);
    if(!Array.isArray(table)||table.length>100000||table[0]?.__type__!==asset.classId)fail('invalid native table '+asset.uuid);
    function dependencies(v,depth=0){
        if(depth>64)fail('native table depth');
        if(!v||typeof v!=='object')return;
        if(Object.hasOwn(v,'__id__')&&(!Number.isSafeInteger(v.__id__)||v.__id__<0||v.__id__>=table.length))fail('invalid native object reference');
        if(Object.hasOwn(v,'__uuid__')&&!assets.has(v.__uuid__))fail('unpackaged native dependency '+v.__uuid__);
        for(const child of Object.values(v))dependencies(child,depth+1);
    }
    const methods=new Map(catalog.methods.map(r=>[r.method.id,r]));
    const converters=new Map(catalog.converters.map(r=>[r.id,r]));
    converters.set('ev2:bool-to-string',{from:'boolean',to:'string'});
    converters.set('ev2:number-to-string',{from:'number',to:'string'});
    function wire(v,depth=0){
        if(depth>64)fail('native managed depth');
        if(!v||typeof v!=='object')return;
        if(v.t==='event'){
            const doc=cc.validateEventDocument(v.v);found.events.add(doc.declaration.eventId);
            for(const row of doc.bindings){
                const method=methods.get(row.method.id);
                if(!method||method.kind!==row.target.kind||!same(cc.validateEventMethod(method.method),row.method))fail('stale callable signature '+row.listenerId);
                found.methods.add(JSON.stringify([row.method.id,row.method.signatureId,row.target.kind]));
                for(const arg of row.arguments)if(arg.source==='converted'){
                    const from=doc.declaration.parameters.find(p=>p.id===arg.eventParameterId),to=row.method.parameters.find(p=>p.id===arg.parameterId),converter=converters.get(arg.converterId);
                    if(!converter||converter.from!==from?.type||converter.to!==to?.type)fail('stale converter '+arg.converterId);
                    found.converters.add(arg.converterId);
                }
            }return;
        }
        for(const child of Object.values(v))wire(child,depth+1);
    }
    for(const row of table){
        dependencies(row);
        if(typeof row._managedGraphDocument==='string'&&row._managedGraphDocument){
            const env=JSON.parse(row._managedGraphDocument);
            if(!Object.hasOwn(manifest.hostRuntimeClasses,env.host)||manifest.hostRuntimeClasses[env.host]!==env.runtimeClass)fail('unregistered host '+env.host);
            wire(env.document);
        }
    }
}
let prepared,preparedRoot,preparedArchive;
export function prepareNativeEventPackage(base=new URL('.',import.meta.url),archivePackage=null){
    const root=new URL(base,location.href);
    if(root.origin!==location.origin||!['http:','https:'].includes(root.protocol)||!root.pathname.endsWith('/')||root.search||root.hash) return Promise.reject(Error('EV5 package must be same-origin HTTP(S) directory'));
    if(prepared){if(root.href!==preparedRoot||archivePackage!==preparedArchive)return Promise.reject(Error('EV5 registry already scoped to another package; restart player'));return prepared;}
    preparedRoot=root.href;preparedArchive=archivePackage;
    prepared=(async()=>{
        if(typeof cc.validateEventDocument!=='function'||typeof cc.installNativeEventRuntime!=='function'||typeof cc.installNativeManagedRuntime!=='function')fail('engine lacks callable ABI');
        const manifestBytes=await bytesAt(root,'manifest.json',8*1024*1024),manifest=parse(manifestBytes),baseHash=await sha(manifestBytes);
        const {files,assets}=checkManifest(manifest);
        const verified=new Map(),nativeByPath=new Map([...assets.values()].map(a=>[a.path,a]));
        for(const f of files.values()){
            const native=nativeByPath.get(f.path);
            const bytes=archivePackage&&native?await archivePackage.ReadNativeImport(native.uuid,native.classId):await bytesAt(root,f.path,f.bytes,f.bytes);
            if(!(bytes instanceof Uint8Array)||bytes.length!==f.bytes)fail('artifact byte length '+f.path);
            if(await sha(bytes)!==f.sha256)fail('artifact hash mismatch '+f.path);
            verified.set(f.path,bytes);
        }
        const catalog=parse(verified.get('event-catalog.json'));
        const capabilityBytes=verified.get('content-capabilities.json'),capHash=await sha(capabilityBytes),capability=parse(capabilityBytes);
        if(capHash!==manifest.contentCapabilitySha256||capability.registryAbi!==1||capability.fingerprint!==manifest.fingerprint||
            capability.catalogSha256!==await sha(verified.get('event-catalog.json'))||!Array.isArray(capability.nativeTypes)||!Array.isArray(capability.features))fail('content capability ABI mismatch');
        if(catalog.version!==1||!Array.isArray(catalog.methods)||!Array.isArray(catalog.converters))fail('catalog ABI');
        const found={methods:new Set(),converters:new Set(),events:new Set()};
        for(const asset of assets.values())inspectTable(parse(verified.get(asset.path)),asset,assets,catalog,found,manifest);
        if(!same(keys(found.methods),manifest.requiredMethods.map(m=>JSON.stringify([m.id,m.signatureId,m.kind])).sort())||
           !same(keys(found.converters),[...manifest.requiredConverters].sort())||!same(keys(found.events),[...manifest.requiredEvents].sort()))fail('manifest requirements mismatch');
        // Execute only the verified, self-contained ESM bytes. The bare 'cc'
        // import resolves through the host import map; no authored TS ships.
        const url=URL.createObjectURL(new Blob([verified.get('bundle.mjs')],{type:'text/javascript'}));
        try{
            const runtime=await import(url);
            if(typeof runtime.initializeNativeManagedRuntime!=='function')fail('missing compiled bootstrap');
            await runtime.initializeNativeManagedRuntime(new Map(Object.entries(manifest.hostRuntimeClasses)));
        }finally{URL.revokeObjectURL(url);}
        // Cocos AssetManager resolves actual object-table UUID dependencies from
        // the same immutable package import directory (EV6 covers signed updates).
        const importBase=new URL('import',root).href;
        if(typeof cc.mountVerifiedNativeEventImports!=='function'||typeof cc.validateNativeEventContentTables!=='function')fail('Engine lacks EV6 native content route/validation ABI');
        const baseAssets=new Map(assets),tables=new Map(),tableBytes=new Map();
        for(const asset of assets.values()){const text=decoder.decode(verified.get(asset.path));tableBytes.set(asset.uuid,text);tables.set(asset.uuid,JSON.parse(text));}
        cc.validateNativeEventContentTables(Array.from(tables.entries()));
        cc.assetManager.init({importBase});
        const mount=cc.mountVerifiedNativeEventImports(importBase,Array.from(tableBytes.entries()));
        const contentUrl=URL.createObjectURL(new Blob([verified.get('content-loader.mjs')],{type:'text/javascript'}));
        let content;
        try{
            const tool=await import(contentUrl);
            content=tool.createNativeEventContentSession({baseHash,capHash,capability,baseAssets,allAssets:assets,tableBytes,tables,mount,
                inspect:(table,asset,all,found)=>inspectTable(table,asset,all,catalog,found,manifest),
                validate:cc.validateNativeEventContentTables});
        }finally{URL.revokeObjectURL(contentUrl);}

        const loadScene=async(uuid=manifest.startupScene)=>{
            if(assets.get(uuid)?.classId!=='cc.SceneAsset')fail('unknown scene '+uuid);
            const asset=await new Promise((resolve,reject)=>cc.assetManager.loadAny({uuid},(err,value)=>err?reject(err):resolve(value)));
            if(!(asset instanceof cc.SceneAsset)||!asset.validate())fail('invalid native scene');
            return asset;
        };
        return Object.freeze({manifest,loadScene,installContentBundle:content.install,activeContentBundle:content.activeBundle,runScene:async uuid=>{
            if(!cc.game.inited)fail('initialize the compiled engine host before running a scene');
            const asset=await loadScene(uuid);cc.director.runSceneImmediate(asset);return asset;
        }});
    })();return prepared;
}
