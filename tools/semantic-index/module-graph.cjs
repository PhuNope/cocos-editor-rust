'use strict';
const path = require('node:path');
const { createModuleResolver } = require('./module-resolver.cjs');
const LIMITS = Object.freeze({ modules: 2048, edges: 16384, sourceBytes: 32 * 1024 * 1024 });
const literal = (ts, node) => node && (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node));

// Syntactic runtime edges, not a type checker or a CommonJS scope analysis.
function collectEdges(ts, file, source) {
    const ast = ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true);
    const edges = [];
    const location = node => {
        const pos = ast.getLineAndCharacterOfPosition(node.getStart(ast));
        return { line: pos.line + 1, column: pos.character + 1 };
    };
    const fail = (node, message) => {
        const { line, column } = location(node);
        throw Error(`${file}:${line}:${column}: ${message}`);
    };
    if (ast.parseDiagnostics.length) {
        const d = ast.parseDiagnostics[0];
        const p = ast.getLineAndCharacterOfPosition(d.start ?? 0);
        throw Error(`${file}:${p.line + 1}:${p.character + 1}: ${ts.flattenDiagnosticMessageText(d.messageText, '\n')}`);
    }
    function add(node, spec, kind) {
        if (!literal(ts, spec)) fail(node, `Non-literal ${kind} dependency is unsupported`);
        edges.push({ kind, specifier: spec.text, ...location(node) });
    }
    // Iterative traversal avoids a second recursive AST walk on deep syntax.
    const pending = [ast];
    while (pending.length) {
        const node = pending.pop();
        if (ts.isImportDeclaration(node)) {
            if (!node.importClause?.isTypeOnly) add(node, node.moduleSpecifier, 'import');
        } else if (ts.isExportDeclaration(node) && node.moduleSpecifier) {
            if (!node.isTypeOnly) add(node, node.moduleSpecifier, 're-export');
        } else if (ts.isImportEqualsDeclaration(node) && ts.isExternalModuleReference(node.moduleReference)) {
            if (!node.isTypeOnly) add(node, node.moduleReference.expression, 'require');
        } else if (ts.isCallExpression(node)) {
            const dynamic = node.expression.kind === ts.SyntaxKind.ImportKeyword;
            const require = ts.isIdentifier(node.expression) && node.expression.text === 'require';
            if (dynamic || require) {
                if (node.arguments.length !== 1) fail(node, 'Only single-argument import()/require() is supported');
                add(node, node.arguments[0], dynamic ? 'dynamic-import' : 'require');
            }
        }
        const children = [];
        ts.forEachChild(node, child => { children.push(child); });
        for (let i = children.length - 1; i >= 0; --i) pending.push(children[i]);
    }
    return edges;
}

// Iterative Kosaraju: report strongly connected components, including self loops.
function circularComponents(modules) {
    const forward = new Map(modules.map(m => [m.id, m.edges.filter(e => e.resolution.kind === 'file').map(e => e.resolution.runtime)]));
    const reverse = new Map(modules.map(m => [m.id, []]));
    for (const [id, deps] of forward) for (const dep of deps) reverse.get(dep).push(id);
    const seen = new Set(), finished = [];
    for (const id of forward.keys()) {
        if (seen.has(id)) continue;
        seen.add(id);
        const stack = [{ id, next: 0 }];
        while (stack.length) {
            const top = stack[stack.length - 1], deps = forward.get(top.id);
            if (top.next === deps.length) { finished.push(top.id); stack.pop(); continue; }
            const dep = deps[top.next++];
            if (!seen.has(dep)) { seen.add(dep); stack.push({ id: dep, next: 0 }); }
        }
    }
    seen.clear();
    const cycles = [];
    for (const id of finished.reverse()) {
        if (seen.has(id)) continue;
        const component = [], stack = [id];
        seen.add(id);
        while (stack.length) {
            const current = stack.pop(); component.push(current);
            for (const parent of reverse.get(current)) if (!seen.has(parent)) { seen.add(parent); stack.push(parent); }
        }
        if (component.length > 1 || forward.get(id).includes(id)) cycles.push(component.sort());
    }
    return cycles.sort((a, b) => a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0);
}

function buildModuleGraph(ts, root, target, entries, system = ts.sys, { inspectModule } = {}) {
    const resolver = createModuleResolver(ts, root, target, system);
    const canonical = file => path.resolve(system.realpath ? system.realpath(file) : file);
    root = canonical(root);
    function identify(file) {
        const absolute = canonical(path.resolve(root, file));
        const rel = path.relative(root, absolute);
        if (!rel || rel === '..' || rel.startsWith('..' + path.sep) || path.isAbsolute(rel)) throw Error(`Module outside project: ${file}`);
        if (/\.d\.[cm]?ts$/i.test(rel) || !/\.(?:[cm]?[jt]s|json)$/i.test(rel)) throw Error(`Unsupported runtime entry: ${file}`);
        if (!system.fileExists(absolute)) throw Error(`Missing module: ${file}`);
        return rel.split(path.sep).join('/');
    }
    if (!Array.isArray(entries) || !entries.length || entries.length > LIMITS.modules || entries.some(e => typeof e !== 'string' || !e)) throw Error('Explicit runtime entry list required');
    const roots = [...new Set(entries.map(identify))].sort();
    const queue = [...roots], queued = new Set(roots), modules = [];
    const parents = new Map();
    function dependencyChain(id) {
        const chain = [id];
        while (parents.has(id)) { id = parents.get(id); chain.push(id); }
        return chain.reverse().join(" -> ");
    }
    let bytes = 0, edges = 0;
    for (let i = 0; i < queue.length; ++i) {
        const id = queue[i];
        const source = system.readFile(path.join(root, id));
        if (source === undefined) throw Error(`Cannot read module: ${id}`);
        bytes += Buffer.byteLength(source);
        if (bytes > LIMITS.sourceBytes) throw Error('Module graph source byte limit exceeded');
        if (inspectModule) {
            try { inspectModule({ id, source, root, system }); }
            catch (error) { throw Error(`${error.message} [${target}: ${dependencyChain(id)}]`); }
        }
        let dependencies = [];
        if (/\.json$/i.test(id)) {
            try { JSON.parse(source); } catch { throw Error(`${id}: Invalid JSON module`); }
        } else {
            dependencies = collectEdges(ts, id, source);
        }
        edges += dependencies.length;
        if (edges > LIMITS.edges) throw Error('Module graph edge limit exceeded');
        for (const edge of dependencies) {
            try {
                edge.resolution = resolver.resolve(edge.specifier, id, edge.kind === 'require' ? 'require' : 'import');
                if (edge.resolution.kind === 'file') {
                    const dep = identify(edge.resolution.runtime);
                    edge.resolution.runtime = dep;
                    if (!queued.has(dep)) {
                        if (queue.length >= LIMITS.modules) throw Error('Module graph module limit exceeded');
                        parents.set(dep, id);
                        queued.add(dep); queue.push(dep);
                    }
                }
            } catch (error) { throw Error(`${id}:${edge.line}:${edge.column}: ${error.message} [${target}: ${dependencyChain(id)}]`); }
        }
        modules.push({ id, edges: dependencies });
    }
    modules.sort((a, b) => a.id < b.id ? -1 : a.id > b.id ? 1 : 0);
    return { version: 1, target, entries: roots, modules, cycles: circularComponents(modules) };
}
module.exports = { collectEdges, buildModuleGraph };
