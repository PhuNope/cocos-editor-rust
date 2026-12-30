'use strict';
const test=require('node:test'),assert=require('node:assert/strict'),fs=require('node:fs'),os=require('node:os'),path=require('node:path'),{spawn}=require('node:child_process'),ts=require('typescript');
const {analyze}=require('./editor-language.cjs'),{compile,mappings,sourceLocation}=require('./editor-debug.cjs');
const delay=ms=>new Promise(r=>setTimeout(r,ms));
const file=(path,text,editable=true)=>({path,text,editable});
const request=(files,active,position,rename)=>({version:1,file:active,position,files,rename});
test('pinned language service resolves real cross-file hover, completion, definition and rename',()=>{
 const a='export const score = 7;\nexport function calculate(v: number) { return score + v; }';
 const b='import { score, calculate } from "./a";\nconst label = "😀";\nconst result = calculate(score);\n';
 const files=[file('assets/a.ts',a),file('assets/b.ts',b)];
 const r=analyze(ts,request(files,'assets/b.ts',b.lastIndexOf('score')+2,'points'));
 assert.equal(r.diagnostics.length,0);assert.match(r.hover.type,/score/);assert.ok(r.definitions.some(d=>d.path==='assets/a.ts'));assert.ok(r.references.length>=3);
 assert.equal(r.edits.length,1);assert.match(r.edits[0].text,/score as points/);assert.match(r.edits[0].text,/calculate\(points\)/);
 const exported=analyze(ts,request(files,'assets/a.ts',a.indexOf('score')+2,'points'));
 assert.equal(exported.edits.length,2);assert.match(exported.edits.find(e=>e.path==='assets/a.ts').text,/const points/);assert.match(exported.edits.find(e=>e.path==='assets/b.ts').text,/calculate\(points\)/);
 const c='const hero = { Health: 99, Name: "Test" }; hero.';
 const v=analyze(ts,request([file('assets/c.ts',c)],'assets/c.ts',c.length));
 assert.ok(v.completion.some(e=>e.name==='Health'));assert.ok(v.symbols.some(e=>e.label.includes('hero')));
});
test('read-only Cocos declaration and diagnostics do not fabricate modules',()=>{
 const s='import { Node } from "cc";\nconst n: Node = new Node();\nn.missing();';
 const r=analyze(ts,request([file('assets/main.ts',s),file('temp/declarations/cc.d.ts','declare module "cc" { export class Node { name: string; } }',false)],'assets/main.ts',s.indexOf('Node')));
 assert.ok(r.diagnostics.some(d=>d.code===2339));assert.ok(!r.diagnostics.some(d=>d.code===2307));
 assert.throws(()=>analyze(ts,request([file('assets/A.ts','let a=1'),file('assets/a.ts','let a=2')],'assets/A.ts',0)),/ambiguous/);
 assert.throws(()=>analyze(ts,request([file('assets/main.ts',s)],'assets/main.ts',s.indexOf('Node'),'class')),/identifier/);
});
test('source-map decoder maps real generated rows, rejects module execution',()=>{
 const c=compile(ts,'const value: number = 1;\nconst next = value + 2;\n');const rows=mappings(c.map);
 const r=rows.find(x=>x.originalLine===1);assert.equal(sourceLocation(rows,r.generatedLine,r.generatedColumn).line,2);
 assert.throws(()=>compile(ts,'import { Node } from "cc"; new Node();'),/Standalone/);
 assert.throws(()=>compile(ts,'const p = import("x");'),/Standalone/);
});
test('actual owned inspector hits TS line, reads local values, steps, continues and exits', {timeout:20000},async()=>{
 const dir=fs.mkdtempSync(path.join(os.tmpdir(),'cocos-debug-test-'));
 let child;let log='';
 try{
 const source='function calculate(): number {\n  const seed: number = 7;\n  const result: number = seed + 3;\n  return result;\n}\ncalculate();\n';
 fs.writeFileSync(path.join(dir,'request.json'),JSON.stringify({version:1,line:3,source}));
 child=spawn(process.execPath,[path.join(__dirname,'editor-debug.cjs'),dir],{stdio:['ignore','ignore','pipe']});child.stderr.on('data',b=>log+=b);
 async function wait(predicate){for(let i=0;i<250;i++){let r;try{r=JSON.parse(fs.readFileSync(path.join(dir,'report.json'),'utf8'))}catch{}if(r?.state==='failed')throw Error(r.message);if(r&&predicate(r))return r;if(child.exitCode!==null)throw Error('Exited '+child.exitCode+' '+JSON.stringify(r)+' '+log);await delay(40);}throw Error('Timed out '+log+' '+fs.readFileSync(path.join(dir,'report.json'),'utf8'))}
 const first=await wait(r=>r.state==='paused');assert.equal(first.frames[0].line,3);assert.ok(first.locals.some(v=>v.name==='seed'&&v.value==='7'));
 const send=(serial,op)=>{fs.writeFileSync(path.join(dir,'input.tmp'),JSON.stringify({version:1,serial,op}));fs.renameSync(path.join(dir,'input.tmp'),path.join(dir,'command.json'))};
 send(1,'step');const next=await wait(r=>r.state==='paused'&&r.serial===1);assert.equal(next.frames[0].line,4);assert.ok(next.locals.some(v=>v.name==='result'&&v.value==='10'));
 send(2,'continue');await wait(r=>r.state==='finished'&&r.serial===2);
 await new Promise((resolve,reject)=>{if(child.exitCode!==null)resolve();else{child.once('exit',resolve);child.once('error',reject);}});assert.equal(child.exitCode,0);
 }finally{if(child&&child.exitCode===null){child.kill();await new Promise(resolve=>child.once('exit',resolve));}fs.rmSync(dir,{recursive:true,force:true});}
});
