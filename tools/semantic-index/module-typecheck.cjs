'use strict';
const path = require('node:path');
const { targetOptions } = require('./module-resolver.cjs');

// Fixed experimental compiler profile; do not silently inherit incompatible
// project tsconfig settings or host @types/node into a Web game.
function createCheckedWebProgram(ts, root, graph, sources, declarations = [], system = ts.sys) {
    if (graph.target !== 'web') throw Error('Expected Web module graph');
    const canonical = file => path.resolve(system.realpath ? system.realpath(file) : file);
    root = canonical(root);
    const key = file => {
        const rel = path.relative(root, canonical(file));
        return rel.split(path.sep).join('/');
    };
    const contained = file => {
        const rel = key(file);
        return !!rel && rel !== '..' && !rel.startsWith('../') && !path.isAbsolute(rel);
    };
    if (!Array.isArray(declarations) || declarations.length > 256) throw Error('Invalid declaration roots');
    const declarationRoots = declarations.map(file => {
        if (typeof file !== 'string' || !/\.d\.[cm]?ts$/i.test(file)) throw Error('Expected declaration file: ' + file);
        const absolute = canonical(path.resolve(root, file));
        if (!contained(absolute) || !system.fileExists(absolute)) throw Error('Invalid declaration root: ' + file);
        return absolute;
    });
    const options = { ...targetOptions(ts, 'web'), target: ts.ScriptTarget.ES2020,
        strict: true, noEmit: true, allowImportingTsExtensions: true, checkJs: false,
        types: [], lib: ['lib.es2020.d.ts', 'lib.dom.d.ts', 'lib.dom.iterable.d.ts'],
        experimentalDecorators: true, useDefineForClassFields: false, verbatimModuleSyntax: true,
        isolatedModules: true, noUncheckedSideEffectImports: true };
    const host = ts.createCompilerHost(options, true);
    const readFile = file => sources.has(key(file)) ? sources.get(key(file)) : system.readFile(file);
    host.getCurrentDirectory = () => root;
    host.readFile = readFile;
    host.fileExists = file => sources.has(key(file)) || system.fileExists(file);
    for (const method of ['directoryExists', 'getDirectories', 'realpath', 'readDirectory'])
        if (typeof system[method] === 'function') host[method] = system[method];
    host.getSourceFile = (file, languageVersion, onError) => {
        try {
            const text = readFile(file);
            return text === undefined ? undefined : ts.createSourceFile(file, text, languageVersion, true);
        } catch (error) { if (onError) onError(error.message); return undefined; }
    };
    const edges = new Map(graph.modules.map(m => [m.id, m.edges]));
    host.resolveModuleNameLiterals = (literals, from, _redirect, compilerOptions, sourceFile) => literals.map(literal => {
        const spec = literal.text;
        let request = spec;
        if (spec.startsWith('db://assets/')) {
            const segments = spec.slice('db://assets/'.length).split('/');
            if (segments.some(s => !s || s === '.' || s === '..' || s.includes('\\'))) throw Error('Invalid asset alias: ' + spec);
            request = path.relative(path.dirname(from), path.join(root, 'assets', ...segments)).split(path.sep).join('/');
            if (!request.startsWith('.')) request = './' + request;
        }
        const mode = ts.getModeForUsageLocation(sourceFile, literal, compilerOptions);
        const resolved = ts.resolveModuleName(request, from, compilerOptions, host, undefined, undefined, mode);
        const candidates = edges.get(key(from))?.filter(e => e.specifier === spec && (e.kind === 'require') === (mode === ts.ModuleKind.CommonJS)) || [];
        const expected = candidates.find(e => e.resolution.kind === 'file')?.resolution.types;
        if (expected && (!resolved.resolvedModule || key(resolved.resolvedModule.resolvedFileName) !== expected))
            throw Error('Type resolution differs from graph: ' + key(from) + ' -> ' + spec);
        return resolved;
    });
    const roots = [...new Set([...graph.modules.map(m => path.join(root, m.id)), ...declarationRoots])];
    const program = ts.createProgram(roots, options, host);
    // Do not silently skip a graph module because the compiler normalized its
    // path differently (e.g. Windows junction/short path aliases).
    const programIds = new Set(program.getSourceFiles().map(f => key(f.fileName)));
    const fold = id => system.useCaseSensitiveFileNames === false ? id.toLowerCase() : id;
    const normalized = new Set([...programIds].map(fold));
    for (const module of graph.modules)
        if (!normalized.has(fold(module.id))) throw Error('Checked Program omitted graph module: ' + module.id);
    const errors = ts.getPreEmitDiagnostics(program).filter(d => d.category === ts.DiagnosticCategory.Error);
    if (errors.length) throw Error('Web typecheck failed:\n' + ts.formatDiagnostics(errors, {
        getCurrentDirectory: () => root, getCanonicalFileName: file => file, getNewLine: () => '\n',
    }));
    return { program, summary: { typescript: ts.version, profile: 'web-strict-v1', checkedFiles: program.getSourceFiles().filter(f => !f.isDeclarationFile && /\.[cm]?ts$/i.test(f.fileName)).length } };
}
function checkWebTypes(...args) { return createCheckedWebProgram(...args).summary; }
module.exports = { checkWebTypes, createCheckedWebProgram };
