'use strict';

// Resolve the project's configured cc module, never compare local names.
function resolveEngineSymbols(ts, program, checker) {
    const unalias = s => s && s.flags & ts.SymbolFlags.Alias ? checker.getAliasedSymbol(s) : s;
    const modules = new Set();
    for (const f of program.getSourceFiles()) {
        for (const n of f.statements) {
            if ((ts.isImportDeclaration(n) || ts.isExportDeclaration(n)) && n.moduleSpecifier &&
                ts.isStringLiteral(n.moduleSpecifier) && n.moduleSpecifier.text === 'cc') {
                const s = unalias(checker.getSymbolAtLocation(n.moduleSpecifier));
                if (s) modules.add(s);
            }
        }
    }
    if (modules.size > 1) throw Error('Multiple resolved cc modules; use one engine declaration source');
    const module = [...modules][0];
    const exports = new Map((module ? checker.getExportsOfModule(module) : []).map(s => [s.getName(), unalias(s)]));
    const runtimeModule=module||checker.getAmbientModules().find(s=>s.name==='"cc"');
    const runtimeNames=new Set(runtimeModule?checker.getExportsOfModule(runtimeModule).map(s=>s.getName()):[]);
    const decorator = exports.get('_decorator');
    const decoratorType = decorator && checker.getTypeOfSymbolAtLocation(decorator, decorator.valueDeclaration || decorator.declarations[0]);
    function matchingDecorators(n, name) {
        const expected = new Set([exports.get(name), unalias(decoratorType?.getProperty(name))].filter(Boolean));
        return (ts.canHaveDecorators(n) ? ts.getDecorators(n) || [] : []).filter(d => {
            const e = ts.isCallExpression(d.expression) ? d.expression.expression : d.expression;
            let actual = unalias(checker.getSymbolAtLocation(ts.isPropertyAccessExpression(e) ? e.name : e));
            // Standard Cocos spelling: const { ccclass } = _decorator.
            const binding = actual?.valueDeclaration;
            if (binding && ts.isBindingElement(binding) && ts.isObjectBindingPattern(binding.parent)) {
                const init = binding.parent.parent.initializer;
                if (init && unalias(checker.getSymbolAtLocation(init)) === decorator) {
                    const property = binding.propertyName || binding.name;
                    if (ts.isIdentifier(property) || ts.isStringLiteral(property)) {
                        actual = unalias(checker.getTypeAtLocation(init).getProperty(property.text));
                    }
                }
            }
            return !!actual && expected.has(actual);
        });
    }
    function matchesDecorator(n,name){return matchingDecorators(n,name)[0];}
    function inherits(sym, target, includeImplements = false, seen = new Set()) {
        if (!sym || !target || seen.has(sym)) return false;
        if (sym === target) return true;
        seen.add(sym);
        for (const d of sym.declarations || []) {
            if (!ts.isClassDeclaration(d) && !ts.isInterfaceDeclaration(d)) continue;
            for (const h of d.heritageClauses || []) {
                if (!includeImplements && h.token !== ts.SyntaxKind.ExtendsKeyword) continue;
                for (const t of h.types) if (inherits(checker.getTypeAtLocation(t).getSymbol(), target, includeImplements, seen)) return true;
            }
        }
        return false;
    }
    function category(sym) {
        for (const [name, kind] of [['ScriptableObject','scriptable'],['Component','component'],['Node','node'],['Asset','asset']]) {
            if (inherits(sym, exports.get(name))) return kind;
        }
        return 'plain';
    }
    function serializable(sym) { return inherits(sym, exports.get('ISerializable'), true); }
    // Only native types whose class IDs are explicitly known. Custom types use ccclass IDs.
    function builtinReference(sym) {
        for (const name of ['Node','Component','Asset','SpriteFrame','Prefab','Texture2D','AudioClip','Material']) {
            if (sym && sym === exports.get(name)) return { category: category(sym), classId: 'cc.' + name };
        }
        return undefined;
    }
    return { hasEventRuntime: runtimeNames.has("CallableRegistry") && runtimeNames.has("SerializableEvent"), matchesDecorator, matchingDecorators, category, serializable, builtinReference, isQueryOwner: sym => !!sym && (sym === exports.get('Node') || sym === exports.get('Component')), isEngineClass: sym => !!sym && [...exports.values()].includes(sym), isMap: sym => !!sym && sym === exports.get('SerializableMap'), isEvent: sym => !!sym && sym === exports.get('SerializableEvent') };
}
module.exports = { resolveEngineSymbols };
