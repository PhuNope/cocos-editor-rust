'use strict';
// EV2 separate, checked project callable stage. EV5 integrates delivery roots;
// this compiler never rewrites authored files or executes project code.
const fs=require('node:fs'),path=require('node:path'),{createHash}=require('node:crypto');
const {resolveEngineSymbols}=require('./symbols.cjs');
const GENERATED='temp/generated/event-callables.ts';
const ENTRY='temp/generated/event-callable-test-entry.ts';
const MAX_METHODS=4096,MAX_SOURCE=8*1024*1024,MAX_STAGE=32*1024*1024;
const sort=(a,b)=>a<b?-1:a>b?1:0;
const hash=s=>createHash('sha256').update(s).digest('hex');
const id=v=>typeof v==='string'&&/^[A-Za-z0-9_.:@/-]{1,128}$/.test(v);
const label=v=>typeof v==='string'&&v.length>0&&Buffer.byteLength(v)<=512&&!/[\u0000-\u001f\u007f-\u009f]/.test(v);
const generatedId=(prefix,...parts)=>prefix+'_'+hash(JSON.stringify(parts)).slice(0,32);
const lifecycle=new Set(['constructor','onLoad','start','update','lateUpdate','onEnable','onDisable','onDestroy','onRestore','onValidate','reset','__preload','onBeforeSerialize','onAfterDeserialize','destroy','destroyImmediate']);
const scalar=(ts,t)=>(t.flags&ts.TypeFlags.Number)?'number':(t.flags&ts.TypeFlags.String)?'string':(t.flags&ts.TypeFlags.Boolean)?'boolean':undefined;
function readOptions(ts,dec,converter,fail){
 const exp=dec.expression;
 if(!ts.isCallExpression(exp)||exp.arguments.length>1)throw fail(dec,'Event annotation must be a call with literal options');
 if(!exp.arguments.length){if(converter)throw fail(dec,'EventConverter requires an ID');return {};}
 const raw=exp.arguments[0];if(!ts.isObjectLiteralExpression(raw))throw fail(dec,'Expected literal event options');
 const result=Object.create(null);
 for(const p of raw.properties){
  if(!ts.isPropertyAssignment(p)||!(ts.isIdentifier(p.name)||ts.isStringLiteral(p.name)))throw fail(p,'Invalid event option');
  const key=p.name.text;if(Object.hasOwn(result,key)||!(converter?['id']:['id','aliases','parameterIds','pure']).includes(key))throw fail(p,'Unknown or duplicate event option');
  const v=p.initializer;
  if(key==='id'){if(!ts.isStringLiteral(v)||!id(v.text))throw fail(p,'Invalid stable ID');result[key]=v.text;}
  else if(key==='pure'){if(v.kind!==ts.SyntaxKind.TrueKeyword&&v.kind!==ts.SyntaxKind.FalseKeyword)throw fail(p,'pure must be boolean');result[key]=v.kind===ts.SyntaxKind.TrueKeyword;}
  else {if(!ts.isArrayLiteralExpression(v)||v.elements.length>(key==='parameterIds'?4:32)||v.elements.some(e=>!ts.isStringLiteral(e)||!id(e.text)))throw fail(p,'Invalid literal event identity list');result[key]=v.elements.map(e=>e.text);if(new Set(result[key]).size!==result[key].length)throw fail(p,'Duplicate event identities');}
 }
 if(converter&&!result.id)throw fail(dec,'EventConverter requires an ID');
 return result;
}
function compileProgram(ts,config,overlay=new Map(),generated=[],system=ts.sys){
 if(ts.version!=='5.8.3')throw Error('EV2 requires TypeScript 5.8.3');
 const parsed=ts.getParsedCommandLineOfConfigFile(config,{noEmit:true},{...system,onUnRecoverableConfigFileDiagnostic:d=>{throw Error(ts.flattenDiagnosticMessageText(d.messageText,'\n'));}});
 if(!parsed||!(parsed.options.strictNullChecks??parsed.options.strict))throw Error('EV2 requires strictNullChecks');
 const root=path.dirname(config);
 const host=ts.createCompilerHost(parsed.options);
 for(const method of ['readFile','fileExists','directoryExists','readDirectory','getDirectories','realpath','getEnvironmentVariable'])if(typeof system[method]==='function')host[method]=system[method];
 const files=new Map([...overlay,...generated].map(([p,s])=>[path.resolve(root,p),s]));
 const read=host.readFile.bind(host),exists=host.fileExists.bind(host),dirs=host.directoryExists?.bind(host);
 host.readFile=p=>files.get(path.resolve(p))??read(p);
 host.fileExists=p=>files.has(path.resolve(p))||exists(p);
 host.directoryExists=p=>Array.from(files.keys()).some(f=>f.startsWith(path.resolve(p)+path.sep))||!!dirs?.(p);
 host.getSourceFile=(p,languageVersion,onError)=>{const s=host.readFile(p);if(s===undefined){onError?.('Cannot read '+p);return undefined;}return ts.createSourceFile(p,s,languageVersion,true);};
 const program=ts.createProgram([...parsed.fileNames,...generated.map(([p])=>path.resolve(root,p))],parsed.options,host);
 const issues=[...parsed.errors,...ts.getPreEmitDiagnostics(program)].filter(d=>d.category===ts.DiagnosticCategory.Error);
 if(issues.length)throw Error('EV2 TypeScript diagnostic: '+issues.map(d=>ts.flattenDiagnosticMessageText(d.messageText,'\n')).slice(0,12).join('\n'));
 return program;
}
function analyzeProgramCallables(ts,root,program,{system=ts.sys,nativeBuiltins=false,runtimeIds}={}){
 root=fs.realpathSync(path.resolve(root));const checker=program.getTypeChecker(),engine=resolveEngineSymbols(ts,program,checker);
 if(system.fileExists(path.join(root,GENERATED))||program.getSourceFile(path.join(root,GENERATED)))throw Error('Reserved callable generated path already exists');
 const rel=f=>path.relative(root,f).split(path.sep).join('/');
 const fail=(n,msg)=>{const f=n.getSourceFile(),p=f.getLineAndCharacterOfPosition(n.getStart());return Error(rel(f.fileName)+':'+(p.line+1)+':'+(p.character+1)+': '+msg);};
 const mod=(n,kind)=>!!n.modifiers?.some(m=>m.kind===kind);
 const files=program.getSourceFiles().filter(f=>{
  if(f.isDeclarationFile||program.isSourceFileFromExternalLibrary(f))return false;
  const p=rel(f.fileName);if(!p.startsWith('assets/')||!p.endsWith('.ts')||p.split('/').includes('editor')||p.split('/').includes('node_modules'))return false;
  if(runtimeIds&&!runtimeIds.has(p))return false;
  // TS sys.realpath may return a Windows extended-length/normalized alias
  // different from Node's canonical path. Observe it, but compare the same
  // physical resolver used for the root and preserve symlink rejection.
  if(system.realpath)system.realpath(f.fileName);
  const canonical=fs.realpathSync(path.resolve(f.fileName));
  const fold=x=>process.platform==='win32'||system.useCaseSensitiveFileNames===false?path.resolve(x).toLowerCase():path.resolve(x);
  if(fold(canonical)!==fold(f.fileName)||Buffer.byteLength(p)>1024)throw Error('Callable source must be canonical/bounded: '+p);
  for(let d=path.dirname(canonical);fold(d)!==fold(root);d=path.dirname(d)){if(system.fileExists(path.join(d,'.editor-only')))return false;if(d===path.dirname(d))throw Error('Callable source escapes project');}
  return true;
 }).sort((a,b)=>sort(rel(a.fileName),rel(b.fileName)));
 const classes=new Map(),bySymbol=new Map(),types=[],methods=[],converters=[],events=[],inserts=new Map(),captures=new Map();
 const methodIds=new Set(),aliasIds=new Set(),converterIds=new Set(['ev2:bool-to-string','ev2:number-to-string']);
 for(const f of files){
  if(Buffer.byteLength(f.text)>MAX_SOURCE)throw Error('Callable source exceeds byte budget');
  captures.set(rel(f.fileName),hash(f.text));
  for(const n of f.statements){
   if(!ts.isClassDeclaration(n))continue;
   const decorators=engine.matchingDecorators(n,'ccclass');if(decorators.length>1)throw fail(n,'Duplicate ccclass decorator');const dec=decorators[0];
   const explicit=n.members.some(m=>engine.matchesDecorator(m,'EventListener')||engine.matchesDecorator(m,'EventConverter'));
   if(!dec){if(explicit)throw fail(n,'Explicit callable requires stable ccclass ID');continue;}
   const arg=ts.isCallExpression(dec.expression)&&dec.expression.arguments[0];
   if(!arg||!ts.isStringLiteral(arg)||!id(arg.text))throw fail(n,'Callable ccclass requires stable scalar ID');
   if(classes.has(arg.text)||classes.size>=MAX_METHODS)throw fail(n,'Duplicate callable declaring class ID or class quota');
   const info={id:arg.text,node:n,file:rel(f.fileName),name:n.name?.text,kind:engine.category(n.name&&checker.getSymbolAtLocation(n.name)),eligible:!!n.name&&label(n.name.text)&&mod(n,ts.SyntaxKind.ExportKeyword)&&!mod(n,ts.SyntaxKind.DefaultKeyword)&&!n.typeParameters?.length};
   if(info.kind!=='component'&&info.kind!=='scriptable')info.kind='plain';
   classes.set(info.id,info);if(n.name)bySymbol.set(checker.getSymbolAtLocation(n.name),info);
   if(explicit&&!info.eligible)throw fail(n,'Explicit callable needs named exported non-generic class');
  }
 }
 function bases(n,seen=new Set()){
  if(seen.has(n))return [];seen.add(n);const out=new Set();
  for(const h of n.heritageClauses||[])if(h.token===ts.SyntaxKind.ExtendsKeyword)for(const t of h.types){
   const sym=checker.getTypeAtLocation(t).getSymbol(),base=bySymbol.get(sym);
   if(base?.eligible)out.add(base.id);
   for(const d of sym?.declarations||[])if(ts.isClassDeclaration(d))for(const i of bases(d,seen))out.add(i);
  }return [...out].sort(sort);
 }
 function identity(c,kind,member,token){return generatedId('evm',c.id,kind,member,token);}
 function bridge(c,n,member,name,kind,params,returnKind,bridgeName){
  const receiver=kind==='static'?c.name:c.name+'.prototype',cast=kind==='static'?c.name:'target as '+c.name;
  const args=params.map((p,i)=>'args['+i+'] as '+p.type).join(', ');
  const get=member==='setter'?'Object.getOwnPropertyDescriptor('+receiver+', '+JSON.stringify(name)+')?.set':receiver+'['+JSON.stringify(name)+']';
  const ret=returnKind==='void'?'void':returnKind;
  return '\n    /** EV2 generated bridge, not authored API. */\n    public static '+bridgeName+'(): (target: object | undefined, args: readonly (boolean|number|string)[]) => '+ret+' {\n        const callable = '+get+';\n        if (typeof callable !== "function") throw new Error("EV2 generated member unavailable");\n        return (target, args) => '+(ret==='void'?'void ':'')+'callable.call('+cast+(args?', '+args:'')+');\n    }\n';
 }
 const rows=[];
 for(const c of [...classes.values()].sort((a,b)=>sort(a.id,b.id))){
  if(!c.eligible)continue;
  types.push({id:c.id,kind:c.kind,file:c.file,name:c.name,baseIds:bases(c.node)});
  for(const n of c.node.members){
   if(!ts.isPropertyDeclaration(n)||mod(n,ts.SyntaxKind.StaticKeyword)||!n.name||!(ts.isIdentifier(n.name)||ts.isStringLiteral(n.name)))continue;
   const type=checker.getTypeAtLocation(n);
   if(!engine.isEvent(type.getSymbol()))continue;
   const tuple=checker.getTypeArguments(type)[0];
   // Runtime-only events remain legal. Only persist the exact EV1 scalar tuple subset.
   if(!tuple||!checker.isTupleType(tuple))continue;
   const args=checker.getTypeArguments(tuple),flags=tuple.target.elementFlags||[];
   if(args.length>4||flags.some(f=>f&(ts.ElementFlags.Optional|ts.ElementFlags.Rest|ts.ElementFlags.Variadic)))continue;
   const scalarTypes=args.map(t=>scalar(ts,t));if(scalarTypes.some(t=>!t))continue;
   if(!label(n.name.text))continue;
   const eventId=generatedId('eve',c.id,n.name.text);
   const labels=args.map((_,i)=>tuple.target.labeledElementDeclarations?.[i]?.name?.getText()||'arg'+i);
   if(labels.some(x=>!label(x)))continue;
   if(events.length>=MAX_METHODS)throw fail(n,'Event declaration quota exceeded');
   events.push({declaringTypeId:c.id,file:c.file,name:n.name.text,parameterNames:labels,declaration:{version:1,eventId,parameters:scalarTypes.map((type,i)=>({id:generatedId('evp',eventId,labels[i]),type}))}});
  }
  const names=new Map();
  for(const n of c.node.members){
   const name=n.name&&(ts.isIdentifier(n.name)||ts.isStringLiteral(n.name))?n.name.text:undefined;
   if(name&&ts.isMethodDeclaration(n)){const k=(mod(n,ts.SyntaxKind.StaticKeyword)?'s:':'i:')+name;names.set(k,(names.get(k)||0)+1);}
  }
  let insertion='';
  for(const n of c.node.members){
   const exposures=engine.matchingDecorators(n,'EventListener'),conversions=engine.matchingDecorators(n,'EventConverter');
   if(exposures.length>1||conversions.length>1)throw fail(n,'Duplicate event annotation');
   const expose=exposures[0],conv=conversions[0],explicit=!!(expose||conv);
   if(expose&&conv)throw fail(n,'Method cannot be both listener and converter');
   const member=ts.isMethodDeclaration(n)?'method':ts.isSetAccessorDeclaration(n)?'setter':undefined;
   if(!member){if(explicit)throw fail(n,'Only methods and explicitly exposed setters are supported');continue;}
   const opts=explicit?readOptions(ts,expose||conv,!!conv,fail):{};
   if(opts.pure||ts.getJSDocTags(n).some(t=>t.tagName.text==='pure'))continue;
   const access=mod(n,ts.SyntaxKind.PrivateKeyword)?'private':mod(n,ts.SyntaxKind.ProtectedKeyword)?'protected':'public';
   const static_=mod(n,ts.SyntaxKind.StaticKeyword),kind=static_?'static':c.kind;
   if(!explicit&&(access!=='public'||member==='setter'||kind==='plain'))continue;
   const name=n.name&&(ts.isIdentifier(n.name)||ts.isStringLiteral(n.name))?n.name.text:undefined;
   const reject=message=>{if(explicit)throw fail(n,message);return true;};
   if(!label(name)||name.startsWith('__cocosEventCallable_')||['__proto__','prototype'].includes(name)){if(reject('Unsupported/private/computed method name'))continue;}
   if(lifecycle.has(name)){if(reject('Lifecycle methods are not event callables'))continue;}
   if(!n.body||mod(n,ts.SyntaxKind.AbstractKeyword)||n.asteriskToken||mod(n,ts.SyntaxKind.AsyncKeyword)){if(reject('Abstract, missing-body, generator or async method'))continue;}
   if(kind==='plain'){if(reject('Instance callable requires Component or ScriptableObject'))continue;}
   if(n.typeParameters?.length){if(reject('Generic method is unsupported'))continue;}
   if(member==='method'&&names.get((static_?'s:':'i:')+name)!==1){if(reject('Overloaded method is ambiguous'))continue;}
   if(conv&&(!static_||member!=='method'))throw fail(n,'Converter must be a static method');
   if(n.parameters.length>4||n.parameters.some(p=>p.questionToken||p.initializer||p.dotDotDotToken||!ts.isIdentifier(p.name)||p.name.text==='this')){if(reject('Optional, default, rest, destructured or more than four parameters unsupported'))continue;}
   const params=n.parameters.map(p=>({name:p.name.text,type:scalar(ts,checker.getTypeAtLocation(p))}));
   if(params.some(p=>!p.type||!label(p.name))){if(reject('Parameter must be exact nonnullable scalar'))continue;}
   const signature=checker.getSignatureFromDeclaration(n);
   const result=signature&&checker.getReturnTypeOfSignature(signature);
   const ret=member==='setter'||result?.flags===ts.TypeFlags.Void?'void':result&&scalar(ts,result);
   if(!ret||(!explicit&&ret!=='void')){if(reject('Unsupported return type; nonvoid requires explicit exposure'))continue;}
   if(conv&&(params.length!==1||ret==='void'))throw fail(n,'Converter must take one scalar and return one scalar');
   if(opts.parameterIds&&opts.parameterIds.length!==params.length)throw fail(n,'parameterIds arity mismatch');
   const token=opts.id||name;
   const methodId=conv?opts.id:identity(c,kind,member,token);
   const bridgeName='__cocosEventCallable_'+hash(JSON.stringify([c.id,kind,member,methodId,!!conv])).slice(0,26);
   if(checker.getTypeAtLocation(c.node.name).getProperty(bridgeName)||c.node.members.some(m=>m.name?.text===bridgeName))throw fail(n,'Generated bridge collision');
   const parameters=params.map((p,i)=>({id:generatedId('evp',methodId,opts.parameterIds?.[i]||p.name),type:p.type}));
   if(conv){
    if(converterIds.has(methodId)||converters.length>=256)throw fail(n,'Duplicate converter ID or quota');
    converterIds.add(methodId);converters.push({id:methodId,from:params[0].type,to:ret,declaringTypeId:c.id,file:c.file,className:c.name,name});
    rows.push({c,bridgeName,converter:converters.at(-1)});
   } else {
    if(methodIds.has(methodId)||aliasIds.has(methodId)||methods.length>=MAX_METHODS)throw fail(n,'Duplicate callable method identity or quota');
    methodIds.add(methodId);
    const aliases=(opts.aliases||[]).map(a=>identity(c,kind,member,a)).sort(sort);
    for(const a of aliases){if(methodIds.has(a)||aliasIds.has(a)||aliasIds.size>=16384)throw fail(n,'Duplicate or ambiguous callable alias');aliasIds.add(a);}
    const signatureId=generatedId('evs',parameters.map(p=>[p.id,p.type]),ret);
    const method={id:methodId,declaringTypeId:c.id,signatureId,parameters};
    const row={method,kind,aliases,file:c.file,className:c.name,name,member,access,exposure:explicit?'explicit':'public',returnType:ret,parameterNames:params.map(p=>p.name)};
    methods.push(row);rows.push({c,bridgeName,row});
   }
   insertion+=bridge(c,n,member,name,kind,params,conv?ret:'void',bridgeName);
  }
  if(insertion){const list=inserts.get(c.file)||[];list.push({end:c.node.end-1,text:insertion});inserts.set(c.file,list);}
 }
 if(nativeBuiltins){
  const built=require('./ev4-builtins.cjs').nativeCallableRows();
  if(built.types.some(c=>classes.has(c.id))||built.methods.some(m=>methodIds.has(m.method.id)||aliasIds.has(m.method.id)))throw Error('EV4 reserved native callable identity');
  types.push(...built.types);methods.push(...built.methods);
 }
 const catalog={version:1,typescript:'5.8.3',types:types.sort((a,b)=>sort(a.id,b.id)),methods:methods.sort((a,b)=>sort(a.method.id,b.method.id)),converters:converters.sort((a,b)=>sort(a.id,b.id)),events:events.sort((a,b)=>sort(a.declaration.eventId,b.declaration.eventId))};
 const overlays=[];
 for(const f of files){const file=rel(f.fileName),edits=inserts.get(file);if(!edits)continue;let source=f.text;
  for(const e of edits.sort((a,b)=>b.end-a.end))source=source.slice(0,e.end)+e.text+source.slice(e.end);
  if(Buffer.byteLength(source)>MAX_SOURCE)throw Error('Callable overlay exceeds budget');
  overlays.push({file,sourceSha256:captures.get(file),source});
 }
 const classesUsed=[...new Set(rows.map(r=>r.c))].sort((a,b)=>sort(a.id,b.id));
 const imports=new Map(classesUsed.map((c,i)=>[c,'C'+i]));
 const lines=['// EV2 generated callable registry, not authored source.',"import { CallableRegistry } from 'cc';"];
 for(const [c,alias] of imports){let spec=path.posix.relative(path.posix.dirname(GENERATED),c.file.slice(0,-3));if(!spec.startsWith('.'))spec='./'+spec;lines.push('import { '+c.name+' as '+alias+' } from '+JSON.stringify(spec)+';');}
 if(nativeBuiltins)lines.push("import type { EventCallableDefinition } from 'cc';");
 lines.push(nativeBuiltins?'export function createCallableRegistry(native: readonly EventCallableDefinition[] = []): CallableRegistry {':'export function createCallableRegistry(): CallableRegistry {');
 const converterRows=rows.filter(r=>r.converter).sort((a,b)=>sort(a.converter.id,b.converter.id));
 converterRows.forEach((r,i)=>lines.push('    const convert'+i+' = '+imports.get(r.c)+'.'+r.bridgeName+'();'));
 lines.push('    return new CallableRegistry([');
 if(nativeBuiltins)lines.push('        ...native,');
 for(const r of rows.filter(r=>r.row).sort((a,b)=>sort(a.row.method.id,b.row.method.id))){const {method,kind,aliases}=r.row,alias=imports.get(r.c);
  lines.push('        {method:'+JSON.stringify(method)+',kind:'+JSON.stringify(kind)+',aliases:'+JSON.stringify(aliases)+(kind==='static'?'':',matches: target => target instanceof '+alias)+',invoke:'+alias+'.'+r.bridgeName+'()},');
 }
 lines.push('    ], [');
 for(const [i,r] of converterRows.entries()){const {id,from,to}=r.converter;lines.push('        {id:'+JSON.stringify(id)+',from:'+JSON.stringify(from)+',to:'+JSON.stringify(to)+',convert: value => convert'+i+'(undefined, [value])},');}
 lines.push('    ]);','}','','');
 const registry={file:GENERATED,source:lines.join('\n')};
 if(Buffer.byteLength(JSON.stringify(catalog,null,2)+'\n')>MAX_SOURCE)throw Error('Callable catalog exceeds 8 MiB');
 if(Buffer.byteLength(JSON.stringify({catalog,overlays,registry}))>MAX_STAGE)throw Error('Callable stage byte budget exceeded');
 // The caller checks generated modules in its exact target compiler graph.
 // Compare exact captured source text after discovery and generation.
 for(const [file,sha] of captures){if(hash(system.readFile(path.join(root,file))??'')!==sha)throw Error('Callable source changed during generation: '+file);}
 return {catalog,overlays,registry};
}
function analyzeCallables(ts,config,{system=ts.sys,nativeBuiltins=false}={}){
 config=fs.realpathSync(config);const root=path.dirname(config),program=compileProgram(ts,config,new Map(),[],system);
 const captured=analyzeProgramCallables(ts,root,program,{system,nativeBuiltins});
 compileProgram(ts,config,new Map(captured.overlays.map(o=>[o.file,o.source])),[[captured.registry.file,captured.registry.source]],system);
 for(const o of captured.overlays)if(hash(system.readFile(path.join(root,o.file))??'')!==o.sourceSha256)throw Error('Callable source changed during generation: '+o.file);
 return captured;
}
function stageCallables(ts,config,stage){
 config=fs.realpathSync(config);stage=fs.realpathSync(stage);const root=path.dirname(config);
 const relative=path.relative(root,stage);if(!relative||(!relative.startsWith('..'+path.sep)&&relative!=='..'&&!path.isAbsolute(relative)))throw Error('Callable stage must be outside project');
 if(!fs.statSync(stage).isDirectory()||fs.readdirSync(stage).length)throw Error('Callable stage must be empty');
 const a=analyzeCallables(ts,config),files={'callables.json':JSON.stringify(a.catalog,null,2)+'\n','overlays.json':JSON.stringify(a.overlays)+'\n','event-callables.ts.txt':a.registry.source};
 const manifest={version:1,profile:'ev2-callable-stage-v1',artifacts:Object.entries(files).map(([name,body])=>({name,bytes:Buffer.byteLength(body),sha256:hash(body)}))};
 const written=[];
 try{for(const [name,body] of Object.entries({...files,'manifest.json':JSON.stringify(manifest,null,2)+'\n'})){fs.writeFileSync(path.join(stage,name),body,{flag:'wx'});written.push(name);}}catch(e){for(const name of written.reverse())fs.rmSync(path.join(stage,name),{force:true});throw e;}
 return a;
}
// Explicit qualification helper for generated fixture. Production module root
// discovery, bundling and deployment are EV5, not activated by this helper.
async function bundleCallableFixture(esbuild,root,a,{externalCc=true,entrySource,extraModules=[]}={}){
 const map=new Map([...a.overlays.map(o=>[path.resolve(root,o.file),o.source]),[path.resolve(root,a.registry.file),a.registry.source],...extraModules.map(([file,source])=>[path.resolve(root,file),source]),[path.resolve(root,ENTRY),entrySource||"export { createCallableRegistry } from './event-callables';"]]);
 const plugin={name:'ev2-fixture-overlay',setup(build){
  build.onResolve({filter:/^cc$/},()=>externalCc?{path:'cc',external:true}:{path:path.resolve(root,'node_modules/cc/index.ts')});
  build.onResolve({filter:/./},args=>{
   if(args.kind==='entry-point'&&map.has(path.resolve(args.path)))return {path:path.resolve(args.path),namespace:'ev2-overlay'};
   if(args.path.startsWith('.')){const resolved=path.resolve(args.resolveDir,args.path);const file=[resolved,resolved+'.ts'].find(f=>map.has(f));if(file)return {path:file,namespace:'ev2-overlay'};}
   return undefined;
  });
  build.onLoad({filter:/.*/,namespace:'ev2-overlay'},args=>({contents:map.get(args.path),loader:'ts',resolveDir:path.dirname(args.path)}));
 }};
 // Check qualification entry too (real authored module + legal generated code).
 compileProgram(require('typescript'),path.join(root,'tsconfig.json'),new Map(a.overlays.map(o=>[o.file,o.source])),[[a.registry.file,a.registry.source],...extraModules,[ENTRY,map.get(path.resolve(root,ENTRY))]]);
 const result=await esbuild.build({absWorkingDir:root,entryPoints:[path.resolve(root,ENTRY)],bundle:true,write:false,format:externalCc?'esm':'cjs',platform:externalCc?'browser':'node',target:'es2020',tsconfigRaw:{compilerOptions:{experimentalDecorators:true,useDefineForClassFields:false}},plugins:[plugin],logLevel:'silent'});
 if(result.warnings.length||result.outputFiles.length!==1)throw Error('Invalid EV2 fixture bundle');
 return result.outputFiles[0].text;
}
module.exports={analyzeCallables,analyzeProgramCallables,stageCallables,bundleCallableFixture};
if(require.main===module){try{const [config,stage]=process.argv.slice(2);if(!config||!stage)throw Error('Usage: node callable-index.cjs <tsconfig> <empty-external-stage>');const a=stageCallables(require('typescript'),config,stage);console.log('EV2 indexed '+a.catalog.methods.length+' callable methods');}catch(e){console.error(e.message);process.exitCode=1;}}
