// GD15 standalone loopback server. Explicit invocation only, no project code,
// no directory listing or mutable file serving after receipt verification.
import { createServer } from 'node:http';
import { createHash } from 'node:crypto';
import { lstat, readFile, readdir } from 'node:fs/promises';
import { resolve, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawn } from 'node:child_process';
const digest = b => createHash('sha256').update(b).digest('hex');
const fail = msg => { throw new Error(msg); };
const pathOk = p => typeof p==='string' && p.length<=240 && p.split('/').every(s=>/^[a-z0-9][a-z0-9._-]*$/.test(s)&&!s.endsWith('.')&&!/^(con|prn|aux|nul|com[0-9]|lpt[0-9])(?:\.|$)/.test(s));
const MAX_TOTAL=256*1024*1024, MAX_FILE=32*1024*1024;
async function plain(path,limit){
    const stat=await lstat(path);if(!stat.isFile()||stat.isSymbolicLink()||stat.size>limit)fail('Invalid receipt or artifact');
    const b=await readFile(path);if(b.length!==stat.size||b.length>limit)fail('Changed artifact');return b;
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
    return {files,receipt,receiptSha256:digest(raw)};
}
const types={html:'text/html; charset=utf-8',mjs:'text/javascript; charset=utf-8',js:'text/javascript; charset=utf-8',json:'application/json',wasm:'application/wasm',png:'image/png',wav:'audio/wav',bin:'application/octet-stream'};
export async function serveExport(root,expectedReceipt){
    const sealed=await loadExport(root,expectedReceipt);
    const server=createServer((req,res)=>{
        const address=server.address();const host='127.0.0.1:'+address.port;
        const path=req.url==='/'?'index.html':req.url?.slice(1);
        // Literal verified routes only; no decoding, query routing or filesystem lookup.
        if(req.headers.host!==host||!['GET','HEAD'].includes(req.method)||!req.url?.startsWith('/')||!sealed.files.has(path)||['run-web.cmd','export-server.mjs'].includes(path)){
            res.writeHead(404,{'Cache-Control':'no-store'});res.end();return;
        }
        const bytes=sealed.files.get(path);
        res.writeHead(200,{'Content-Type':types[path.split('.').at(-1)]||'application/octet-stream','Content-Length':bytes.length,'Cache-Control':'no-store','X-Content-Type-Options':'nosniff','Referrer-Policy':'no-referrer'});
        res.end(req.method==='HEAD'?undefined:bytes);
    });
    await new Promise((ok,bad)=>{server.once('error',bad);server.listen(0,'127.0.0.1',ok);});
    return {server,url:'http://127.0.0.1:'+server.address().port+'/',receipt:sealed.receipt};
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
