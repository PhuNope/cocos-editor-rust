'use strict';
// Internal staged-output CLI for the Rust service. The caller owns the project
// generation lock. No generated TypeScript is published to the game tree.
const fs=require('node:fs');
const path=require('node:path');
const {analyze}=require('./index.cjs');
const {generateBindings,atomicWrite}=require('./generate.cjs');
const {analyzeCallables}=require('./callable-index.cjs');
const {appendBuiltinEvents}=require('./ev4-builtins.cjs');
const {observeInputs,observeToolInputs}=require('./fingerprint.cjs');
const {captureToolchain,unchanged}=require('./toolchain-receipt.cjs');
const MAX_BYTES=8*1024*1024;
function snapshot(config, idFile, stage, ts, compilerEntry, checkOnly=false,previewOnly=false) {
    const indexFile=path.join(stage,'index.json'), sourceFile=path.join(stage,'bindings.ts.txt');
    const fingerprintFile=path.join(stage,'fingerprint.txt'),toolchainFile=path.join(stage,'toolchain.json');
    const paths=[config,idFile,indexFile,sourceFile,fingerprintFile,toolchainFile].map(p=>path.resolve(p));
    if(new Set(paths).size!==paths.length || !idFile.endsWith('.json')) throw Error('Distinct config, ID and snapshot files required');
    if(!fs.statSync(stage).isDirectory())throw Error('Snapshot directory required');
    if(fs.existsSync(indexFile)||fs.existsSync(sourceFile)||fs.existsSync(fingerprintFile)||fs.existsSync(toolchainFile))throw Error('Snapshot output already exists');
    const toolchain=captureToolchain(ts,compilerEntry,'semantic-v1');
    const observer=observeInputs(ts);
    observeToolInputs(observer,path.dirname(path.resolve(config)),compilerEntry);
    // IDs are intentionally not part of the observation digest: generation may
    // allocate them. Hash the resulting mapping, and verify the input stayed put.
    const priorText=ts.sys.readFile(idFile);
    const previous=priorText===undefined?{}:JSON.parse(priorText);
    if(!previous||typeof previous!=='object'||Array.isArray(previous))throw Error('Invalid ID mapping');
    let eventRuntime=false;
    const index=analyze(ts,path.resolve(config),previous,{bindings:true,system:observer.sys,onEngine:engine=>{eventRuntime=engine.hasEventRuntime;}});
    if(eventRuntime)appendBuiltinEvents(index);
    const hasEvent=s=>s.kind==='event'||[s.key,s.value,s.element].filter(Boolean).some(hasEvent);
    if(index.classes.some(c=>c.fields.some(f=>hasEvent(f.schema)))) {
        index.eventArtifacts=analyzeCallables(ts,path.resolve(config),{system:observer.sys,nativeBuiltins:eventRuntime});
    }
    const source=generateBindings(index,'temp/generated/serialization-bindings.ts');
    const metadata=JSON.stringify(index,null,2)+'\n';
    if(Buffer.byteLength(metadata)>MAX_BYTES||Buffer.byteLength(source)>MAX_BYTES)throw Error('Semantic snapshot exceeds size limit');
    const fingerprint=observer.finish({config:path.resolve(config),index,source,toolchain});
    unchanged(toolchain,captureToolchain(ts,compilerEntry,'semantic-v1'));
    if(ts.sys.readFile(idFile)!==priorText)throw Error('Persistent interface ID mapping changed during analysis');
    if((checkOnly||previewOnly) && JSON.stringify(index.ids)!==JSON.stringify(Object.fromEntries(Object.entries(previous).sort(([a],[b])=>a<b?-1:a>b?1:0))))
        throw Error('Interface ID mapping requires regeneration (run ordinary semantic refresh before EV7 review)');
    fs.writeFileSync(indexFile,metadata,{flag:'wx'});
    fs.writeFileSync(sourceFile,source,{flag:'wx'});
    fs.writeFileSync(fingerprintFile,fingerprint+'\n',{flag:'wx'});
    fs.writeFileSync(toolchainFile,JSON.stringify(toolchain)+'\n',{flag:'wx'});
    // Persist identities only after successful analysis and staging. The caller
    // accepts the snapshot only on successful exit and Rust-side validation.
    if(!checkOnly&&!previewOnly)atomicWrite(path.resolve(idFile),JSON.stringify(index.ids,null,2)+'\n');
}
function main(){
    const [config,idFile,stage,tsModule,mode]=process.argv.slice(2);
    if(!config||!idFile||!stage||!tsModule||!path.isAbsolute(tsModule))throw Error('Usage: node snapshot.cjs <tsconfig.json> <ids.json> <fresh-stage-directory> <absolute-typescript-module>');
    if(mode!==undefined&&mode!=='--check'&&mode!=='--preview')throw Error('Unknown snapshot mode');
    snapshot(config,idFile,stage,require(tsModule),require.resolve(tsModule),mode==='--check',mode==='--preview');
}
module.exports={snapshot};
if(require.main===module){try{main();}catch(e){console.error(e.message);process.exitCode=1;}}
