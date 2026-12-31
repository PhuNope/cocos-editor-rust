'use strict';
const path = require('node:path');
const { buildPortableModuleGraph } = require('./module-capabilities.cjs');
const { checkWebTypes } = require('./module-typecheck.cjs');
const { createPreparedWebSystem } = require('./module-preparation.cjs');
const { prepareGeneratedWeb } = require('./generated-pipeline.cjs');
const { generateBindings } = require('./generate.cjs');
const { analyzeWebTarget } = require('./target-analysis.cjs');
const { observeInputs, observeToolInputs } = require('./fingerprint.cjs');
const {captureToolchain,unchanged}=require('./toolchain-receipt.cjs');
const { createBuildCache } = require('./build-cache.cjs');

const ESBUILD_VERSION = '0.25.12';
const NAMESPACE = 'cocos-project';
const OUTPUT_LIMIT = 32 * 1024 * 1024;
const IMPORT_KINDS = Object.freeze({
    import: 'import-statement', 're-export': 'import-statement',
    require: 'require-call', 'dynamic-import': 'dynamic-import',
});
const keyFor = (kind, specifier) => JSON.stringify([kind, specifier]);

function loaderFor(id) {
    const ext = path.extname(id).toLowerCase();
    if (ext === '.json') return 'json';
    if (['.ts', '.mts', '.cts'].includes(ext)) return 'ts';
    if (['.js', '.mjs', '.cjs'].includes(ext)) return 'js';
    throw Error('Unsupported bundle loader: ' + id);
}

// No fallback to esbuild's package resolver: every edge must have passed the
// same candidate graph and policy. Load the inspected source, not a second disk read.
function graphPlugin(graph, sources) {
    const modules = new Map();
    for (const module of graph.modules) {
        const edges = new Map();
        for (const edge of module.edges) {
            if (edge.kind === 'require' && edge.resolution.kind === 'engine-external')
                throw Error(module.id + ':' + edge.line + ': CommonJS require("cc") is unsupported; use an ESM import');
            edges.set(keyFor(IMPORT_KINDS[edge.kind], edge.specifier), edge.resolution);
        }
        modules.set(module.id, edges);
    }
    return {
        name: 'cocos-validated-graph',
        setup(build) {
            build.onResolve({ filter: /.*/ }, args => {
                if (args.kind === 'entry-point') return { path: graph.entries[0], namespace: NAMESPACE };
                if (args.namespace !== NAMESPACE || Object.keys(args.with || {}).length)
                    throw Error('Unsupported bundle resolution context: ' + args.path);
                const resolution = modules.get(args.importer)?.get(keyFor(args.kind, args.path));
                if (!resolution)
                    throw Error('Bundler requested an unvalidated edge: ' + args.importer + ' -> ' + args.path + ' (' + args.kind + ')');
                if (resolution.kind === 'engine-external')
                    return { path: resolution.specifier, external: true };
                return { path: resolution.runtime, namespace: NAMESPACE };
            });
            build.onLoad({ filter: /.*/, namespace: NAMESPACE }, args => {
                if (!sources.has(args.path)) throw Error('Bundler requested an unvalidated source: ' + args.path);
                return { contents: sources.get(args.path), loader: loaderFor(args.path) };
            });
        },
    };
}

// This experimental host API accepts one explicit entry. It does not execute
// authored code, write files, discover game entry points, or install packages.
async function bundle(ts, esbuild, root, entry, system, declarations) {
    if (esbuild.version !== ESBUILD_VERSION) throw Error('Expected esbuild ' + ESBUILD_VERSION);
    const sources = new Map();
    const graph = buildPortableModuleGraph(ts, root, 'web', [entry], system, {
        inspectModule({ id, source }) { sources.set(id, source); },
    });
    const typecheck = declarations === undefined ? undefined : checkWebTypes(ts, root, graph, sources, declarations, system);
    return bundleGraph(esbuild, root, graph, sources, typecheck);
}

async function bundleGraph(esbuild, root, graph, sources, typecheck, optimize = false) {
    if (esbuild.version !== ESBUILD_VERSION) throw Error('Expected esbuild ' + ESBUILD_VERSION);
    const plugin = graphPlugin(graph, sources);
    const result = await esbuild.build({
        absWorkingDir: path.resolve(root),
        entryPoints: [graph.entries[0]],
        outfile: 'bundle.mjs',
        bundle: true, write: false, platform: 'browser', format: 'esm',
        target: 'es2020', splitting: false, treeShaking: optimize, minify: optimize,
        sourcemap: 'linked', sourcesContent: true, metafile: true, legalComments: 'eof',
        tsconfigRaw: { compilerOptions: { experimentalDecorators: true, useDefineForClassFields: false, verbatimModuleSyntax: true } },
        logLevel: 'silent', plugins: [plugin],
    });
    // Do not ship a bundle with an unsupported/dropped import warning.
    if (result.warnings.length) throw Error('Bundle warnings: ' + result.warnings.map(w => w.text).join('; '));
    const output = new Map();
    let size = 0;
    for (const file of result.outputFiles) {
        const name = path.basename(file.path);
        if (!['bundle.mjs', 'bundle.mjs.map'].includes(name) || output.has(name))
            throw Error('Unexpected bundle artifact: ' + name);
        size += file.contents.byteLength;
        if (size > OUTPUT_LIMIT) throw Error('Bundle output size limit exceeded');
        output.set(name, file.text);
    }
    if (output.size !== 2) throw Error('Expected ESM bundle and source map');
    const externalImports = new Set();
    for (const file of Object.values(result.metafile.outputs)) for (const imp of file.imports) {
        if (!imp.external || imp.path !== 'cc' || imp.kind === 'require-call')
            throw Error('Unexpected output import: ' + imp.path + ' (' + imp.kind + ')');
        externalImports.add(imp.path);
    }
    return {
        version: 1, target: 'web', format: 'esm', esbuild: ESBUILD_VERSION, graph,
        ...(typecheck ? { typecheck } : {}),
        code: output.get('bundle.mjs'), sourceMap: output.get('bundle.mjs.map'),
        externalImports: [...externalImports].sort(),
    };
}

async function bundleWeb(ts, esbuild, root, entry, system = ts.sys) {
    return bundle(ts, esbuild, root, entry, system, undefined);
}

async function bundleCheckedWeb(ts, esbuild, root, entry, { declarations = [] } = {}, system = ts.sys) {
    return bundle(ts, esbuild, root, entry, system, declarations);
}

// Opt-in conditional source preparation shares a single read overlay with
// graph construction and strict checking; bundler loads the captured result.
async function bundlePreparedWeb(ts, esbuild, root, entry, { declarations = [], defines = [] } = {}, system = ts.sys) {
    const prepared = createPreparedWebSystem(root, defines, system);
    const result = await bundleCheckedWeb(ts, esbuild, root, entry, { declarations }, prepared.sys);
    return { ...result, preparation: prepared.summary() };
}

// Opt-in generated bootstrap entry. The supplied strict index must describe
// this target's prepared inputs; freshness enforcement belongs to the host.
async function bundleGeneratedWeb(ts, esbuild, root, index, options = {}, system = ts.sys) {
    if (esbuild.version !== ESBUILD_VERSION) throw Error('Expected esbuild ' + ESBUILD_VERSION);
    const bindings = generateBindings(index, 'temp/generated/serialization-bindings.ts');
    const prepared = prepareGeneratedWeb(ts, root, index, bindings, options, system);
    const result = await bundleGraph(esbuild, root, prepared.graph, prepared.sources, prepared.typecheck, options.nativeEvents===true && !(options.defines||[]).includes("DEBUG"));
    return { ...result, preparation: prepared.preparation, lowering: prepared.lowering };
}

// Generate metadata and bundle from the same observed physical inputs. No
// persistence: the host owns publication and the returned persistent IDs.
async function compileAnalyzedWeb(ts, esbuild, root, entries, previous, options, system) {
    if (esbuild.version !== ESBUILD_VERSION) throw Error('Expected esbuild ' + ESBUILD_VERSION);
    const compilerEntry=require.resolve('typescript');
    const installedEmitter=require('esbuild'), pinnedAdapter=esbuild===installedEmitter;
    // Keep the explicit injected host adapter seam for existing cache/race
    // tests. A wrapper is not production evidence and cannot stage a receipt.
    const toolchain=captureToolchain(ts,compilerEntry,'web-generated-v1',installedEmitter);
    const observer = observeInputs(ts, system);
    root = path.resolve(observer.sys.realpath ? observer.sys.realpath(path.resolve(root)) : root);
    observeToolInputs(observer, root, compilerEntry);
    for (const name of ['target-analysis.cjs','retired-api.cjs','module-bundler.cjs','module-resolver.cjs','module-graph.cjs',
        'module-capabilities.cjs','module-typecheck.cjs','module-preparation.cjs','component-query.cjs',
        'interface-registry.cjs','runtime-bootstrap.cjs','virtual-modules.cjs','generated-pipeline.cjs','build-cache.cjs','build-stage.cjs'])
        observer.observeFile(path.join(__dirname,name));
    const target = analyzeWebTarget(ts,root,entries,previous,options,observer.sys);
    const result = await bundleGeneratedWeb(ts,esbuild,target.root,target.index,
        { ...options, entryModules:target.entries },observer.sys);
    const extra = structuredClone({profile:'web-generated-v1',esbuild:esbuild.version,emitterAdapter:pinnedAdapter?'pinned-package':'injected-host-adapter',toolchain,
        entries:target.entries,defines:target.preparation.defines,declarations:options.declarations ?? [],nativeEvents:!!options.nativeEvents,discovery:options.discovery??[],
        index:target.index});
    const revalidate = () => { unchanged(toolchain,captureToolchain(ts,compilerEntry,'web-generated-v1',installedEmitter)); return observer.finish(extra); };
    const fingerprint = revalidate();
    return { result:{ ...result, index:target.index, fingerprint, entries:target.entries, ...(options.nativeEvents?{nativeEvents:true,optimized:!(options.defines||[]).includes("DEBUG")}:{}), ...(pinnedAdapter?{toolchain}:{}) }, revalidate };
}

async function bundleAnalyzedWeb(ts, esbuild, root, entries, previous = {}, options = {}, system = ts.sys) {
    return (await compileAnalyzedWeb(ts,esbuild,root,entries,previous,options,system)).result;
}

// Cache lifetime belongs to a single project and fixed host compiler adapters.
function createAnalyzedWebCache(ts, esbuild, root, system = ts.sys) {
    root = path.resolve(root);
    return createBuildCache((entries,previous,options) =>
        compileAnalyzedWeb(ts,esbuild,root,entries,previous,options,system));
}

module.exports = { bundleWeb, bundleCheckedWeb, bundlePreparedWeb, bundleGeneratedWeb, bundleAnalyzedWeb, createAnalyzedWebCache, compileAnalyzedWeb };
