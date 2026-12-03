# Semantic index (S1/S1a recursive schema baseline)

Standalone host tool, not yet called by Editor/Build. Uses TypeScript 5.8.3 exactly; install in this tool directory (not game runtime), or pass a trusted absolute path to an installed TS 5.8.3 module. Node 18+ (tested on 22.16.0).

```sh
cd tools/semantic-index
npm install --ignore-scripts
npm test
node index.cjs /path/to/game/tsconfig.json /path/to/game/temp/semantic-index.json /path/to/game/settings/interface-ids.json
```

Alternative: set TYPESCRIPT_MODULE to absolute TS module path for tests, or pass it as fourth CLI argument. No automatic installation. Package pins version; lock generation pending. Use distinct output paths, don't overwrite existing project files. Keep settings/interface-ids.json in VCS; temp index regenerated. One writer per project. Only consume new output on successful exit. Writes individual files atomically, IDs first; not an atomic pair. TypeScript diagnostics block output. ID mapping retains old keys; rename/move migration not implemented. Keys relative to config root + symbol name, distinct modules distinct IDs. Do not delete ID mapping or use for another project.

## Metadata version 2

`index.cjs` discovers top-level local interfaces and registered classes; `schema.cjs` infers recursive schemas with TypeChecker. No source rewriting or runtime instantiation. Zero-argument SerializeReference: interfaces, registered plain and abstract classes, nullable values and arrays. SerializeRecord: Record, Partial<Record>, non-generic aliases, string/number/literal/enum keys. SerializeMap: generic SerializableMap (provisional symbol-name convention), primitive and managed object keys. Nested collections, typed scalars and inline registered plain class values. Metadata includes baseClassIds, abstract and provisional plain/external category. External asset/Node/Component/SO reference inference still unsupported. Explicit descriptors warn and skip. Undefined, ambiguous unions, nullable keys, finite unsafe record keys and unsupported types fail. Requires strictNullChecks.

Seven actual Node tests passed on TS 5.8.3. Tests use local stub decorators/Map. Not actual game runtime support. Symbol origin and class eligibility not verified; do not use this metadata as a constructor allowlist. No runtime code generation, ComponentQuery transform, public decorators, runtime codecs, Rust/Inspector/Build integration, general generic/namespace/merged interface, editor-only filtering, package/target resolution, incremental indexing or rename migration. See serialization roadmap checkpoint for limits.
