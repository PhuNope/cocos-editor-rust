'use strict';
// TS7.1a: actual legacy host lane evidence, not a TS7 native compiler or LSP.
// Nothing in this module reads project-provided executable paths or downloads.
const fs=require('node:fs'),path=require('node:path');
const {createHash}=require('node:crypto');
const TS='5.8.3',ESBUILD='0.25.12';
const MAX=256*1024*1024;
function record(role,file){
    file=fs.realpathSync(file);
    const before=fs.lstatSync(file);
    if(!before.isFile()||before.size>MAX)throw Error('Invalid or oversized toolchain artifact: '+role);
    const fd=fs.openSync(file,'r'),hash=createHash('sha256'),buf=Buffer.alloc(64*1024);
    let bytes=0;
    try {
        for(;;){const n=fs.readSync(fd,buf,0,buf.length,null);if(!n)break;bytes+=n;if(bytes>MAX)throw Error('Toolchain artifact exceeds limit');hash.update(buf.subarray(0,n));}
        const after=fs.fstatSync(fd);
        if(bytes!==before.size||after.size!==before.size||after.mtimeMs!==before.mtimeMs||after.ino!==before.ino)throw Error('Toolchain artifact changed: '+role);
    }finally{fs.closeSync(fd);}
    return {role,bytes,sha256:hash.digest('hex')};
}
function pinnedPackage(root,name,version){
    const file=path.join(root,'package.json');
    if(fs.lstatSync(file).size>1024*1024)throw Error('Oversized package metadata');
    const meta=JSON.parse(fs.readFileSync(file,'utf8'));
    if(meta.name!==name||meta.version!==version)throw Error('Expected '+name+' '+version);
    return file;
}
function captureToolchain(ts,compilerEntry,profile,esbuild){
    if(!['semantic-v1','web-generated-v1'].includes(profile))throw Error('Unknown toolchain profile');
    if(ts.version!==TS)throw Error('Expected TypeScript '+TS);
    const api=fs.realpathSync(compilerEntry),tsRoot=path.dirname(path.dirname(api));
    if(api!==fs.realpathSync(path.join(tsRoot,'lib/typescript.js'))||require(api)!==ts)throw Error('TypeScript API entry must be the pinned loaded module');
    const artifacts=[
        record('node',process.execPath),record('typescript-api',api),
        record('typescript-package',pinnedPackage(tsRoot,'typescript',TS)),
        record('typescript-cli',path.join(tsRoot,'bin/tsc')),
        record('typescript-cli-wrapper',path.join(tsRoot,'lib/tsc.js')),
        record('typescript-cli-engine',path.join(tsRoot,'lib/_tsc.js')),
        record('host-package',path.join(__dirname,'package.json')),
        record('host-lock',path.join(__dirname,'package-lock.json')),
        record('receipt-tool',__filename),
    ];
    let emitter=null;
    if(profile==='web-generated-v1'){
        if(!esbuild||esbuild!==require('esbuild')||esbuild.version!==ESBUILD||process.env.ESBUILD_BINARY_PATH)throw Error('Expected installed pinned esbuild '+ESBUILD+' (no binary override)');
        const root=path.dirname(require.resolve('esbuild/package.json')),nativeName='@esbuild/'+process.platform+'-'+process.arch;
        const nativeRoot=path.dirname(require.resolve(nativeName+'/package.json'));
        emitter=ESBUILD;
        artifacts.push(record('esbuild-package',pinnedPackage(root,'esbuild',ESBUILD)),record('esbuild-api',path.join(root,'lib/main.js')),
            record('esbuild-native-package',pinnedPackage(nativeRoot,nativeName,ESBUILD)),
            record('esbuild-native',path.join(nativeRoot,process.platform==='win32'?'esbuild.exe':'bin/esbuild')));
    }
    artifacts.sort((a,b)=>a.role<b.role?-1:a.role>b.role?1:0);
    return {version:1,profile,platform:process.platform,arch:process.arch,nodeVersion:process.version,
        typescriptVersion:TS,esbuildVersion:emitter,artifacts};
}
function unchanged(before,after){if(JSON.stringify(before)!==JSON.stringify(after))throw Error('Host toolchain changed during compilation');}
module.exports={captureToolchain,unchanged};
if(require.main===module){
    try { console.log(JSON.stringify(captureToolchain(require('typescript'),require.resolve('typescript'),'web-generated-v1',require('esbuild')),null,2)); }
    catch(error){console.error(error.message);process.exitCode=1;}
}
