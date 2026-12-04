'use strict';
const path = require('node:path');
const GENERATED = Object.freeze([
    'temp/generated/interface-registry.ts',
    'temp/generated/serialization-bindings.ts',
    'temp/generated/runtime-bootstrap.ts',
]);

// Explicit, build-local overlay for compiler resolution. No directory scans or
// filesystem writes; only three reserved generated files and existing sources.
function createVirtualModuleSystem(root, generated, overrides, system) {
    const canonical = file => path.resolve(system.realpath ? system.realpath(file) : file);
    root = canonical(root);
    const fold = file => system.useCaseSensitiveFileNames === false ? file.toLowerCase() : file;
    const key = file => fold(path.resolve(file));
    const virtual = new Map(), dirs = new Map();
    function add(id, source, isGenerated) {
        if (typeof id !== 'string' || typeof source !== 'string' || !id || /[\\:\0]/.test(id) || id.split('/').some(p => !p || p === '.' || p === '..'))
            throw Error('Invalid virtual module: ' + id);
        const absolute = path.join(root, id), k = key(absolute);
        if (virtual.has(k)) throw Error('Duplicate virtual module: ' + id);
        if (isGenerated) {
            if (system.fileExists(absolute) || system.directoryExists?.(absolute)) throw Error('Generated path already exists: ' + id);
            for (let dir = path.dirname(absolute); key(dir) !== key(root); dir = path.dirname(dir)) {
                if (system.fileExists(dir) || key(canonical(dir)) !== key(dir)) throw Error('Invalid generated parent: ' + dir);
                dirs.set(key(dir), dir);
            }
        } else if (!system.fileExists(absolute) || key(canonical(absolute)) !== k) {
            throw Error('Override must be an existing canonical project file: ' + id);
        }
        virtual.set(k, { absolute, source });
    }
    if (!Array.isArray(generated) || generated.length !== GENERATED.length || !GENERATED.every(id => generated.some(f => f.id === id)))
        throw Error('Expected exactly three reserved generated modules');
    for (const file of generated) add(file.id, file.source, true);
    for (const [id, source] of overrides) {
        if (GENERATED.includes(id)) continue; // regenerated from the same metadata
        add(id, source, false);
    }
    return { ...system,
        fileExists(file) { return virtual.has(key(file)) || system.fileExists(file); },
        readFile(file, ...args) { return virtual.get(key(file))?.source ?? system.readFile(file, ...args); },
        directoryExists(dir) { return dirs.has(key(dir)) || !!system.directoryExists?.(dir); },
        realpath(file) { return virtual.get(key(file))?.absolute ?? dirs.get(key(file)) ?? canonical(file); },
    };
}
module.exports = { GENERATED, createVirtualModuleSystem };
