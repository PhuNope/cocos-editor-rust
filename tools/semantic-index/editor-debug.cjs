// Real Node Inspector on the main thread, owned worker controls the pause.
// Explicit standalone trusted TS only, no game-runtime/module claim.
'use strict';
const fs=require('node:fs'),path=require('node:path'),vm=require('node:vm'),{Worker,isMainThread,parentPort,workerData}=require('node:worker_threads');
const URL='cocos-debug://standalone.js';
function compile(ts,source){
 if(ts.version!=='5.8.3')throw Error('Requires TypeScript 5.8.3');
 if(typeof source!=='string'||Buffer.byteLength(source)>512*1024)throw Error('Source size limit');
 const ast=ts.createSourceFile('standalone.ts',source,ts.ScriptTarget.Latest,true);
 if(ts.isExternalModule(ast)||ast.statements.some(s=>ts.isImportDeclaration(s)||ts.isImportEqualsDeclaration(s)||ts.isExportDeclaration(s)||ts.isExportAssignment(s)))throw Error('Standalone debugger does not load modules or Cocos components');
 let forbidden=false;function scan(n){if(ts.isCallExpression(n)&&(n.expression.kind===ts.SyntaxKind.ImportKeyword||(ts.isIdentifier(n.expression)&&n.expression.text==='require')))forbidden=true;ts.forEachChild(n,scan);}scan(ast);if(forbidden)throw Error('Standalone debugger does not load modules');
 const out=ts.transpileModule(source,{fileName:'standalone.ts',reportDiagnostics:true,compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None,sourceMap:true}});
 if(out.diagnostics?.some(d=>d.category===ts.DiagnosticCategory.Error))throw Error(ts.flattenDiagnosticMessageText(out.diagnostics[0].messageText,'\n'));
 return {code:out.outputText.replace(/^\/\/# sourceMappingURL=.*$/m,''),map:JSON.parse(out.sourceMapText)};
}
const digits='ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
function mappings(map){if(map.version!==3||map.sources.length!==1)throw Error('Unexpected source map');let originalLine=0,originalColumn=0,sourceId=0;const out=[];
 function decode(s){const v=[];let value=0,shift=0;for(const c of s){const d=digits.indexOf(c);if(d<0||shift>25)throw Error('Bad source map');value+=(d&31)*2**shift;shift+=5;if(!(d&32)){v.push((value&1)?-(value>>1):(value>>1));value=0;shift=0;}}if(shift)throw Error('Bad source map');return v;}
 for(const [generatedLine,row] of map.mappings.split(';').entries()){let generatedColumn=0;for(const item of row.split(',').filter(Boolean)){const a=decode(item);generatedColumn+=a[0];if(a.length>=4){sourceId+=a[1];originalLine+=a[2];originalColumn+=a[3];if(sourceId!==0||generatedLine<0||generatedColumn<0||originalLine<0||originalColumn<0)throw Error('Bad mapping');out.push({generatedLine,generatedColumn,originalLine,originalColumn});}}}return out;
}
function sourceLocation(rows,line,column){const r=rows.filter(m=>m.generatedLine===line&&m.generatedColumn<=column).at(-1);return r?{line:r.originalLine+1,column:r.originalColumn+1}:null;}
function publish(dir,report){const tmp=path.join(dir,'report.tmp'),dest=path.join(dir,'report.json');fs.writeFileSync(tmp,JSON.stringify(report));fs.renameSync(tmp,dest);}
function worker(){
 const {dir,rows,breakLine}=workerData;const inspector=require('node:inspector'),session=new inspector.Session();session.connectToMainThread();
 const post=(method,params={})=>new Promise((resolve,reject)=>session.post(method,params,(e,v)=>e?reject(e):resolve(v)));
 const hardDeadline=setTimeout(()=>{try{process.kill(process.pid,"SIGTERM");}catch{}},120000);hardDeadline.unref();
 let serial=0,revision=0,paused=false,breakpoint=null,done=false,last={state:'starting',frames:[],locals:[],message:''};
 const emit=(state,fields={})=>{last={...last,...fields,state,version:1,serial,revision:++revision};publish(dir,last)};
 const fail=e=>{if(done)return;done=true;emit('failed',{message:String(e.message||e).slice(0,2048)});try{session.disconnect();}catch{};parentPort.postMessage({kind:'stop'});};
 const scriptIds=new Set();
 session.on('Debugger.scriptParsed',({params:p})=>{if(p.url===URL)scriptIds.add(p.scriptId);});
 session.on('Debugger.paused',async({params:p})=>{try{
  paused=true;const frames=p.callFrames.filter(f=>scriptIds.has(f.location.scriptId)).map(f=>({name:f.functionName||'(top level)',...sourceLocation(rows,f.location.lineNumber,f.location.columnNumber)})).filter(f=>f.line).slice(0,32);
  if(!frames.length){paused=false;await post('Debugger.resume');return;}
  const locals=[];const frame=p.callFrames.find(f=>scriptIds.has(f.location.scriptId));
  for(const s of frame.scopeChain.filter(s=>['local','block','script'].includes(s.type)).slice(0,5)){
   if(!s.object.objectId)continue;const r=await post('Runtime.getProperties',{objectId:s.object.objectId,ownProperties:true,accessorPropertiesOnly:false,generatePreview:false});
   for(const x of r.result||[]){if(!x.value||locals.length>=64)continue;const v=x.value;locals.push({name:x.name.slice(0,100),value:String(v.value??v.unserializableValue??v.description??v.type).slice(0,256)});}
  }
  emit('paused',{frames,locals,message:p.reason,breakpoint});
 }catch(e){fail(e);}});
 (async()=>{try{await post('Debugger.enable');await post('Runtime.enable');const row=rows.find(m=>m.originalLine===breakLine-1);if(!row)throw Error('No generated code on chosen TypeScript line');const result=await post('Debugger.setBreakpointByUrl',{lineNumber:row.generatedLine,columnNumber:row.generatedColumn,url:URL});breakpoint={line:breakLine,id:result.breakpointId};emit('running',{breakpoint});parentPort.postMessage({kind:'ready'});}catch(e){fail(e);}})();
 let busy=false;
 const timer=setInterval(async()=>{if(done||busy)return;let r;try{r=JSON.parse(fs.readFileSync(path.join(dir,'command.json'),'utf8'));}catch{return;}if(r.version!==1||!Number.isSafeInteger(r.serial)||r.serial!==serial+1)return;busy=true;try{serial=r.serial;
  if(r.op==='stop'){done=true;emit('stopped');session.disconnect();clearInterval(timer);parentPort.postMessage({kind:'stop'});return;}
  if(!paused||!['continue','step'].includes(r.op)){emit(last.state,{message:'Command requires paused source'});return;}
  paused=false;emit('running',{frames:[],locals:[],message:''});await post(r.op==='step'?'Debugger.stepOver':'Debugger.resume');
 }catch(e){fail(e);}finally{busy=false;}},30);
 parentPort.on('message',m=>{if(done)return;done=true;clearInterval(timer);emit(m.kind==='error'?'failed':'finished',{message:String(m.message||'Completed').slice(0,2048),frames:[],locals:[]});session.disconnect();parentPort.postMessage({kind:'stop'});});
}
function main(dir){let w;try{
 const req=JSON.parse(fs.readFileSync(path.join(dir,'request.json'),'utf8'));if(req.version!==1||!Number.isInteger(req.line)||req.line<1||req.line>100000)throw Error('Invalid breakpoint');
 const ts=require('typescript'),{code,map}=compile(ts,req.source),rows=mappings(map);
 w=new Worker(__filename,{workerData:{dir,rows,breakLine:req.line}});
 w.on('message',m=>{if(m.kind==='ready'){setImmediate(()=>{try{const c=vm.createContext(Object.create(null),{codeGeneration:{strings:false,wasm:false}});new vm.Script(code,{filename:URL}).runInContext(c);w.postMessage({kind:'done'});}catch(e){w.postMessage({kind:'error',message:String(e.message||e)});}});}else if(m.kind==='stop'){w.terminate().then(()=>process.exit(0));}});
 w.on('error',e=>{publish(dir,{version:1,serial:0,revision:1,state:'failed',message:String(e.message),frames:[],locals:[]});process.exitCode=1;});
 setTimeout(()=>process.exit(2),120000).unref();
 }catch(e){publish(dir,{version:1,serial:0,revision:1,state:'failed',message:String(e.message||e),frames:[],locals:[]});process.exitCode=1;}}
module.exports={compile,mappings,sourceLocation};
if(!isMainThread)worker();else if(require.main===module)main(process.argv[2]);
