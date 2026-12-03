# Semantic index (S1/S1a canonical schema baseline)

Standalone host tool, not yet called by Editor/Build. Uses TypeScript 5.8.3 exactly; install in this tool directory (not game runtime), or pass a trusted absolute path to an installed TS 5.8.3 module. Node 18+ (tested on 22.16.0).

```sh
cd tools/semantic-index
npm install --ignore-scripts
npm test
node index.cjs /path/to/game/tsconfig.json /path/to/game/temp/semantic-index.json /path/to/game/settings/interface-ids.json
```

Alternative: set TYPESCRIPT_MODULE to absolute TS module path for tests, or pass it as fourth CLI argument. No automatic installation. Package pins version; lock generation pending. Use distinct output paths, don't overwrite existing project files. Keep settings/interface-ids.json in VCS; temp index regenerated. One writer per project. Only consume new output on successful exit. Writes individual files atomically, IDs first; not an atomic pair. TypeScript diagnostics block output. ID mapping retains old keys; rename/move migration not implemented. Keys relative to config root + symbol name, distinct modules distinct IDs. Do not delete ID mapping or use for another project.

## Metadata version 3

`index.cjs` handles discovery/CLI; `schema.cjs` handles recursive type inference; `symbols.cjs` resolves symbols from the configured cc module and heritage. Requires strictNullChecks. Aliased exports and standard destructured _decorator.ccclass supported. Local same-name classes/decorators/Map are not treated as engine exports. This is compiler identity, not a trust guarantee for the module configured in tsconfig.

Zero-argument SerializeReference supports registered plain classes marked ISerializable, abstract constraints, local interfaces, null and arrays. SerializeRecord supports Record/Partial, non-generic aliases and string/number/literal/enum keys; SerializeMap uses resolved cc SerializableMap symbol. Recursive values and reference keys supported. New external-reference descriptor (referenceKind scriptable/asset/node/component + classId) for registered subclasses and limited builtin IDs. SO host cannot contain direct/nested collection scene Node/Component references. Transitive data-class scope and runtime canonical asset lookup pending.

Metadata category, serializable and managedEligible are preliminary discovery, not runtime allowlist; required arguments/local inaccessible constructor, abstract and generic classes not eligible. Inherited constructor accessibility/full eligibility still require checks. Explicit decorators with arguments warn/skip. No real public decorators, Map class, codecs, generated registry, Rust/Inspector/Build integration, actual Cocos declarations validation, native load, general generics/packages/namespace/editor-only filtering, watcher, rename migration or target module resolver. Ten tests passed with actual TS5.8.3 using fixture ambient cc declarations, not game runtime. See serialization roadmap for limitations.
