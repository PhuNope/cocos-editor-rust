'use strict';
const path = require('node:path');
const { generateRuntimeBootstrap } = require('./runtime-bootstrap.cjs');
const { createVirtualModuleSystem, GENERATED } = require('./virtual-modules.cjs');
const { createPreparedWebSystem } = require('./module-preparation.cjs');
const { buildPortableModuleGraph } = require('./module-capabilities.cjs');
const { createCheckedWebProgram } = require('./module-typecheck.cjs');
const { lowerComponentQueries } = require('./component-query.cjs');
const ENTRY = 'temp/generated/runtime-bootstrap.ts';

function captureGraph(ts, root, system) {
    const sources = new Map();
    const graph = buildPortableModuleGraph(ts, root, 'web', [ENTRY], system, {
        inspectModule({id, source}) { sources.set(id, source); },
    });
    for (const module of graph.modules) {
        if (GENERATED.includes(module.id)) continue;
        for (const edge of module.edges) if (edge.resolution.kind === 'file' && GENERATED.includes(edge.resolution.runtime))
            throw Error('Authored module may not import generated bootstrap modules: ' + module.id);
    }
    return { graph, sources };
}

// Caller provides fresh, target-scoped metadata and matching binding source.
// No publication, engine activation or source-map composition in this API.
function prepareGeneratedWeb(ts, root, index, bindingsSource, { declarations = [], defines = [], entryModules = [] } = {}, system = ts.sys) {
    root = path.resolve(system.realpath ? system.realpath(path.resolve(root)) : root);
    if (typeof bindingsSource !== 'string') throw Error('Expected generated bindings source');
    const event=s=>s.kind==='event'||[s.key,s.value,s.element].filter(Boolean).some(event);
    if(index.classes?.some(c=>c.fields?.some(f=>event(f.schema))))throw Error('EV3 event graph requires native artifact bootstrap; production Web module integration is EV5');
    const prepared = createPreparedWebSystem(root, defines, system);
    const bootstrap = generateRuntimeBootstrap(index, [], entryModules);
    const generated = [...bootstrap.files, {id: 'temp/generated/serialization-bindings.ts', source: bindingsSource}];
    const initialSystem = createVirtualModuleSystem(root, generated, new Map(), prepared.sys);
    const first = captureGraph(ts, root, initialSystem);
    const checked = createCheckedWebProgram(ts, root, first.graph, first.sources, declarations, initialSystem);
    const lowered = lowerComponentQueries(ts, checked.program, root, index.ids, initialSystem);
    generateRuntimeBootstrap(index, lowered.requiredInterfaceIds, entryModules); // validate active IDs
    const overrides = new Map(first.sources);
    for (const file of lowered.files) overrides.set(file.id, file.source);
    const finalSystem = createVirtualModuleSystem(root, generated, overrides, prepared.sys);
    const final = captureGraph(ts, root, finalSystem);
    const typecheck = createCheckedWebProgram(ts, root, final.graph, final.sources, declarations, finalSystem).summary;
    return { entry: ENTRY, system: finalSystem, graph: final.graph, sources: final.sources, typecheck,
        preparation: prepared.summary(), lowering: { classQueries: lowered.classQueries,
            interfaceQueries: lowered.interfaceQueries, requiredInterfaceIds: lowered.requiredInterfaceIds } };
}
module.exports = { prepareGeneratedWeb };
