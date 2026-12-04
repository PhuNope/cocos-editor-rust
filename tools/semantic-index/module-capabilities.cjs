'use strict';
const path = require('node:path');
const { buildModuleGraph } = require('./module-graph.cjs');

// A conservative Web policy, not a browser API allowlist or a security sandbox.
const NODE_GLOBALS = new Set(['process', 'Buffer', 'global', '__dirname', '__filename', 'setImmediate', 'clearImmediate']);
const GLOBAL_OBJECTS = new Set(['globalThis', 'window', 'self']);
const LOADER_NAMES = new Set(['require', 'module', 'eval', 'Function']);

function member(ts, node) {
    if (ts.isPropertyAccessExpression(node)) return node.name.text;
    if (ts.isElementAccessExpression(node) && node.argumentExpression &&
        (ts.isStringLiteral(node.argumentExpression) || ts.isNoSubstitutionTemplateLiteral(node.argumentExpression))) return node.argumentExpression.text;
    return undefined;
}

function valueReference(ts, node) {
    const parent = node.parent;
    if (ts.isPropertyAccessExpression(parent) && parent.name === node) return false;
    // TypeScript 5.8.3's expression-context helper excludes declarations,
    // property keys and type syntax. Shorthand property values are references.
    return ts.isInExpressionContext(node) || ts.isShorthandPropertyAssignment(parent);
}

function validateWebSource(ts, file, source) {
    if (/\.json$/i.test(file)) return;
    const ast = ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true);
    // Syntax errors are handled by the graph parser; don't analyze a broken AST.
    if (ast.parseDiagnostics.length) return;
    const fail = (node, code, message) => {
        const pos = ast.getLineAndCharacterOfPosition(node.getStart(ast));
        throw Error(`${file}:${pos.line + 1}:${pos.character + 1}: ${code}: ${message}`);
    };
    const pending = [ast];
    while (pending.length) {
        const node = pending.pop();
        if (ts.isIdentifier(node) && valueReference(ts, node)) {
            const name = node.text, parent = node.parent;
            if (NODE_GLOBALS.has(name)) fail(node, 'WEB_NODE_GLOBAL', `Node global '${name}' requires a portable alternative`);
            if (name === 'require' && !(ts.isCallExpression(parent) && parent.expression === node && !parent.questionDotToken))
                fail(node, 'WEB_DYNAMIC_LOADER', 'Only direct static require(...) calls are supported');
            if (name === 'module' && !(parent.expression === node && member(ts, parent) === 'exports'))
                fail(node, 'WEB_DYNAMIC_LOADER', 'Only module.exports is supported');
            if (name === 'eval' || name === 'Function') fail(node, 'WEB_DYNAMIC_LOADER', `Dynamic code generation via '${name}' is unsupported`);
        }
        if (ts.isPropertyAccessExpression(node) || ts.isElementAccessExpression(node)) {
            const owner = node.expression, name = member(ts, node);
            if (ts.isIdentifier(owner) && GLOBAL_OBJECTS.has(owner.text) && (NODE_GLOBALS.has(name) || LOADER_NAMES.has(name)))
                fail(node, 'WEB_GLOBAL_MEMBER', `Unsupported global member '${name}'`);
            if (ts.isMetaProperty(owner) && owner.keywordToken === ts.SyntaxKind.ImportKeyword && name === 'resolve')
                fail(node, 'WEB_DYNAMIC_LOADER', 'import.meta.resolve is unsupported');
        }
        const children = [];
        ts.forEachChild(node, child => { children.push(child); });
        for (let i = children.length - 1; i >= 0; --i) pending.push(children[i]);
    }
}

function validateAssetPath({ id, root, system }) {
    const parts = id.split('/');
    if (parts[0] !== 'assets') return;
    // Match the existing Rust asset walk: only directories below assets/.
    for (let i = 1; i < parts.length - 1; ++i) {
        const marker = path.join(root, ...parts.slice(0, i + 1), '.editor-only');
        if (parts[i].toLowerCase() === 'editor' || system.fileExists(marker) || system.directoryExists?.(marker))
            throw Error(`${id}: WEB_EDITOR_ONLY: Runtime dependency enters an editor-only folder`);
    }
}

function buildPortableModuleGraph(ts, root, target, entries, system = ts.sys, { inspectModule } = {}) {
    return buildModuleGraph(ts, root, target, entries, system, { inspectModule(module) {
        validateAssetPath(module);
        validateWebSource(ts, module.id, module.source);
        if (inspectModule) inspectModule(module);
    } });
}
module.exports = { validateWebSource, validateAssetPath, buildPortableModuleGraph };
