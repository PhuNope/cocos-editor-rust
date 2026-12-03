'use strict';
// Internal staged-output CLI for the Rust service. The caller owns the project
// generation lock. No generated TypeScript is published to the game tree.
const fs=require('node:fs');
const path=require('node:path');
const {analyze}=require('./index.cjs');
const {generateBindings,atomicWrite}=require('./generate.cjs');
const MAX_BYTES=8*1024*1024;
function snapshot(config, idFile, stage, ts) {
    const indexFile=path.join(stage,'index.json'), sourceFile=path.join(stage,'bindings.ts.txt');
    const paths=[config,idFile,indexFile,sourceFile].map(p=>path.resolve(p));
    if(new Set(paths).size!==paths.length || !idFile.endsWith('.json')) throw Error('Distinct config, ID and snapshot files required');
    if(!fs.statSync(stage).isDirectory())throw Error('Snapshot directory required');
    if(fs.existsSync(indexFile)||fs.existsSync(sourceFile))throw Error('Snapshot output already exists');
    const previous=fs.existsSync(idFile)?JSON.parse(fs.readFileSync(idFile,'utf8')):{};
    if(!previous||typeof previous!=='object'||Array.isArray(previous))throw Error('Invalid ID mapping');
    const index=analyze(ts,path.resolve(config),previous,{bindings:true});
    const source=generateBindings(index,'temp/generated/serialization-bindings.ts');
    const metadata=JSON.stringify(index,null,2)+'\n';
    if(Buffer.byteLength(metadata)>MAX_BYTES||Buffer.byteLength(source)>MAX_BYTES)throw Error('Semantic snapshot exceeds size limit');
    fs.writeFileSync(indexFile,metadata,{flag:'wx'});
    fs.writeFileSync(sourceFile,source,{flag:'wx'});
    // Persist identities only after successful analysis and staging. The caller
    // accepts the snapshot only on successful exit and Rust-side validation.
    atomicWrite(path.resolve(idFile),JSON.stringify(index.ids,null,2)+'\n');
}
function main(){
    const [config,idFile,stage,tsModule]=process.argv.slice(2);
    if(!config||!idFile||!stage||!tsModule||!path.isAbsolute(tsModule))throw Error('Usage: node snapshot.cjs <tsconfig.json> <ids.json> <fresh-stage-directory> <absolute-typescript-module>');
    snapshot(config,idFile,stage,require(tsModule));
}
module.exports={snapshot};
if(require.main===module){try{main();}catch(e){console.error(e.message);process.exitCode=1;}}
