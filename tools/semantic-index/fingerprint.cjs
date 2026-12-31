'use strict';
const path=require('node:path');
const {createHash}=require('node:crypto');
const sha=value=>createHash('sha256').update(value).digest('hex');
const methods=['readFile','fileExists','directoryExists','readDirectory','getDirectories','realpath','getEnvironmentVariable'];

// Record compiler-visible reads and resolution probes, including missing paths.
// Results are hashed; file contents and environment values are not published.
function observeInputs(ts, system = ts.sys) {
    const entries=new Map(), calls=new Map();
    const sys={...system};
    let unstable=false;
    function digest(value) {
        return sha(JSON.stringify(value===undefined?{missing:true}:{value}));
    }
    for(const method of methods) {
        if(typeof system[method]!=='function')continue;
        sys[method]=(...args)=>{
            const result=system[method](...args);
            const key=JSON.stringify([method,args]);
            const hash=digest(result);
            const previous=entries.get(key);
            if(previous!==undefined&&previous!==hash)unstable=true;
            entries.set(key,hash);
            calls.set(key,{method,args});
            return result;
        };
    }
    function observeFile(file) { sys.readFile(file); }
    function finish(extra) {
        if(unstable)throw Error('Compiler inputs changed during semantic analysis');
        const sorted=[...entries].sort(([a],[b])=>a<b?-1:a>b?1:0);
        for(const [key,expected] of sorted) {
            const {method,args}=calls.get(key);
            if(digest(system[method](...args))!==expected)throw Error('Compiler inputs changed during semantic analysis: '+method+' '+String(args[0]));
        }
        return sha(JSON.stringify({version:1,platform:process.platform,arch:process.arch,node:process.version,typescript:ts.version,extra,observations:sorted}));
    }
    return {sys,observeFile,finish};
}
function observeToolInputs(observer, root, compilerEntry) {
    for(const name of ['index.cjs','symbols.cjs','schema.cjs','binding-fields.cjs','generate.cjs','snapshot.cjs','callable-index.cjs','ev4-builtins.cjs','fingerprint.cjs','toolchain-receipt.cjs','package.json','package-lock.json'])
        observer.observeFile(path.join(__dirname,name));
    observer.observeFile(path.join(__dirname,"../../cocos-shared/engine-features/ev4-builtins.json"));
    observer.observeFile(path.join(__dirname,"../../cocos-shared/engine-features/ev4-callables.json"));
    observer.observeFile(compilerEntry);
    for(const name of ['package.json','package-lock.json','npm-shrinkwrap.json','pnpm-lock.yaml','yarn.lock'])
        observer.observeFile(path.join(root,name));
}
module.exports={observeInputs,observeToolInputs};
