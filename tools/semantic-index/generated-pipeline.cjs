'use strict';
const path = require('node:path');
const {createHash}=require('node:crypto');
const { generateRuntimeBootstrap } = require('./runtime-bootstrap.cjs');
const { createVirtualModuleSystem, RESERVED } = require('./virtual-modules.cjs');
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
        if (RESERVED.includes(module.id)) continue;
        for (const edge of module.edges) if (edge.resolution.kind === 'file' && RESERVED.includes(edge.resolution.runtime))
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
    if(index.classes?.some(c=>c.fields?.some(f=>event(f.schema)))&&!index.eventArtifacts)throw Error('EV5 event graph requires checked generated callable registry');
    const prepared = createPreparedWebSystem(root, defines, system);
    const bootstrap = generateRuntimeBootstrap(index, [], entryModules);
    const generated = [...bootstrap.files, {id: 'temp/generated/serialization-bindings.ts', source: bindingsSource}];
    const overlays=new Map();
    if(index.eventArtifacts){
        const a=index.eventArtifacts;
        if(a.registry.file!=='temp/generated/event-callables.ts')throw Error('EV5 invalid generated registry path');
        generated.push({id:a.registry.file,source:a.registry.source});
        for(const o of a.overlays){
            if(!o.file.startsWith('assets/')||overlays.has(o.file))throw Error('EV5 invalid/duplicate callable overlay');
            const source=prepared.sys.readFile(path.join(root,o.file));
            if(source===undefined||createHash('sha256').update(source).digest('hex')!==o.sourceSha256)throw Error('EV5 stale callable overlay: '+o.file);
            overlays.set(o.file,o.source);
        }
    }
    const initialSystem = createVirtualModuleSystem(root, generated, overlays, prepared.sys);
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
