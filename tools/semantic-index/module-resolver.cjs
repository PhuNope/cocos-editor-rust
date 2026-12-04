'use strict';
// Host-only resolution spike. Runtime candidates are not a bundle/load guarantee.
const path = require('node:path');
const { isBuiltin } = require('node:module');
const VERSION = '5.8.3';
const profiles = Object.freeze({ web: Object.freeze(['browser']) });

function targetOptions(ts, target) {
    if (ts.version !== VERSION) throw Error(`Expected TypeScript ${VERSION}, got ${ts.version}`);
    if (!Object.hasOwn(profiles, target)) throw Error(`Unsupported module resolution target: ${target}`);
    return { module: ts.ModuleKind.Preserve, moduleResolution: ts.ModuleResolutionKind.Bundler,
        customConditions: [...profiles[target]], allowJs: true, resolveJsonModule: true,
        resolvePackageJsonExports: true, resolvePackageJsonImports: true };
}

function createModuleResolver(ts, root, target, system = ts.sys) {
    const options = targetOptions(ts, target);
    const canonical = file => path.resolve(system.realpath ? system.realpath(file) : file);
    root = canonical(root);
    const relative = file => {
        const rel = path.relative(root, canonical(file));
        if (rel === '..' || rel.startsWith('..' + path.sep) || path.isAbsolute(rel))
            throw Error(`Module outside project: ${file}`);
        return rel.split(path.sep).join('/');
    };
    function resolve(specifier, importer, kind = 'import') {
        const from = path.resolve(root, importer);
        const label = `${relative(from)} -> ${specifier} (${target}/${kind})`;
        const fail = message => { throw Error(`${label}: ${message}`); };
        if (!['import', 'require'].includes(kind)) fail('Unsupported resolution kind');
        if (typeof specifier !== 'string' || !specifier || specifier.includes('\\') || specifier.includes('\0')) fail('Invalid module specifier');
        if (/\.node$/i.test(specifier)) fail('Native Node addon is not portable');
        if (specifier === 'cc') return { kind: 'engine-external', specifier };
        if (isBuiltin(specifier) || specifier.startsWith('node:')) fail('Node builtin is not portable');
        if (specifier.startsWith('db://assets/')) {
            const segments = specifier.slice('db://assets/'.length).split('/');
            if (segments.some(s => !s || s === '.' || s === '..')) fail('Invalid asset alias');
            const asset = path.join(root, 'assets', ...segments);
            specifier = path.relative(path.dirname(from), asset).split(path.sep).join('/');
            if (!specifier.startsWith('.')) specifier = './' + specifier;
        } else if (path.isAbsolute(specifier) || /^[a-z][a-z0-9+.-]*:/i.test(specifier)) fail('Absolute path or URL is unsupported');
        const mode = kind === 'require' ? ts.ModuleKind.CommonJS : ts.ModuleKind.ESNext;
        const lookup = opts => ts.resolveModuleName(specifier, from, opts, system, undefined, undefined, mode).resolvedModule;
        const types = lookup(options);
        // Pinned compiler internal option: separate declaration preference from
        // candidate resolution; bundler must independently confirm this result.
        const runtime = lookup({ ...options, noDtsResolution: true });
        if (!runtime || /\.d\.[cm]?ts$/i.test(runtime.resolvedFileName)) fail('No runtime module resolved');
        if (!/\.(?:[cm]?[jt]s|json)$/i.test(runtime.resolvedFileName)) fail('Unsupported runtime module extension');
        return { kind: 'file', runtime: relative(runtime.resolvedFileName),
            types: types ? relative(types.resolvedFileName) : null };
    }
    return { resolve };
}
module.exports = { targetOptions, createModuleResolver };
