'use strict';
const path = require('node:path');
const GENERATED = Object.freeze([
    'temp/generated/interface-registry.ts',
    'temp/generated/serialization-bindings.ts',
    'temp/generated/runtime-bootstrap.ts',
]);
const EVENT_GENERATED = 'temp/generated/event-callables.ts';
const RESERVED = Object.freeze([...GENERATED,EVENT_GENERATED]);

// Explicit, build-local overlay for compiler resolution. No directory scans or
// filesystem writes; only three reserved generated files and existing sources.
function createVirtualModuleSystem(root, generated, overrides, system) {
    const canonical = file => path.resolve(system.realpath ? system.realpath(path.resolve(file)) : file);
    root = canonical(root);
    const fold = file => system.useCaseSensitiveFileNames === false ? file.toLowerCase() : file;
    const key = file => fold(path.resolve(file));
    const virtual = new Map(), dirs = new Map();

    // realpath alone cannot resolve a nonexistent generated file or directory.
    // Resolve its closest existing ancestor, then append the missing segments.
    // Keep lexical keys for insertion/validation so aliases cannot bypass the
    // canonical override and generated-parent checks.
    function canonicalCandidate(file) {
        let current = path.resolve(file);
        const suffix = [];
        while (!system.fileExists(current) && !system.directoryExists?.(current)) {
            const parent = path.dirname(current);
            if (parent === current) return path.resolve(file);
            suffix.push(path.basename(current));
            current = parent;
        }
        return path.join(canonical(current), ...suffix.reverse());
    }
    function lookup(map, file) {
        const direct = map.get(key(file));
        return direct ?? map.get(key(canonicalCandidate(file)));
    }
    function add(id, source, isGenerated) {
        if (typeof id !== 'string' || typeof source !== 'string' || !id || /[\\:\0]/.test(id) || id.split('/').some(p => !p || p === '.' || p === '..'))
            throw Error('Invalid virtual module: ' + id);
        const absolute = path.join(root, id), k = key(absolute);
        if (virtual.has(k)) throw Error('Duplicate virtual module: ' + id);
        if (isGenerated) {
            if (system.fileExists(absolute) || system.directoryExists?.(absolute)) throw Error('Generated path already exists: ' + id);
            for (let dir = path.dirname(absolute); key(dir) !== key(root); dir = path.dirname(dir)) {
                if (system.fileExists(dir) || key(canonicalCandidate(dir)) !== key(dir)) throw Error('Invalid generated parent: ' + dir);
                dirs.set(key(dir), dir);
            }
        } else if (!system.fileExists(absolute) || key(canonical(absolute)) !== k) {
            throw Error('Override must be an existing canonical project file: ' + id);
        }
        virtual.set(k, { absolute, source });
    }
    if (!Array.isArray(generated) || ![GENERATED.length,RESERVED.length].includes(generated.length)
        || !GENERATED.every(id => generated.some(f => f.id === id)) || generated.some(f=>!RESERVED.includes(f.id)))
        throw Error('Expected exactly three reserved generated modules, plus optional event registry');
    for (const file of generated) add(file.id, file.source, true);
    for (const [id, source] of overrides) {
        if (RESERVED.includes(id)) continue; // regenerated from the same metadata
        add(id, source, false);
    }
    return { ...system,
        fileExists(file) { return !!lookup(virtual, file) || system.fileExists(file); },
        readFile(file, ...args) { return lookup(virtual, file)?.source ?? system.readFile(file, ...args); },
        directoryExists(dir) { return !!lookup(dirs, dir) || !!system.directoryExists?.(dir); },
        realpath(file) { return lookup(virtual, file)?.absolute ?? lookup(dirs, file) ?? canonical(file); },
    };
}
module.exports = { GENERATED, EVENT_GENERATED, RESERVED, createVirtualModuleSystem };
