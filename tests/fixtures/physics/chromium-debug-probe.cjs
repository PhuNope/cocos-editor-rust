'use strict';
// Cross-repository CI fixture only. The runtime modules and Chromium host
// come from the pinned Engine checkout, never a substituted implementation.
// No secret in this fixture, output, stop marker or command-line arguments.
const fs=require('node:fs');
const path=require('node:path');
const {stripTypeScriptTypes}=require('node:module');

function stage(root){
    const base=path.join(root,'cocos/physics-2d/framework');
    const source=name=>stripTypeScriptTypes(fs.readFileSync(path.join(base,name),'utf8'),{mode:'transform'});
    const wire=source('physics-debug-wire.ts');
    const original=source('physics-debug-browser.ts');
    const peer=original.replace("from './physics-debug-wire';","from '/wire.mjs';");
    if(peer===original)throw Error('Unexpected Engine module import');
    const fixture=JSON.parse(fs.readFileSync(path.join(root,'docs/contracts/physics-debug-2d-v1.json'),'utf8'));
    const runtime="import {Physics2DBrowserDebugPeer} from '/peer.mjs';\n"
        +"globalThis.__cocosAcceptPhysicsDebugBootstrap=options=>{const peer=new Physics2DBrowserDebugPeer(options,fetch);"
        +"void(async()=>{try{await peer.send("+JSON.stringify(fixture.frame)+");"
        +"await peer.send("+JSON.stringify({...fixture.frame,lines:[]})+");"
        +"}finally{peer.close();}})();};";
    return {'/':'<!doctype html><meta name="referrer" content="no-referrer"><script type="module" src="/runtime.mjs"></script>',
        '/runtime.mjs':runtime,'/wire.mjs':wire,'/peer.mjs':peer};
}

async function host(root,chrome,marker){
    if(!path.isAbsolute(chrome)||!path.isAbsolute(marker)||fs.existsSync(marker))throw Error('Invalid test host arguments');
    const {run}=require(path.join(root,'scripts/physics/physics-debug-chromium-host.cjs'));
    const controller=new AbortController();
    let requested=false,timedOut=false;
    const poll=setInterval(()=>{
        if(fs.existsSync(marker)){requested=true;controller.abort();}
    },25);
    const timer=setTimeout(()=>{timedOut=true;controller.abort();},20000);
    try{
        await run(process.stdin,chrome,{headless:true,noSandbox:process.env.COCOS_CHROMIUM_NO_SANDBOX==='1',signal:controller.signal});
        if(timedOut||!requested)throw Error('Test host did not stop on request');
    }finally{clearInterval(poll);clearTimeout(timer);}
}

async function main(){
    const [mode,root,chrome,marker]=process.argv.slice(2);
    if(!root||!path.isAbsolute(root))throw Error('Explicit pinned Engine root required');
    if(mode==='--assets'&&process.argv.length===4)process.stdout.write(JSON.stringify(stage(root)));
    else if(mode==='--host'&&process.argv.length===6)await host(root,chrome,marker);
    else throw Error('Invalid test probe arguments');
}
main().catch(()=>{process.exitCode=1;});
