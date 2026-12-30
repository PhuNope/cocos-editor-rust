// GD9: immutable, bounded language-service snapshot. No project code, plugins or config execution.
'use strict';
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto');
const MAX=16*1024*1024, MAX_FILE=512*1024;
function validPath(p){return typeof p==='string'&&p.length<=512&&/^(assets|types|temp\/declarations)\//.test(p)&&!p.includes('\\')&&!p.includes(':')&&!p.split('/').some(s=>!s||s==='.'||s==='..')&&/\.(?:[cm]?ts|[cm]?js)$/i.test(p);}
function analyze(ts,req){
 if(ts.version!=='5.8.3')throw Error('Requires TypeScript 5.8.3');
 if(req.version!==1||!Array.isArray(req.files)||req.files.length>512||!validPath(req.file))throw Error('Invalid request');
 const map=new Map(), seen=new Set();let size=0;
 for(const f of req.files){
  if(!validPath(f.path)||typeof f.text!=='string'||typeof f.editable!=='boolean'||seen.has(f.path.toLowerCase()))throw Error('Invalid or ambiguous source path');
  const n=Buffer.byteLength(f.text);if(n>(f.editable?MAX_FILE:4*1024*1024)||(size+=n)>MAX)throw Error('Source snapshot exceeds limit');
  seen.add(f.path.toLowerCase());map.set('/workspace/'+f.path,f);
 }
 const file='/workspace/'+req.file, active=map.get(file);if(!active||!active.editable)throw Error('Active script not in snapshot');
 const pos=req.position;if(!Number.isSafeInteger(pos)||pos<0||pos>active.text.length)throw Error('Invalid UTF-16 offset');
 const base=path.dirname(ts.getDefaultLibFilePath({target:ts.ScriptTarget.ES2022})).replaceAll('\\','/');
 const libPath=f=>{const s=f.replaceAll('\\','/');return s.startsWith(base+'/')&&/^lib\.[\w.-]+\.d\.ts$/.test(s.slice(base.length+1));};
 const text=f=>map.get(f)?.text??(libPath(f)?ts.sys.readFile(f):undefined);
 const options={target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext,moduleResolution:ts.ModuleResolutionKind.Node10,allowJs:true,checkJs:true,experimentalDecorators:true,strict:true,skipLibCheck:true,noEmit:true,types:[]};
 const dirs=new Set(['/workspace']);for(const f of map.keys()){let d=path.posix.dirname(f);while(d!=='/'){dirs.add(d);d=path.posix.dirname(d);}}
 const host={getScriptFileNames:()=>[...map.keys()],getScriptVersion:()=> '1',getScriptSnapshot:f=>{const s=text(f);return s===undefined?undefined:ts.ScriptSnapshot.fromString(s)},getCurrentDirectory:()=>'/workspace',getCompilationSettings:()=>options,getDefaultLibFileName:()=>ts.getDefaultLibFilePath(options).replaceAll('\\','/'),fileExists:f=>text(f)!==undefined,readFile:text,directoryExists:d=>dirs.has(d)||d===base,readDirectory:()=>[],getDirectories:d=>[...dirs].filter(x=>path.posix.dirname(x)===d),useCaseSensitiveFileNames:()=>true};
 const ls=ts.createLanguageService(host);const display=parts=>ts.displayPartsToString(parts||[]).slice(0,4096);
 const location=(f,start,length,label='')=>{if(!map.has(f))return null;const src=ls.getProgram()?.getSourceFile(f);if(!src)return null;const p=src.getLineAndCharacterOfPosition(start);return {path:f.slice(11),start,length,line:p.line+1,column:p.character+1,label:String(label).slice(0,300)}};
 const locations=(xs)=>xs.map(x=>location(x.fileName,x.textSpan.start,x.textSpan.length)).filter(Boolean).slice(0,512);
 try{
  const d=[...ls.getSyntacticDiagnostics(file),...ls.getSemanticDiagnostics(file)].slice(0,256).map(d=>({...location(file,d.start??0,d.length??0),code:d.code,category:ts.DiagnosticCategory[d.category],message:ts.flattenDiagnosticMessageText(d.messageText,'\n').slice(0,3000)}));
  const tree=ls.getNavigationTree(file),symbols=[];
  function walk(n){if(symbols.length>=512)return;if(n.kind!=='script'&&n.spans?.[0])symbols.push(location(file,n.spans[0].start,n.spans[0].length,n.text+' · '+n.kind));for(const c of n.childItems||[])walk(c);}
  walk(tree);
  const q=ls.getQuickInfoAtPosition(file,pos),completion=ls.getCompletionsAtPosition(file,pos,{includeCompletionsForModuleExports:false,includeInsertTextCompletions:true});
  const result={version:1,diagnostics:d,symbols,hover:q?{type:display(q.displayParts),documentation:display(q.documentation)}:null,completion:(completion?.entries||[]).slice(0,160).map(e=>({name:e.name,kind:e.kind,insert:e.insertText??e.name,start:(e.replacementSpan??completion.optionalReplacementSpan)?.start??pos,length:(e.replacementSpan??completion.optionalReplacementSpan)?.length??0})),definitions:locations(ls.getDefinitionAtPosition(file,pos)||[]),references:locations(ls.getReferencesAtPosition(file,pos)||[]),edits:[],renameError:null};
  if(req.rename!==undefined&&req.rename!==null){
   if(typeof req.rename!=='string'||!/^[$_\p{ID_Start}][$_\u200C\u200D\p{ID_Continue}]*$/u.test(req.rename)||req.rename.length>128||ts.createScanner(ts.ScriptTarget.Latest,false,ts.LanguageVariant.Standard,req.rename).scan()!==ts.SyntaxKind.Identifier)throw Error('Invalid identifier');
   const info=ls.getRenameInfo(file,pos,{allowRenameOfImportPath:false});
   if(!info.canRename)result.renameError=info.localizedErrorMessage;
   else{
    const refs=ls.findRenameLocations(file,pos,false,false,true)||[];if(!refs.length||refs.length>4096)throw Error('Rename reference limit');
    const groups=new Map();
    for(const r of refs){if(!map.get(r.fileName)?.editable)throw Error('Rename touches read-only or external source');const group=groups.get(r.fileName)||[];group.push({start:r.textSpan.start,length:r.textSpan.length,text:(r.prefixText||'')+req.rename+(r.suffixText||'')});groups.set(r.fileName,group);}
    for(const [f,changes] of groups){let s=map.get(f).text,end=s.length;for(const c of changes.sort((a,b)=>b.start-a.start)){if(c.start+c.length>end||c.start<0)throw Error('Overlapping rename spans');s=s.slice(0,c.start)+c.text+s.slice(c.start+c.length);end=c.start;}if(Buffer.byteLength(s)>MAX_FILE)throw Error('Renamed source exceeds limit');result.edits.push({path:f.slice(11),text:s,count:changes.length});}
   }
  }
  return result;
 }finally{ls.dispose();}
}
module.exports={analyze,validPath};
if(require.main===module){try{const [input,output]=process.argv.slice(2);if(fs.statSync(input).size>MAX*2)throw Error('Request too large');const req=JSON.parse(fs.readFileSync(input,'utf8'));const r=analyze(require('typescript'),req);const bytes=JSON.stringify(r);if(Buffer.byteLength(bytes)>MAX*2)throw Error('Result too large');fs.writeFileSync(output,bytes,{flag:'wx'});}catch(e){console.error(String(e.message||e));process.exitCode=1;}}
