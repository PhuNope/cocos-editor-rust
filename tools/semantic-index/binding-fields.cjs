'use strict';

// Binding generation is stricter than discovery: never silently omit a known
// serialized field. Walk actual local inheritance, not sorted base class IDs.
function collectBindingFields(ts, checker, localFiles, engine, readSchema, fail) {
    const names = ['SerializeReference','SerializeRecord','SerializeMap','SerializeEvent','property'];
    const forbidden = new Set(['__proto__','constructor','prototype']);
    function lineage(n, seen = new Set()) {
        if (seen.has(n)) fail(n,'Cyclic class inheritance');
        seen.add(n);
        const base = n.heritageClauses?.find(h=>h.token===ts.SyntaxKind.ExtendsKeyword)?.types[0];
        if (!base) return [n];
        const sym = checker.getTypeAtLocation(base).getSymbol();
        const decl = sym?.declarations?.find(ts.isClassDeclaration);
        if (!decl) fail(base,'Unsupported base class in generated binding');
        if (!localFiles.has(decl.getSourceFile())) {
            if (!engine.isEngineClass(sym)) fail(base,'External base class is unsupported in generated bindings');
            return [n];
        }
        if (decl.typeParameters?.length) fail(base,'Generic base class in generated binding is unsupported');
        return [...lineage(decl,seen),n];
    }
    function legacyCompatible(rule) {
        return rule.kind==='array' ? legacyCompatible(rule.element) : ['boolean','number','string','object','external-reference','event'].includes(rule.kind);
    }
    return (n,category) => {
        const fields=new Map();
        for (const cls of lineage(n)) {
            for (const member of cls.members) {
                if (ts.isConstructorDeclaration(member)) for (const param of member.parameters) {
                    if (ts.isIdentifier(param.name) && ts.isParameterPropertyDeclaration(param,member) && fields.has(param.name.text)) fail(param,'Serialized field override requires an explicit decorator');
                }
                const decorations=names.map(name=>[name,engine.matchesDecorator(member,name)]).filter(([,d])=>d);
                const name=member.name && (ts.isIdentifier(member.name)||ts.isStringLiteral(member.name)) ? member.name.text : null;
                if (!decorations.length) {
                    if (name && fields.has(name) && !member.modifiers?.some(m=>m.kind===ts.SyntaxKind.StaticKeyword)) fail(member,'Serialized field override requires an explicit decorator');
                    continue;
                }
                if (decorations.length!==1 || !ts.isPropertyDeclaration(member) || !name || forbidden.has(name) || member.modifiers?.some(m=>m.kind===ts.SyntaxKind.StaticKeyword)) fail(member,'Unsupported or conflicting serialized instance field');
                const [kind,dec]=decorations[0];
                if (ts.isCallExpression(dec.expression) ? dec.expression.arguments.length!==0 : kind!=='property') fail(member,'Explicit decorator arguments are unsupported in generated bindings');
                const schema=readSchema(member,kind,category);
                if (kind==='property'&&!legacyCompatible(schema)) fail(member,'Use a serialization decorator for managed references or collections');
                fields.set(name,{name,schema});
            }
        }
        return [...fields.values()].sort((a,b)=>a.name<b.name?-1:a.name>b.name?1:0);
    };
}
module.exports={collectBindingFields};
