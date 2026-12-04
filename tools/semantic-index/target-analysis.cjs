'use strict';
const path = require('node:path');
const { createPreparedWebSystem } = require('./module-preparation.cjs');
const { buildPortableModuleGraph, validateAssetPath } = require('./module-capabilities.cjs');
const { createCheckedWebProgram } = require('./module-typecheck.cjs');
const { indexCheckedProgram } = require('./index.cjs');
const { assetSpecifier } = require('./runtime-bootstrap.cjs');

// Explicit runtime roots, not a broad tsconfig scan. Interfaces used only in
// types can still be indexed; decorated classes must be reachable at runtime.
function analyzeWebTarget(ts, root, entries, previous = {}, { declarations = [], defines = [] } = {}, system = ts.sys) {
    if (!Array.isArray(entries) || !entries.length || entries.length > 2048) throw Error('Explicit Web entry list required');
    for (const entry of entries) assetSpecifier(entry);
    const canonical = file => path.resolve(system.realpath ? system.realpath(path.resolve(file)) : file);
    root = canonical(root);
    const prepared = createPreparedWebSystem(root, defines, system);
    const sources = new Map();
    const graph = buildPortableModuleGraph(ts, root, 'web', entries, prepared.sys, {
        inspectModule({id,source}) { sources.set(id,source); },
    });
    for (const id of graph.entries) assetSpecifier(id);
    const {program,summary} = createCheckedWebProgram(ts,root,graph,sources,declarations,prepared.sys);
    for (const file of program.getSourceFiles()) {
        if (file.isDeclarationFile) continue;
        const id = path.relative(root,canonical(file.fileName)).split(path.sep).join('/');
        if (id.startsWith('assets/')) validateAssetPath({id,root,system:prepared.sys});
    }
    const index = indexCheckedProgram(ts,program,root,previous,{bindings:true,assetsOnly:true,system:prepared.sys});
    const runtimeIds = new Set(graph.modules.map(m=>m.id));
    for (const cls of index.classes)
        if (!runtimeIds.has(cls.file)) throw Error('Decorated class module requires a runtime entry or import: ' + cls.file);
    return { root, entries:graph.entries, index, graph, typecheck:summary, preparation:prepared.summary() };
}
module.exports = { analyzeWebTarget };
