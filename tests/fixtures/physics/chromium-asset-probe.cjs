'use strict';
// Credential-free CI only. Explicit navigation avoids dump-dom's implicit
// initial-tab startup. Reuse the pinned private CDP pipe, not the bootstrap
// host or any physics wire code.
const fs=require('node:fs/promises');
const path=require('node:path');
const {spawn}=require('node:child_process');
const {performance}=require('node:perf_hooks');
const {setTimeout:delay}=require('node:timers/promises');

async function main(){
    const [root,chrome,profile,page]=process.argv.slice(2);
    if(process.argv.length!==6||![root,chrome,profile].every(p=>p&&path.isAbsolute(p))
        ||!/^http:\/\/127\.0\.0\.1:[0-9]+\/$/.test(page||'')
        ||!(await fs.stat(chrome)).isFile())throw Error('Invalid asset probe arguments');
    const {ChromiumDebugPipe}=require(path.join(root,'scripts/physics/physics-debug-chromium-pipe.cjs'));
    let child,pipe,exited,phase='spawn';
    try{
        const args=['--headless','--remote-debugging-pipe','--user-data-dir='+profile,
            '--no-first-run','--no-default-browser-check','--disable-background-networking',
            '--disable-dev-shm-usage','--disable-gpu','--no-proxy-server',
            ...(process.env.COCOS_CHROMIUM_NO_SANDBOX==='1'?['--no-sandbox']:[]),'about:blank'];
        child=spawn(chrome,args,{stdio:['ignore','ignore','inherit','pipe','pipe'],windowsHide:true});
        exited=new Promise(resolve=>{
            child.once('exit',(code,signal)=>resolve({code,signal}));
            child.once('error',()=>resolve({code:1,signal:null}));
        });
        pipe=new ChromiumDebugPipe(child.stdio[3],child.stdio[4]);
        const until=performance.now()+8000;
        const remaining=()=>{
            const ms=Math.floor(until-performance.now());
            if(ms<1)throw Error('Asset navigation deadline');
            return Math.min(ms,8000);
        };
        phase='create-target';
        const {targetId}=await pipe.command('Target.createTarget',{url:'about:blank'},undefined,remaining());
        if(typeof targetId!=='string'||!targetId)throw Error('Missing target');
        phase='attach';
        const {sessionId}=await pipe.command('Target.attachToTarget',{targetId,flatten:true},undefined,remaining());
        if(typeof sessionId!=='string'||!sessionId)throw Error('Missing session');
        phase='navigate';
        const navigation=await pipe.command('Page.navigate',{url:page},sessionId,remaining());
        if(navigation.errorText)throw Error('Navigation failed: '+navigation.errorText);
        phase='module-marker';
        const expression='location.href==='+JSON.stringify(page)+'&&document.body?.textContent==="COCOS_PREVIEW_MODULE_READY"';
        while(true){
            const reply=await pipe.command('Runtime.evaluate',{expression,returnByValue:true,silent:true},sessionId,remaining());
            if(!reply.exceptionDetails&&reply.result?.value===true)break;
            await delay(25);
        }
        phase='read-dom';
        const reply=await pipe.command('Runtime.evaluate',{
            expression:'document.documentElement.outerHTML',returnByValue:true,silent:true
        },sessionId,remaining());
        const dom=reply.result?.value;
        if(reply.exceptionDetails||typeof dom!=='string'||Buffer.byteLength(dom)>64*1024
            ||!dom.includes('<body>COCOS_PREVIEW_MODULE_READY</body>'))throw Error('Invalid module DOM');
        process.stdout.write(dom);
        phase='complete';
    }catch(error){
        console.error('Credential-free asset CDP phase:',phase,String(error.message));
        throw error;
    }finally{
        if(child){
            if(pipe&&!pipe.closed){try{await pipe.command('Browser.close',{},undefined,500);}catch{}}
            pipe?.close();
            if(child.exitCode===null&&child.signalCode===null)child.kill();
            // Cancel the losing timeout when the child exits: an otherwise
            // referenced timer keeps the Node probe alive during cleanup.
            const timer=new AbortController();
            try{
                if(!await Promise.race([exited,delay(2000,null,{signal:timer.signal})]))
                    throw Error('Asset Chromium child did not exit');
            }finally{timer.abort();}
        }
    }
}
main().catch(error=>{console.error('Asset probe failed:',String(error.message));process.exitCode=1;});
