# Runtime serialization baseline tests (S1/S2)

Run from editor repository root after installing pinned TypeScript in tools/semantic-index (npm install --ignore-scripts in that tool directory). No runtime Node dependency.

```sh
node tools/semantic-index/node_modules/typescript/bin/tsc --strict --target ES2015 --module commonjs --experimentalDecorators --declaration --outDir tools/serialization-runtime/dist cocos-shared/engine-features/SerializableMap.ts cocos-shared/engine-features/SerializationMetadata.ts cocos-shared/engine-features/ManagedGraph.ts cocos-shared/engine-features/ManagedNativeRuntime.ts
node --test tools/serialization-runtime/runtime.test.cjs tools/serialization-runtime/native-runtime.test.cjs
```

Use an installed TypeScript 5.8.3 compiler path instead if available. Seven tests passed on Node22.16.0/TS5.8.3 with the same source/test blobs. Generated dist is disposable, do not commit. Test is independent of Cocos and does not prove native load.

ManagedGraphCodec takes explicit trusted class bindings, field descriptors and a new host factory for decode. Use one codec per host identity session; parse JSON first. Supports scalar, nullable, array and managed reference fields; aliasing/cycles, stable IDs, class/interface constraint, validation before allocation, callbacks after complete hydration. Does not support typed Record/Map persistence, external refs, inline object schema or Cocos loader integration yet. Runtime decorators only record field kinds; no automatic schema/registry integration yet. SerializableMap is usable as a collection with object identity, not automatically persisted. Do not pass graph documents to legacy deserializeValue or ScriptableObject.fromJson. Unknown/missing fields fail; editor recovery/migration remains planned. Trusted factories and hooks must avoid side effects outside the new graph and must not mutate input or other objects during traversal; codec cannot roll back user code. Quotas bound traversal count/depth, not input byte size. Host parser must bound file size and handle duplicate JSON keys where necessary.

## S3/S3b extension
Run the same compile command and node tests; 12/12 PASS now. ManagedGraphCodec handles recursive Record and SerializableMap using explicit typed key/value schemas. Record sorted wire entries, null-prototype runtime dictionary, required/partial key rules; Map ordered entries and shared managed ref IDs across keys/values/fields. Duplicate/unsafe/dangling keys fail preflight. Old graph tags preserved, new tags unsupported by older codec. External references, inline objects, generated bindings and native integration still pending. Earlier statement of no collection persistence superseded for supported schemas only.

## External reference baseline
The existing compile command follows the new ExternalReference.ts import automatically. 16/16 tests passed. Optional constructor parameter {scope,resolver} where scope is scene or asset; resolver supplies identify, resolve, isAssignable for preloaded instances. Fixture IDs are opaque, not actual Cocos UUIDs. No automatic loading or native integration; reject unresolved/alias/wrong-kind/class/duplicate refs before game allocation. Asset scope rejects non-null node/component references; schema-level transitive checks still pending. See serialization roadmap. Supersedes earlier no-external-ref statement only for standalone explicit resolver.

## Inline object and schema scope extension
Same compile command; 20/20 runtime tests passed. New object schema and tagged wire encode exact registered class by value, clone occurrences separately, preserve nested managed/external identities. Inline cycles rejected, managed cycles allowed. Asset-scope checks reachable class schemas and registered subtype constraints before data traversal, even for null/empty collection. Explicit trusted bindings only; no native loader or auto-generated registry.
