'use strict';
const fs = require('node:fs');
const path = require('node:path');
const { randomUUID } = require('node:crypto');
const { createSchemaReader } = require('./schema.cjs');
const { resolveEngineSymbols } = require('./symbols.cjs');
const { collectBindingFields } = require('./binding-fields.cjs');
const VERSION = '5.8.3';
const sort = (a,b) => a < b ? -1 : a > b ? 1 : 0;

function analyze(ts, config, previous = {}, { bindings = false, system = ts.sys, onEngine } = {}) {
    if (ts.version !== VERSION) throw Error(`Expected TypeScript ${VERSION}, got ${ts.version}`);
    const root = path.dirname(path.resolve(config));
    const read = ts.readConfigFile(config, system.readFile);
    const format = ds => ts.formatDiagnosticsWithColorAndContext(ds, {
        getCanonicalFileName: f=>f, getCurrentDirectory:()=>root, getNewLine:()=> '\n',
    });
    if (read.error) throw Error(format([read.error]));
    const parsed = ts.parseJsonConfigFileContent(read.config, system, root, {noEmit:true}, config);
    if (!(parsed.options.strictNullChecks ?? parsed.options.strict)) throw Error("Semantic index requires strictNullChecks to preserve nullable types");
    const generated = path.join(root,'temp/generated/serialization-bindings.ts');
    const rootNames = bindings ? parsed.fileNames.filter(f=>path.resolve(f)!==generated) : parsed.fileNames;
    const host = ts.createCompilerHost(parsed.options);
    for(const method of ['readFile','fileExists','directoryExists','readDirectory','getDirectories','realpath','getEnvironmentVariable'])
        if(typeof system[method]==='function')host[method]=system[method];
    const program = ts.createProgram(rootNames, parsed.options, host);
    if (bindings && program.getSourceFile(generated)) throw Error('Generated binding module must be imported by a separate bootstrap after generation');
    const errors = [...parsed.errors, ...ts.getPreEmitDiagnostics(program)].filter(d=>d.category===ts.DiagnosticCategory.Error);
    if (errors.length) throw Error(format(errors));
    return indexCheckedProgram(ts, program, root, previous, {bindings,onEngine});
}

// Reuse an already checked Program. Target builds must not silently create a
// second Program using a different compiler profile or unprepared source.
function indexCheckedProgram(ts, program, root, previous = {}, {bindings = false, system, assetsOnly = false,onEngine} = {}) {
    if (ts.version !== VERSION) throw Error('Expected TypeScript ' + VERSION);
    if (!previous || typeof previous !== 'object' || Array.isArray(previous)) throw Error('Invalid ID mapping');
    if (!(program.getCompilerOptions().strictNullChecks ?? program.getCompilerOptions().strict)) throw Error('Semantic index requires strictNullChecks');
    const canonical = file => path.resolve(system?.realpath ? system.realpath(path.resolve(file)) : file);
    root = canonical(root);
    const checker = program.getTypeChecker();
    const ids = new Map(Object.entries(previous));
    const used = new Set();
    for (const [key,id] of ids) {
        if (!key || typeof id!=='string' || !/^if_[0-9a-f-]{36}$/.test(id) || used.has(id)) throw Error('Invalid or duplicate persistent interface ID: '+key);
        used.add(id);
    }
    const relative = file=>path.relative(root,canonical(file)).split(path.sep).join('/');
    const files = program.getSourceFiles().filter(f=>{
        const rel=relative(f.fileName);
        return (!assetsOnly || rel.startsWith('assets/')) && !f.isDeclarationFile && !program.isSourceFileFromExternalLibrary(f) && !rel.startsWith('../') && !path.isAbsolute(rel) && !rel.split('/').includes('node_modules');
    }).sort((a,b)=>sort(relative(a.fileName),relative(b.fileName)));
    const interfaces = new Map(), classes = [], classIds = new Set(), warnings=[];
    const symbol = n=>{ const s=checker.getSymbolAtLocation(n); return s && s.flags&ts.SymbolFlags.Alias ? checker.getAliasedSymbol(s) : s; };
    const fail = (n,msg)=>{const f=n.getSourceFile(), pos=f.getLineAndCharacterOfPosition(n.getStart());throw Error(`${relative(f.fileName)}:${pos.line+1}:${pos.character+1}: ${msg}`);};
    const engine = resolveEngineSymbols(ts, program, checker);
    if(onEngine)onEngine(engine);
    const decorator = engine.matchesDecorator;
    for (const f of files) for (const n of f.statements) {
        if (!ts.isInterfaceDeclaration(n)) continue;
        const sym=symbol(n.name);
        if (!sym || interfaces.has(sym)) continue;
        if ((sym.declarations||[]).length!==1) fail(n,'Merged interface declarations are not supported yet');
        const key=relative(f.fileName)+'#'+n.name.text;
        if (!ids.has(key)) ids.set(key,'if_'+randomUUID());
        interfaces.set(sym,{id:ids.get(key),key,name:n.name.text});
    }
    function implemented(n, seen=new Set(), result=new Set()) {
        if(seen.has(n)) return result;
        seen.add(n);
        for(const clause of n.heritageClauses||[]) for(const h of clause.types){
            const type=checker.getTypeAtLocation(h), sym=type.getSymbol();
            if(interfaces.has(sym)) result.add(interfaces.get(sym).id);
            for(const decl of sym?.declarations||[]) if(ts.isClassDeclaration(decl)||ts.isInterfaceDeclaration(decl)) implemented(decl,seen,result);
        }
        return result;
    }
    // Register all class IDs first so forward references can resolve.
    const registered=new Map(), declarations=[];
    for(const f of files) for(const n of f.statements){
        if(!ts.isClassDeclaration(n))continue;
        const dec=decorator(n,'ccclass');
        if(!dec)continue;
        const arg=ts.isCallExpression(dec.expression)&&dec.expression.arguments[0];
        if(!arg || !ts.isStringLiteral(arg) || !arg.text) fail(n,'ccclass requires an explicit stable string ID');
        if(classIds.has(arg.text)) fail(n,'Duplicate ccclass ID: '+arg.text);
        classIds.add(arg.text);
        const sym=n.name && symbol(n.name);
        const category=engine.category(sym);
        const abstract=!!n.modifiers?.some(m=>m.kind===ts.SyntaxKind.AbstractKeyword);
        const serializable=category==='plain' && engine.serializable(sym);
        const signatures=sym?checker.getTypeOfSymbolAtLocation(sym,n).getConstructSignatures():[];
        const defaultConstructible=signatures.some(sig=>sig.parameters.every(p=>p.flags&ts.SymbolFlags.Optional || p.valueDeclaration?.initializer || p.valueDeclaration?.dotDotDotToken) && (!bindings || !sig.declaration?.modifiers?.some(m=>[ts.SyntaxKind.PrivateKeyword,ts.SyntaxKind.ProtectedKeyword].includes(m.kind)))) &&
            !n.members.some(m=>ts.isConstructorDeclaration(m)&&m.modifiers?.some(x=>[ts.SyntaxKind.PrivateKeyword,ts.SyntaxKind.ProtectedKeyword].includes(x.kind)));
        const info={classId:arg.text,abstract,category,serializable,managedEligible:serializable&&!abstract&&!n.typeParameters?.length&&defaultConstructible};
        if(n.name)registered.set(symbol(n.name),info);
        declarations.push({f,n,info});
    }
    function baseIds(n,seen=new Set()) {
        if(seen.has(n))return [];
        seen.add(n);
        const result=new Set();
        for(const clause of n.heritageClauses||[])if(clause.token===ts.SyntaxKind.ExtendsKeyword)for(const h of clause.types){
            const sym=checker.getTypeAtLocation(h).getSymbol();
            const info=registered.get(sym);
            if(info)result.add(info.classId);
            for(const d of sym?.declarations||[])if(ts.isClassDeclaration(d))for(const id of baseIds(d,seen))result.add(id);
        }
        return [...result].sort(sort);
    }
    const readSchema=createSchemaReader(ts,checker,interfaces,registered,engine,fail);
    const bindingFields = bindings ? collectBindingFields(ts,checker,new Set(files),engine,readSchema,fail) : null;
    for(const {f,n,info} of declarations){
        if (bindings) {
            const fields = bindingFields(n,info.category);
            if (info.managedEligible && (!n.name || !n.modifiers?.some(m=>m.kind===ts.SyntaxKind.ExportKeyword) || n.modifiers.some(m=>m.kind===ts.SyntaxKind.DefaultKeyword))) fail(n,'Generated binding requires a named exported class');
            classes.push({...info,baseClassIds:baseIds(n),file:relative(f.fileName),name:n.name?.text||null,interfaces:[...implemented(n)].sort(sort),fields});
            continue;
        }
        const fields=[];
        for(const member of n.members){
            if(!ts.isPropertyDeclaration(member)) continue;
            const decorators=['SerializeReference','SerializeRecord','SerializeMap','SerializeEvent'].map(name=>[name,decorator(member,name)]).filter(([,d])=>d);
            if(!decorators.length)continue;
            if(decorators.length!==1)fail(member,'Conflicting serialization decorators');
            const [name,ref]=decorators[0];
            if(!ts.isCallExpression(ref.expression)||ref.expression.arguments.length){warnings.push(`${relative(f.fileName)}: explicit ${name} metadata not indexed`);continue;}
            if(!ts.isIdentifier(member.name)&&!ts.isStringLiteral(member.name)) fail(member,'Unsupported field name');
            if(member.modifiers?.some(m=>m.kind===ts.SyntaxKind.StaticKeyword)) fail(member,'Static serialization field is unsupported');
            fields.push({name:member.name.text,schema:readSchema(member,name,info.category)});
        }
        classes.push({...info,baseClassIds:baseIds(n),file:relative(f.fileName),name:n.name?.text||null,interfaces:[...implemented(n)].sort(sort),fields:fields.sort((a,b)=>sort(a.name,b.name))});
    }
    return {version:3,...(bindings?{bindingReady:true}:{}),typescript:VERSION,ids:Object.fromEntries([...ids].sort(([a],[b])=>sort(a,b))),interfaces:[...interfaces.values()].sort((a,b)=>sort(a.key,b.key)),classes:classes.sort((a,b)=>sort(a.classId,b.classId)),warnings};
}
function main(){
    const [config,out,idFile,tsModule]=process.argv.slice(2);
    if(!config||!out||!idFile||[config,out,idFile].map(p=>path.resolve(p)).some((p,i,a)=>a.indexOf(p)!==i)||!out.endsWith('.json')||!idFile.endsWith('.json')) throw Error('Usage: node index.cjs <tsconfig.json> <index.json> <ids.json> [absolute-typescript-module] (distinct files)');
    const ts=require(tsModule?path.resolve(tsModule):'typescript');
    const previous=fs.existsSync(idFile)?JSON.parse(fs.readFileSync(idFile,'utf8')):{};
    if(!previous||typeof previous!=='object'||Array.isArray(previous)) throw Error('Invalid ID mapping');
    const result=analyze(ts,path.resolve(config),previous);
    // Explicit outputs only; validate completely before writing. Persist IDs first
    // so a failed index write never loses newly allocated identities.
    for(const [file,value] of [[idFile,result.ids],[out,result]]){
        fs.mkdirSync(path.dirname(path.resolve(file)),{recursive:true});
        const tmp=file+'.'+randomUUID()+'.tmp';
        try{fs.writeFileSync(tmp,JSON.stringify(value,null,2)+'\n',{flag:'wx'});fs.renameSync(tmp,file);}finally{if(fs.existsSync(tmp))fs.unlinkSync(tmp);}
    }
    console.log(`Indexed ${result.interfaces.length} interfaces and ${result.classes.length} classes`);
}
module.exports={analyze,indexCheckedProgram};
if(require.main===module){try{main();}catch(e){console.error(e.message);process.exitCode=1;}}
