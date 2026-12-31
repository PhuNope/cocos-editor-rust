'use strict';
const path = require('node:path');
const { createPreparedWebSystem } = require('./module-preparation.cjs');
const { buildPortableModuleGraph, validateAssetPath } = require('./module-capabilities.cjs');
const { createCheckedWebProgram } = require('./module-typecheck.cjs');
const { indexCheckedProgram } = require('./index.cjs');
const { assetSpecifier } = require('./runtime-bootstrap.cjs');
const { resolveEngineSymbols } = require('./symbols.cjs');
const { analyzeProgramCallables } = require('./callable-index.cjs');
const { appendBuiltinEvents } = require('./ev4-builtins.cjs');
const {assertNoRetiredEngineApi}=require('./retired-api.cjs');

// Explicit runtime roots, not a broad tsconfig scan. Interfaces used only in
// types can still be indexed; decorated classes must be reachable at runtime.
function analyzeWebTarget(ts, root, entries, previous = {}, { declarations = [], defines = [], nativeEvents = false, discovery = [] } = {}, system = ts.sys) {
    if (!Array.isArray(entries) || (!entries.length&&!(nativeEvents&&discovery?.length)) || entries.length > 2048) throw Error('Explicit Web entry list required');
    for (const entry of entries) assetSpecifier(entry);
    if (!Array.isArray(discovery)||discovery.length>2048||(!nativeEvents&&discovery.length))throw Error('Invalid EV5 discovery roots');
    for(const file of discovery)assetSpecifier(file);
    const canonical = file => path.resolve(system.realpath ? system.realpath(path.resolve(file)) : file);
    root = canonical(root);
    const prepared = createPreparedWebSystem(root, defines, system);
    const sources = new Map();
    const graph = buildPortableModuleGraph(ts, root, 'web', [...new Set([...entries,...discovery])], prepared.sys, {
        inspectModule({id,source}) { sources.set(id,source); },
    });
    for (const id of graph.entries) assetSpecifier(id);
    const {program,summary} = createCheckedWebProgram(ts,root,graph,sources,declarations,prepared.sys);
    for (const file of program.getSourceFiles()) {
        if (file.isDeclarationFile) continue;
        const id = path.relative(root,canonical(file.fileName)).split(path.sep).join('/');
        if (id.startsWith('assets/')) {validateAssetPath({id,root,system:prepared.sys});assertNoRetiredEngineApi(ts,file,program.getTypeChecker());}
    }
    const index = indexCheckedProgram(ts,program,root,previous,{bindings:true,assetsOnly:true,system:prepared.sys});
    const runtimeIds = new Set(graph.modules.map(m=>m.id));
    for (const cls of index.classes)
        if (!runtimeIds.has(cls.file)) throw Error('Decorated class module requires a runtime entry or import: ' + cls.file);
    const engine=resolveEngineSymbols(ts,program,program.getTypeChecker());
    const eventSchema=s=>s.kind==='event'||[s.key,s.value,s.element].filter(Boolean).some(eventSchema);
    const hasEvents=index.classes.some(c=>c.fields.some(f=>eventSchema(f.schema)));
    if(nativeEvents&&!engine.hasEventRuntime)throw Error('EV5 requires the SerializableEvent and CallableRegistry engine declarations');
    if(nativeEvents||hasEvents) {
        if(!engine.hasEventRuntime)throw Error('EV5 missing event runtime declarations');
        appendBuiltinEvents(index);
        index.eventArtifacts=analyzeProgramCallables(ts,root,program,{system:prepared.sys,nativeBuiltins:true,runtimeIds});
    }
    // Discovery typechecks source candidates but does not import utility-only
    // modules at runtime. Every decorated class module (including listener-only
    // static/converter classes) is a root; explicit startup modules are retained.
    const runtimeEntries=[...new Set([...entries,...index.classes.filter(c=>c.file.startsWith('assets/')).map(c=>c.file)])].sort();
    return { root, entries:nativeEvents?runtimeEntries:graph.entries, index, graph, typecheck:summary, preparation:prepared.summary() };
}
module.exports = { analyzeWebTarget };
