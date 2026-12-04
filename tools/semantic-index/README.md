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

## Generated runtime bindings (opt-in baseline)

```sh
node generate.cjs /path/to/game/tsconfig.json /path/to/game/settings/interface-ids.json
```

Uses the same pinned compiler and persistent IDs as discovery. Optional third arg is absolute TypeScript module path. Generates game-root temp/generated/serialization-bindings.ts (keep out of VCS; retain settings/interface-ids.json). Compile generated module with project using same module resolver, import from a separate bootstrap after generation, use its managedBindings and hostSchemas to create ManagedGraphCodec with trusted host factory and optional preloaded external resolver. Generation alone does not compile/execute game code or register with Cocos. Ordinary discovery unchanged; strict binding mode merges inherited local fields and handles bare/no-arg cc property plus zero-arg serialization decorators. Named exported eligible concrete classes only; rejects explicit decorator options/unsupported fields and shadowing. All eligible classes imported, not target reachability filtered. Do not import generated module from analyzed game source; stale generated file ignored as root, so rename can regenerate. Nonzero exit means old output invalid. No automatic Editor/Build integration. See serialization roadmap for limitations.

npm test now runs 13 semantic and generator tests, including an actual shared runtime roundtrip with fixture cc native stubs. Existing runtime suite 20/20 also passed. Earlier statements about absent shared runtime APIs and generator are historical; standalone runtime and this opt-in generator are implemented, native integration remains pending.

## Internal Rust service staging CLI
`snapshot.cjs <tsconfig.json> <ids.json> <fresh-stage-directory> <absolute-typescript-module>` runs strict binding analysis and writes exclusive `index.json` / `bindings.ts.txt` without publishing the generated TS. Persistent ID mapping is updated only after successful staging. It is an internal CLI called by the Rust NodeSemanticGenerator; caller owns generation lock and must reject all output on nonzero exit. Do not run ordinary generator/discovery CLI concurrently against same ID mapping. Source is intended for `temp/generated/serialization-bindings.ts`, still must be compiled. 14 host tests expected (new staged CLI test added); see actual CI results before claiming pass.

## Semantic input fingerprint v1
Staged CLI now also writes fingerprint.txt (SHA-256 lowercase hex + LF). Optional final --check flag performs read-only reanalysis and rejects newly required interface IDs. Fingerprint covers observed TypeScript system/host reads and probes (including missing results), selected tool files, compiler entry, common root lockfiles and strict generated output; observations replayed before staging. Host-local only, not complete target-aware bundle fingerprint. Rust checked_snapshot reanalyzes and invalidates on mismatch/error; has_snapshot is not freshness. Do not race source edits or independent ID writers. 16 semantic/generator tests expected; check new CI results.

## Experimental M2a resolver

M2a Web resolver spike: tools/semantic-index/module-resolver.cjs exports targetOptions and createModuleResolver using pinned TS5.8.3 Bundler resolution, browser custom condition and per-edge import/require mode. Separate declaration and runtime candidates, project-relative canonical paths, local db://assets alias, JSON, exports encapsulation, nested npm resolution, cc external; reject Node builtins, missing/type-only modules, unsupported extensions/targets and out-of-project resolved paths. No module execution or install. Three actual local Node22.16.0 tests PASS using global TS5.8.3; CI npm test includes them. Standalone API only, not yet used by semantic Program or Build.

`createModuleResolver(ts, absoluteProjectRoot, 'web').resolve('package', 'assets/main.ts', 'import')` returns `{kind:'file',runtime,types}` or `{kind:'engine-external',specifier:'cc'}`. Use `require` as the third argument for static CommonJS edges. Errors are contextual; no source files are written. Run `npm test` with pinned compiler.

Limitations: compiler internal noDtsResolution option is pinned and tested, not a bundler runtime contract. TS extension substitution, package main/exports behavior are compiler candidates; legacy browser/module mappings, tsconfig paths/baseUrl, editor-only filtering, package imports/self refs acceptance, type-only edge skipping, dynamic import/require, graph traversal/cycle/identity, target capability beyond Web, bundler parity and real runtime remain pending. Reject hoisted/outside-project modules; canonical path check is not a filesystem sandbox. Node builtin list reflects host Node version. No native target enabled. Next M2b static AST dependency graph, diagnostics and fixture coverage; then M3 bundler spike and shared semantic/build integration.

## Experimental M2b dependency graph

M2b AST graph baseline: explicit runtime entry list, iterative traversal of local and transitive npm files through M2a resolver, source-positioned import/re-export/require/import-equals/literal dynamic import edges; explicit type-only declarations skipped, JSON validated, cc external, canonical module identity, deterministic graph v1 and iterative SCC including self loops. Computed dependencies, malformed syntax/JSON and unresolved reachable candidates fail with diagnostics. Limits 2048 modules, 16384 edges, 32 MiB decoded source text. Four local Node 22.16.0 / TS5.8.3 tests passed; host CI npm test extended. Standalone API, no Build activation.

`buildModuleGraph(ts, root, 'web', ['assets/main.ts'])` returns `{version:1,target,entries,modules,cycles}`. Each module contains canonical project-relative `id` and source-ordered `edges` with kind, specifier, line, column and resolution. Cycles are sorted strongly connected components, not enumerated paths. No generated files or execution.

Graph is conservative syntactic discovery, not emitted-code or runtime dependency proof. Bare require calls are treated as dependencies even if shadowed; aliases, require.resolve, module.require, eval, optional/computed loading forms and import attributes are not fully modeled. Explicit type-only declarations skipped, mixed named type specifiers retained conservatively, no TS emit or dead-code analysis; dynamic-import cycles are potential graph cycles, not proof of synchronous initialization failure. JSON lower-case extension assumed; canonicalization is not a sandbox; size limits checked after reads/AST parsing, not hard memory quotas. No editor-only filtering, target-specific globals/capability checks, transform parity, bundle execution or native integration. Next M2c capability validation and strict AST edge coverage, then M3 bundler parity.

## Experimental M2c Web capability validation

M2c Web portability baseline: opt-in buildPortableModuleGraph uses graph's same-read inspectModule hook. Conservative AST policy rejects direct Node global value references (process, Buffer, global, __dirname/__filename, setImmediate/clearImmediate), explicit global-object members, require aliases/property/optional calls, module references except module.exports, eval/Function and import.meta.resolve. Static require/module.exports remain candidates; graph rejects computed specifiers. Project assets/editor (case-insensitive) and .editor-only directories are rejected. Resolver explicitly diagnoses .node specifiers and tests backslash/NUL validation. Graph resolution/policy errors carry target and first-discovered entry-to-importer chain; JSON matching case-insensitive. Four actual local Node22.16.0/TS5.8.3 tests PASS; host npm test extended.

`buildPortableModuleGraph(ts, root, 'web', ['assets/main.ts'])` returns graph v1 or throws the first policy violation. Plain buildModuleGraph remains discovery; validateWebSource alone is not a syntax validator.

Conservative opt-in syntax policy, not security or proof of browser execution. Local bindings named process/Buffer/etc may be rejected; typeof guards/dead code not evaluated; indirect/global aliases/computed members/destructuring and platform API checks incomplete. No scope resolution, polyfills, transform parity, bundle execution or native target support. Explicit .node imports diagnosed; package exports resolving only to addons may give generic unresolved runtime diagnostics. Editor-only policy covers ordinary canonical assets paths, not hostile aliases or concurrent edits. Pinned TS expression-context helper; source parsed twice, not reread. One dependency chain, not all routes. Next M3 bundler/transpiler spike with real fixture execution/resolution parity. No Build activation or release.
