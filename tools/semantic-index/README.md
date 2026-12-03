# Semantic index (S1a baseline)

Standalone host tool, not yet called by Editor/Build. Uses TypeScript 5.8.3 exactly; install in this tool directory (not game runtime), or pass a trusted absolute path to an installed TS 5.8.3 module. Node 18+ (tested on 22.16.0).

```sh
cd tools/semantic-index
npm install --ignore-scripts
npm test
node index.cjs /path/to/game/tsconfig.json /path/to/game/temp/semantic-index.json /path/to/game/settings/interface-ids.json
```

Alternative: set TYPESCRIPT_MODULE to absolute TS module path for tests, or pass it as fourth CLI argument. No automatic installation. Package pins version; lock generation pending. Use distinct output paths, don't overwrite existing project files. Keep settings/interface-ids.json in VCS; temp index regenerated. One writer per project. Only consume new output on successful exit. Writes individual files atomically, IDs first; not an atomic pair. TypeScript diagnostics block output. ID mapping retains old keys; rename/move migration not implemented. Keys relative to config root + symbol name, distinct modules distinct IDs. Do not delete ID mapping or use for another project.

Supports top-level project-local non-declaration interfaces and classes with literal ccclass IDs, explicit implements/heritage, import alias/type-only import, zero-arg SerializeReference fields typed interface|null or arrays thereof. Requires strictNullChecks. Decorator recognition by semantic symbol name, not origin validation. Explicit descriptor fields warn and are skipped. Output is discovery metadata: classes may be abstract or not eligible for managed serialization; do not use as constructor allowlist. No runtime code generation, ComponentQuery transform, Record/Map/abstract-class fields, generic interface specialization, merged interface or namespace support, package scanning, editor-only filtering, target resolution, incremental indexing, rename migration or Rust integration. Existing parser/build untouched. The test fixture declares local stub decorators solely to test semantic analysis, not runtime behavior. 4 tests pass in sandbox with actual compiler; Rust/E2 unavailable. No feature support claim for game runtime.
