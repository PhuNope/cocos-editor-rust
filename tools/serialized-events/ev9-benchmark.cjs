// EV9 isolated, minified event module comparator. Run only after phase code complete.
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const crypto = require('node:crypto');
const zlib = require('node:zlib');
const {execFileSync} = require('node:child_process');
const {performance} = require('node:perf_hooks');
const {Session} = require('node:inspector');
const assert = require('node:assert/strict');
const esbuild = require('../semantic-index/node_modules/esbuild');
const root = path.resolve(__dirname,'../..');
const baseline = '49b8c8a647ccf5641340b3373c443c6c9433d1de';
const names = ['SerializableEvent.ts','CallableRegistry.ts'];
const sha = b => crypto.createHash('sha256').update(b).digest('hex');
const temp = fs.mkdtempSync(path.join(os.tmpdir(),'cocos-ev9-'));
const make = async (label, baselineSource=false) => {
    const dir = path.join(temp,label);
    fs.mkdirSync(dir);
    const hashes = {};
    for(const name of names) {
        const relative='cocos-shared/engine-features/'+name;
        const source=baselineSource?execFileSync('git',['show',baseline+':'+relative],{cwd:root}):fs.readFileSync(path.join(root,relative));
        hashes[name]=sha(source);fs.writeFileSync(path.join(dir,name),source);
    }
    const bundle=path.join(dir,'event.cjs');
    await esbuild.build({stdin:{contents:"export * from './SerializableEvent'; export * from './CallableRegistry';",resolveDir:dir,loader:'ts'},bundle:true,minify:true,platform:'neutral',format:'cjs',target:'es2015',outfile:bundle,legalComments:'none'});
    const bytes=fs.readFileSync(bundle);
    return {api:require(bundle), hashes, bytes:bytes.length,gzipBytes:zlib.gzipSync(bytes).length,bundleSha256:sha(bytes)};
};
const sizes=[0,1,8,32], BATCHES=9, WARM=20000, COLD=100, SAMPLE=100000;
function fixture(api,n) {
    let calls=0,signature=0,mismatches=0;
    const method={id:'bench:method',declaringTypeId:'bench:type',signatureId:'bench:sig',parameters:[{id:'value',type:'number'},{id:'index',type:'number'}]};
    const receiver={};
    const receive=(target,args)=>{const slot=calls%n;if(args.length!==2||args[0]!==7||args[1]!==slot||target!==(slot%2?undefined:receiver))mismatches++;calls++;signature=(Math.imul(signature,31)+args[0]*19+args[1])|0;};
    const instanceMethod={...method,id:'bench:instance'};
    const registry=new api.CallableRegistry([
        {method,kind:'static',aliases:[],invoke:receive},
        {method:instanceMethod,kind:'component',aliases:[],matches:t=>t===receiver,invoke:receive}
    ]);
    registry.attachTarget({kind:'component',id:'bench:receiver',value:receiver,isLive:()=>true});
    const event=new api.SerializableEvent();
    registry.configureEvent(event,{declaration:{version:1,eventId:'bench:event',parameters:[{id:'value',type:'number'}]},bindings:Array.from({length:n},(_,i)=>({listenerId:'row-'+i,enabled:true,target:i%2?{kind:'static',id:'bench:type'}:{kind:'component',id:'bench:receiver'},method:i%2?method:instanceMethod,arguments:[{parameterId:'value',source:'event',eventParameterId:'value'},{parameterId:'index',source:'constant',value:i}]}))});
    return {invoke:()=>event.invoke(7),verify(count){assert.equal(calls,count*n);assert.equal(mismatches,0);assert.equal(signature,expected(count,n));},dispose(){event.dispose();registry.dispose();}};
}
function expected(count,n){let sig=0;for(let i=0;i<count;i++)for(let j=0;j<n;j++)sig=(Math.imul(sig,31)+7*19+j)|0;return sig;}
function stats(samples){const sorted=[...samples].sort((a,b)=>a-b);return {medianNs:sorted[Math.floor(sorted.length/2)],p95Ns:sorted[Math.ceil(sorted.length*.95)-1],samplesNs:samples};}
function cold(api,n){const samples=[];for(let b=0;b<BATCHES;b++){const fixtures=Array.from({length:COLD},()=>fixture(api,n));const t=performance.now();for(const f of fixtures)f.invoke();samples.push((performance.now()-t)*1e6/COLD);for(const f of fixtures){f.verify(1);f.dispose();}}return stats(samples);}
function warm(api,n){const f=fixture(api,n);for(let i=0;i<WARM;i++)f.invoke();const samples=[];for(let b=0;b<BATCHES;b++){const t=performance.now();for(let i=0;i<WARM;i++)f.invoke();samples.push((performance.now()-t)*1e6/WARM);}f.verify(WARM*(BATCHES+1));f.dispose();return stats(samples);}
async function allocation(api,n){
    const f=fixture(api,n);for(let i=0;i<WARM;i++)f.invoke();
    const session=new Session();session.connect();
    const post=(method,params={})=>new Promise((resolve,reject)=>session.post(method,params,(e,v)=>e?reject(e):resolve(v)));
    try{
        // Include collected samples when supported: sampling is an estimate, not exact allocation accounting.
        await post('HeapProfiler.startSampling',{samplingInterval:512,includeObjectsCollectedByMajorGC:true,includeObjectsCollectedByMinorGC:true});
        for(let i=0;i<SAMPLE;i++)f.invoke();
        const {profile}=await post('HeapProfiler.stopSampling');
        const walk=n=>n.selfSize+n.children.reduce((sum,c)=>sum+walk(c),0);
        const bytes=walk(profile.head);
        f.verify(WARM+SAMPLE);return {sampledBytes:bytes,bytesPerInvocation:bytes/SAMPLE,intervalBytes:512,invocations:SAMPLE,mode:'V8 heap sampling including collected objects requested'};
    } finally {session.disconnect();f.dispose();}
}
(async()=>{
    try{
        const old=await make('baseline',true), now=await make('candidate');
        const results=[];
        // Alternate order per listener count, same mixed instance/static workload, validation outside the timer.
        for(const n of sizes){
            const entries={};
            for(const [label,build] of (n%2===0&&n!==8?[['baseline',old],['candidate',now]]:[['candidate',now],['baseline',old]])){
                entries[label]={cold:cold(build.api,n),warm:warm(build.api,n),allocation:await allocation(build.api,n)};
            }
            results.push({listeners:n,...entries});
        }
        const budget={warmRatio:2,warmFloorNs:400,coldRatio:3,coldFloorNs:3000,minifiedRatio:1.6,minifiedExtraBytes:4096,sampleRatio:3,sampleFloorBytesPerInvocation:96};
        const failures=[];
        for(const r of results){
            for(const key of ['cold','warm']){
                const base=r.baseline[key].medianNs, candidate=r.candidate[key].medianNs;
                if(!Number.isFinite(base)||!Number.isFinite(candidate)||candidate>base*budget[key+'Ratio']+budget[key+'FloorNs'])failures.push(key+' '+r.listeners);
            }
            if(r.candidate.allocation.bytesPerInvocation>r.baseline.allocation.bytesPerInvocation*budget.sampleRatio+budget.sampleFloorBytesPerInvocation)failures.push('sample '+r.listeners);
        }
        if(now.bytes>old.bytes*budget.minifiedRatio||now.bytes-old.bytes>budget.minifiedExtraBytes)failures.push('module size');
        const metadata=({api,...rest})=>rest;
        const report={version:1,baselineCommit:baseline,platform:process.platform,arch:process.arch,node:process.version,v8:process.versions.v8,esbuild:esbuild.version,batches:BATCHES,coldInvocationsPerBatch:COLD,warmInvocationsPerBatch:WARM,measurement:'Mixed exact component/static listeners. Cold = first invocation after configure (not process startup); warm = repeated invocation. Allocation sampled separately. Minified standalone registry+event module, not full engine or ZIP.',baseline:metadata(old),candidate:metadata(now),results,budget,failures,status:failures.length?'fail':'pass'};
        const json=JSON.stringify(report,null,2)+'\n';
        process.stdout.write(json);
        if(process.env.COCOS_EV9_REPORT)fs.writeFileSync(process.env.COCOS_EV9_REPORT,json);
        if(failures.length)process.exitCode=1;
    } finally {fs.rmSync(temp,{recursive:true,force:true});}
})().catch(e=>{console.error(e);process.exitCode=1;});
