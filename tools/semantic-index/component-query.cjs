'use strict';
const path = require('node:path');
const { resolveEngineSymbols } = require('./symbols.cjs');
const HELPERS = Object.freeze({
    getComponent: 'getComponentByInterface',
    getComponents: 'getComponentsByInterface',
    getComponentInChildren: 'getComponentInChildrenByInterface',
    getComponentsInChildren: 'getComponentsInChildrenByInterface',
});
const ID = /^if_[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;

// Standalone lowering over an already checked Program. No registry activation,
// source writes or bundler integration until generated bootstrap is available.
function lowerComponentQueries(ts, program, root, interfaceIds = {}, system = ts.sys) {
    if (!interfaceIds || typeof interfaceIds !== 'object' || Array.isArray(interfaceIds)) throw Error('Invalid interface ID mapping');
    const tokens = Object.values(interfaceIds);
    if (tokens.some(token => typeof token !== 'string' || !ID.test(token)) || new Set(tokens).size !== tokens.length) throw Error('Invalid or duplicate persistent interface ID');
    const checker = program.getTypeChecker();
    const engine = resolveEngineSymbols(ts, program, checker);
    const unalias = s => s && s.flags & ts.SymbolFlags.Alias ? checker.getAliasedSymbol(s) : s;
    const canonical = file => path.resolve(system.realpath ? system.realpath(path.resolve(file)) : file);
    root = canonical(root);
    const relative = f => path.relative(root, canonical(f)).split(path.sep).join('/');
    const authored = f => {
        const id = relative(f.fileName);
        return !f.isDeclarationFile && id.startsWith('assets/') && !id.split('/').includes('node_modules');
    };
    const files = [], required = new Set();
    const report = { classQueries: 0, interfaceQueries: 0 };
    const printer = ts.createPrinter({ newLine: ts.NewLineKind.LineFeed });
    for (const file of program.getSourceFiles().filter(authored)) {
        const id = relative(file.fileName);
        const helpers = new Map();
        let changed = false;
        const fail = (node, message) => {
            const p = file.getLineAndCharacterOfPosition(node.getStart(file));
            throw Error(`${id}:${p.line + 1}:${p.character + 1}: ${message}`);
        };
        const transformed = ts.transform(file, [context => {
            const f = context.factory;
            function visit(node) {
                if (!ts.isCallExpression(node) || !node.typeArguments?.length) return ts.visitEachChild(node, visit, context);
                const access = node.expression;
                if (!ts.isPropertyAccessExpression(access) || !Object.hasOwn(HELPERS, access.name.text)) return ts.visitEachChild(node, visit, context);
                const signature = checker.getResolvedSignature(node);
                const declaration = signature?.declaration;
                const owner = declaration?.parent;
                const ownerSymbol = owner?.name && unalias(checker.getSymbolAtLocation(owner.name));
                if (!engine.isQueryOwner(ownerSymbol)) return ts.visitEachChild(node, visit, context);
                const name = access.name.text;
                // Only the editor's type-only overloads. Normal explicit
                // constructor/string calls continue to use native Cocos methods.
                const params = declaration.parameters;
                const booleanOverload = name === 'getComponentsInChildren' && params.length === 1 &&
                    params[0].type?.kind === ts.SyntaxKind.BooleanKeyword && !!params[0].questionToken;
                if (params.length && !booleanOverload) return ts.visitEachChild(node, visit, context);
                if (node.questionDotToken || access.questionDotToken || (node.flags & ts.NodeFlags.OptionalChain)) fail(node, 'Optional ComponentQuery is unsupported');
                if (node.typeArguments.length !== 1 || (!booleanOverload && node.arguments.length) || node.arguments.length > 1) fail(node, 'Unsupported ComponentQuery arguments');
                if (access.expression.kind === ts.SyntaxKind.SuperKeyword) fail(node, 'Super ComponentQuery is unsupported');
                const typeNode = node.typeArguments[0];
                if (!ts.isTypeReferenceNode(typeNode) || !ts.isIdentifier(typeNode.typeName) || typeNode.typeArguments?.length) fail(node, 'ComponentQuery requires a simple non-generic class or interface type');
                const raw = checker.getSymbolAtLocation(typeNode.typeName);
                const symbol = unalias(raw);
                if (!symbol) fail(node, 'Unresolved ComponentQuery type');
                const receiver = ts.visitNode(access.expression, visit);
                const args = node.arguments.map(arg => ts.visitNode(arg, visit));
                if (symbol.flags & ts.SymbolFlags.Class) {
                    if (engine.category(symbol) !== 'component') fail(node, 'ComponentQuery class must derive from cc.Component');
                    if (args.length) fail(node, 'Class ComponentQuery with includeInactive is unsupported');
                    const value = checker.resolveName(typeNode.typeName.text, node, ts.SymbolFlags.Value, false);
                    if (unalias(value) !== symbol || !value || (value.flags & ts.SymbolFlags.Alias && checker.getTypeOnlyAliasDeclaration(value))) fail(node, 'ComponentQuery class requires a runtime value import');
                    changed = true; ++report.classQueries;
                    return f.updateCallExpression(node, f.updatePropertyAccessExpression(access, receiver, access.name), node.typeArguments, [f.createIdentifier(typeNode.typeName.text)]);
                }
                if (symbol.flags & ts.SymbolFlags.Interface) {
                    const declarations = symbol.declarations || [];
                    const d = declarations[0];
                    if (declarations.length !== 1 || !ts.isInterfaceDeclaration(d) || !ts.isSourceFile(d.parent) || !authored(d.getSourceFile()) || d.typeParameters?.length) fail(node, 'ComponentQuery interface requires one authored top-level non-generic declaration');
                    const key = relative(d.getSourceFile().fileName) + '#' + d.name.text;
                    const token = Object.hasOwn(interfaceIds, key) && interfaceIds[key];
                    if (typeof token !== 'string' || !ID.test(token)) fail(node, 'Missing persistent interface ID: ' + key);
                    const helper = HELPERS[name];
                    if (!helpers.has(helper)) helpers.set(helper, f.createUniqueName('__cocos_' + helper));
                    required.add(token); changed = true; ++report.interfaceQueries;
                    return f.createCallExpression(helpers.get(helper), node.typeArguments, [receiver, f.createStringLiteral(token), ...args]);
                }
                fail(node, 'Unsupported ComponentQuery type; use a class or interface declaration');
            }
            return source => {
                const result = ts.visitEachChild(source, visit, context);
                if (!helpers.size) return result;
                const imports = [...helpers].map(([name, alias]) => f.createImportSpecifier(false, f.createIdentifier(name), alias));
                const declaration = f.createImportDeclaration(undefined, f.createImportClause(false, undefined, f.createNamedImports(imports)), f.createStringLiteral('cc'));
                return f.updateSourceFile(result, [declaration, ...result.statements]);
            };
        }]);
        try {
            if (changed) files.push({ id, source: printer.printFile(transformed.transformed[0]) });
        } finally { transformed.dispose(); }
    }
    files.sort((a,b) => a.id < b.id ? -1 : a.id > b.id ? 1 : 0);
    return { version: 1, files, requiredInterfaceIds: [...required].sort(), ...report };
}
module.exports = { lowerComponentQueries };
