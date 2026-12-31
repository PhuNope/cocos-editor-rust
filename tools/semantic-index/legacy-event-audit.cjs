'use strict';
// Source-only review suggestions. This intentionally never writes a script:
// arbitrary object payloads/positional custom data need human-owned typed APIs.
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto'),ts=require('typescript');
function audit(file,source,mappings=[]){
    const ast=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true),result=[],known=new Set(['EventHandler','ComponentEventHandler']);
    for(const st of ast.statements){if(ts.isImportDeclaration(st)&&st.importClause?.namedBindings&&ts.isNamedImports(st.importClause.namedBindings)){
        for(const e of st.importClause.namedBindings.elements)if((e.propertyName?.text||e.name.text)==='EventHandler')known.add(e.name.text);
    }}
    function visit(n,host){
        if(ts.isClassDeclaration(n)){
            const d=ts.getDecorators(n)?.find(x=>ts.isCallExpression(x.expression)&&/\bccclass$/.test(x.expression.expression.getText(ast))&&ts.isStringLiteral(x.expression.arguments[0]));
            host=d?d.expression.arguments[0].text:n.name?.text;
        }
        if(ts.isCallExpression(n)&&ts.isPropertyAccessExpression(n.expression)&&n.expression.name.text==='emitEvents'){
            const type=n.expression.expression.getText(ast),a=n.arguments[0];
            if(known.has(type)||/\.EventHandler$/.test(type)){
                const f=a&&ts.isPropertyAccessExpression(a)&&a.expression.kind===ts.SyntaxKind.ThisKeyword?a.name.text:null;
                const m=mappings.filter(x=>x.host===host&&x.legacyField===f);
                const line=ast.getLineAndCharacterOfPosition(n.getStart(ast)).line+1;
                const suggestion=m.length===1&&f?`this.${m[0].eventField}.invoke(${n.arguments.slice(1).map(a=>a.getText(ast)).join(', ')})`:null;
                result.push({file,host:host||null,line,kind:'legacy-call',text:n.getText(ast),suggestion,review:'Preserve positional arguments only if the new tuple has the exact same meanings. Remove obsolete field/import after TypeScript check.'});
            }
        }
        if(ts.isPropertyDeclaration(n)&&n.type&&(n.type.getText(ast).match(/[A-Za-z_$][A-Za-z0-9_$]*/g)||[]).some(t=>known.has(t)||t==='ClickEvent'))result.push({file,host:host||null,line:ast.getLineAndCharacterOfPosition(n.getStart(ast)).line+1,kind:'legacy-field',text:n.getText(ast),suggestion:null,review:'Declare checked @SerializeEvent() SerializableEvent tuple; explicit data repair if needed.'});
        ts.forEachChild(n,x=>visit(x,host));
    }visit(ast,null);return {file,sha256:crypto.createHash('sha256').update(source).digest('hex'),findings:result};
}
module.exports={audit};
if(require.main===module){try{
 const [project,repair]=process.argv.slice(2);if(!project)throw Error('Usage: node legacy-event-audit.cjs <project> [repairs.json]');
 const root=path.resolve(project),map=repair?JSON.parse(fs.readFileSync(repair,'utf8')).fields||[]:[],out=[];
 const pending=[path.join(root,'assets')];let count=0,total=0;
 while(pending.length){const d=pending.pop();for(const e of fs.readdirSync(d,{withFileTypes:true}).sort((a,b)=>a.name.localeCompare(b.name))){
   if(e.isSymbolicLink())throw Error('Symlink not supported');if(e.name.startsWith('.')||['editor','node_modules'].includes(e.name))continue;
   const p=path.join(d,e.name);if(e.isDirectory())pending.push(p);else if(/\.(?:ts|tsx|js|jsx)$/.test(e.name)&&!e.name.endsWith('.d.ts')){
      if(++count>4096)throw Error('Source file quota');const stat=fs.statSync(p);if(stat.size>16*1024*1024||(total+=stat.size)>128*1024*1024)throw Error('Source byte quota');
      const r=audit(path.relative(root,p).split(path.sep).join('/'),fs.readFileSync(p,'utf8'),map);if(r.findings.length)out.push(r);
   }
 }}console.log(JSON.stringify(out,null,2));
}catch(e){console.error(e.message);process.exitCode=1;}}
