# Roadmap — JavaScript modules & multi-platform game build

Status: **M1 baseline implemented; remainder planned**, 2026-12-03. Owner requirements: game scripts can import CommonJS/MJS and other JS libraries not dependent on Node.js; Rust Editor can build a game project for multiple platforms. This is the cross-repo roadmap source of truth. Engine plan: [cc-engine-custom](https://github.com/PhuNope/cc-engine-custom/blob/main/docs/DEVELOPMENT_PLAN.md). This document tracks implementation and acceptance separately.

## 1. Baseline and scope

Editor BuildOptions currently defaults to web and FsBuilder emits legacy HTML/preview plus optional native scene/prefab artifacts. E2 harness exists but runtime acceptance is pending. Engine has ccbuild and Cocos platform templates (Windows, Linux, macOS, Android, iOS, OHOS/HarmonyOS NEXT) and mini-game wrappers (WeChat, ByteDance, Alipay, Xiaomi). These files are starting points, not verified build targets. Do not require Cocos Creator GUI to ship a game; audit which existing Creator CLI/import tools, native external dependencies and licenses are available, then replace missing orchestration through documented adapters, not a new game engine.

## 2. Phase 4.0 / E5 — Project JS/TS library support

Goal: developers import ordinary portable JS/TS packages without manually converting CommonJS to ESM or copying source into engine. Both local files and package dependencies, including transitive dependencies, are supported through one resolver/bundler pipeline. Node.js may run npm, TS tooling, ccbuild and bundler **on the development host**; no requirement for Node, node_modules, require from Node, or native Node addons in a shipped game.

| Task | Implementation plan | Acceptance |
|---|---|---|
| M1 | Project package manifest and lockfile, package manager port; npm first, audit pnpm/yarn lock/workspace support later; explicit install/update/remove, offline cache, dependency tree, version conflicts. Keep engine and game dependencies separate. | Restore reproducibly from lockfile, IDE types resolve; missing/invalid dependency diagnostic. No implicit package lifecycle scripts without explicit trust/approval. |
| M2 | Shared module resolver: relative paths, db:// aliases, bare package names/subpaths, .js/.mjs/.cjs/.ts/.mts/.cts, JSON, package.json type/main/module/browser, exports/imports conditions, package self refs and transitive dependencies. Resolve conditional exports per target and import/require semantics, respect encapsulation. | Local and npm fixtures with ESM/CJS dual package, re-export, subpath, nested dependency, cycle and singleton identity. |
| M3 | Select a maintained JS bundler/transpiler after a spike (Rollup + CommonJS/node-resolve or esbuild are candidates, not chosen yet). Preserve Cocos decorators/metadata, stable script class IDs, existing directives/interface transforms, side effects, source maps, TS declarations/type checking. Use explicit adapter port and versioned build contract, not regex as a general module compiler. | ESM default/named import, CommonJS module.exports/exports/require (static), CJS↔ESM interop, JSON, UMD/IIFE via explicit wrapper/adapter, dynamic import chunks and circular dependencies. Test package side effects and initialization order; avoid duplicate cc runtime. |
| M4 | Target module output: ESM for modern Web when compatible; SystemJS or bundled script/loader for targets that need it (verify native JSB and mini-game constraints). Resolve static require at build time or provide bundled module registry, not Node require. Dynamic require with finite set via explicit mapping; unknown runtime paths, unsupported TLA or dynamic loading must diagnose. | Same library fixture executes in real preview and packaged game with identical results. No runtime Node installation. |
| M5 | Capability analysis for Node builtins (node:fs, fs, net, child_process etc.), native .node addons, platform globals and unsupported APIs; fail with dependency path/import/target and remediation. Optional explicitly approved portable polyfills only where semantics match; never silently fake fs/net. Browser/DOM/Worker/WebAssembly/network/crypto/Canvas APIs are target capabilities, not universally available. | Negative fixtures rejected before packaging; conditional browser exports and legitimate target-safe branches allowed; test reachable dependency graph, not blanket rejection of package names. |
| M6 | Build/Preview integration and tests, watch/incremental cache keyed by source+lock+target+engine/toolchain, source maps and package licenses/attribution. IDE TS aliases/types share resolution policy. | Real E2-derived scene with registered scripts using local .mjs/.cjs and pure JS package (e.g. lodash-es, gl-matrix, dayjs; exact test versions lock later). Both preview and release game run the same assertions. |

Compatibility goal is broad portable libraries, not a promise that every npm package works unchanged on every platform. Packages requiring Node-only APIs or platform APIs absent on a target must fail or use an explicit supported adapter. UMD/IIFE globals, computed require, eval, top-level await and native JS engine feature levels require target-specific evaluation. Do not add hidden Node runtime or silently discard imports.

## 3. Phase 8 / E6 — Game build architecture

Planned dependency flow:

Presentation Build Panel -> Application BuildService/BuildJob -> Build ports -> Infrastructure adapters.
Common pipeline: validate project/target/SDK -> resolve modules -> import assets + build bundles -> export scenes/prefabs -> build/select engine runtime -> bundle scripts -> target package/sign -> verify -> commit staged output/report.
Stage ordering may be refined after spike (e.g. class registration before deserialize); all targets share scene/asset/module pipeline and use target-specific packaging only.

Proposed ports (names not final): ModuleBundler, AssetImporter, EngineBuildPort, TargetPackager, ToolchainProbe, BuildExecutor. BuildTarget registry describes host/architecture, engine features, module format, graphics/API capability, SDK versions, output types. BuildProfile stores target, architecture/ABI, scene list/start scene, debug/release, defines, feature flags, resolution/orientation, app/package ID, version/build number, asset bundle/compression and signing reference. Migrate existing web BuildOptions without breaking preview. Use data-driven capability profiles and adapters, no target-specific branching in egui panels. No OS/SDK I/O in domain. External processes use argument arrays, bounded logs, async worker, cancellation, progress events; avoid shell injection, secrets in logs, and blocking UI. Per-target output/staging and atomic promotion where supported; failed preflight or package does not delete last good build. Record toolchain/engine/dependency fingerprints, warnings/errors and artifacts in BuildReport. Do not add credentials to source.

## 4. Target matrix (planned, none newly verified)

| Order | Target | Deliverable | Host / toolchain gate |
|---|---|---|---|
| 8.2 | Web desktop + mobile browser | HTML/JS/CSS/assets, deployable folder/zip | Node host tools, HTTP(S), browser runtime capability; WebGL/WASM as needed |
| 8.3 | Windows x64 (ARM64 after audit) | Native .exe + runtime/resources, optional package | Windows SDK/CMake/native compiler, matching JSB/external deps |
| 8.3 | Linux x64 (ARM64 after audit) | Native executable + resources, optional package | Linux CMake/compiler, graphics/system libraries |
| 8.3 | macOS arm64/x64 | .app, optional universal/.dmg after audit | macOS/Xcode/SDK, signing/notarization when needed |
| 8.4 | Android arm64-v8a + supported ABIs | Gradle project, APK debug, signed AAB/APK release | JDK/Android SDK/NDK/Gradle/CMake, version/ABI pinning, keystore reference |
| 8.4 | iOS/iPadOS | Xcode project, device/simulator build, .xcarchive/.ipa with signing | macOS/Xcode/SDK, provisioning/certificates for distribution |
| 8.5 | WeChat, ByteDance, Alipay, Xiaomi mini-game | Platform project directory/zip for official developer tools | Audit each wrapper, package size limits, platform APIs and SDK; no Node runtime |
| 8.5 | HarmonyOS / HarmonyOS NEXT | Platform project, HAP where supported | Audit corresponding engine template/native deps/DevEco SDK, signing |
| Later | Other targets (XR/consoles/store variants) | Only after capability, SDK and licensing audit | Explicit scope approval and verified target access |

Ordering is proposed: Web first establishes the common real game pipeline, then native desktop, mobile, mini-game/HarmonyOS. Target selection is independent of Editor host; only enable Build when available host toolchain supports it, otherwise offer project export where feasible or explicit remote/CI builder in a later milestone. No guarantee Windows can locally build signed iOS/macOS. No store upload/publish or automatic signing credential acquisition.

## 5. Acceptance / roadmap order

1. Finish actual Phase 3.4/E2 acceptance; fix Rust compile, native deserialize/instantiate, class and asset refs.
2. 4.0/E5 M1–M6; module pipeline baseline before 4.1; final real runtime parity jointly with 4/E3.
3. 4/E3 real preview, pause/step/hot reload; legacy fallback explicit until smoke pass.
4. 5 asset import/meta/UUID/bundle and actual asset-manager load; then Phase 8/E6 packaging. Animation/extension Phase 6/7 follows multi-platform priority, old numbering retained.
5. Each target: clean reproducible build; launch on real target or appropriate emulator; scene renders, JS/TS portable library executes, prefab/script/asset refs work, input/audio/platform paths verified as applicable; Debug/Release, source maps and signing behavior tested. Mark Supported only after acceptance; otherwise Planned/Experimental/Blocked with reason. CI matrix by host and SDK, no release of editor binaries or store publish without owner approval.

Security: package install requires user-selected dependencies; lock versions, opt-in lifecycle scripts, audit licenses and vulnerabilities; keep signing keys in host secret store or user-provided path, redact logs. Do not run untrusted editor extensions as part of game dependency resolution. Editor's own distribution/release is separate from building the user's game in Release mode. No change to Dashboard launch contract; future SDK manager integration can be proposed separately if needed.

## M1 implementation checkpoint — 2026-12-03

Build panel > Project packages (npm): initialize a missing package.json without overwriting, refresh direct dependency/devDependency list, create/update lockfile, restore with npm ci (requires lockfile), add/update exact stable x.y.z registry package or remove direct dependency. Uses existing project directory, not engine checkout, through PackageManager port and NpmPackages background worker. Explicit user clicks only; no automatic install during preview or Build. npm flags disable lifecycle scripts, audit/fund, workspace/global mode and enable lockfile. Restore replaces node_modules. Keep package.json and package-lock.json in project VCS, ignore node_modules. Existing manifests supported; more complex specs authored manually, not shell arguments.

Status/lockfile/node_modules indicators are existence only. npm validates lock consistency on ci; dependency tree, installed version verification, offline UI/cache policy, conflict diagnostics, cancellation, multi-process lock and transactional rollback are still pending. npm failures expose exit status rather than raw log (may contain credentials); use npm logs in a trusted terminal. Exact UI version excludes prerelease/ranges; npm manifest can represent other specs. No changes to game module resolver, bundler or runtime. No new engine dependencies.

Validation: direct npm 10.9.2 offline temporary project lock-only and ci with the same safety flags succeeded; a preinstall marker was not created. This was a host npm command smoke, not a Rust adapter execution. Three Rust unit tests added (name/version validation, flags, init no overwrite and missing lock), not run due missing Cargo/Rustc. E2 still blocked by toolchain and GitHub DNS; M1 baseline implemented independently. Next: acceptance of M1 and M2 resolver/bundler spike, not claim support until real runtime tests.

## Comprehensive roadmap coordination
Owner expanded scope on 2026-12-03: [EDITOR_CAPABILITY_ROADMAP.md](EDITOR_CAPABILITY_ROADMAP.md) defines G0–G3 and 9–17. M1–M6 and 8/E6 still required; Web production is G1, native target qualification G2, full 3D tooling later. Follow detailed dependencies rather than interpreting old phase ordering as a prohibition on 3D or tooling.

## S1a metadata generation dependency
M2/M3 share a pinned TypeScript Program/TypeChecker metadata pass for Editor indexing and Build. Automatic interface tokens, implementation registration and decorated field schema (including SerializeReference/Record/Map), compiler-aware generic interface query lowering, generated runtime registration before scene load. See [SERIALIZATION_ROADMAP.md](SERIALIZATION_ROADMAP.md), S1a; no manual IDs for ordinary TS authoring, no runtime compiler. Planned only.

S1a semantic index CLI baseline implemented and 4 tests passed using real TS5.8.3. Uses compiler resolution for semantic index only, not complete M2 target resolver or M3 bundler. See tools/semantic-index/README.md and serialization roadmap checkpoint.

S1/S1a index v2: recursive schemas and class ancestry, Record/Partial and SerializableMap discovery, 7 actual Node tests pass. Still standalone host CLI, not complete M2/M3 nor runtime registration. See serialization roadmap checkpoint.

S1/S1a v3 resolves configured cc symbols and external reference descriptors, preliminary class eligibility; 10 actual Node tests pass. Standalone host CLI only; M2/M3 resolution/bundler and runtime integration pending.

S1a strict generator baseline: tools/semantic-index/generate.cjs emits actual constructor imports and typed field/host bindings using TS Program/TypeChecker. Standalone CLI only; 13 semantic/generator tests and 20 runtime regressions pass. M2/M3 must integrate generation, target scope, import ordering and typecheck generated code. No automatic bootstrap or bundler yet.

S1a Rust metadata consumer baseline: versioned serde domain, validated candidate queries and bounded JSON file port. No Node invocation or Build/Preview activation. Five Rust integration tests added but NOT run (toolchain unavailable); see serialization checkpoint. G0 remains gate.

S1a generation service baseline: application port + blocking worker-oriented Node adapter stages strict index/source, validates successful outputs, persistent IDs and project-scoped snapshot invalidation. No automatic Build/Preview invocation or source/config/target fingerprint yet; CI actual Rust-to-Node test added, new results pending. See serialization checkpoint.

S1a compiler-observation fingerprint v1 and checked snapshot: SHA-256 of observed TypeScript config/source/resolution inputs, selected tooling and generated metadata/source; read-only reanalysis invalidates stale state. Not target/module-bundle closure or cache; M2/M3/M6 pending. New CI results required. Prior Rust generator service run 47126544124 green.

S1a/M3 opt-in Build/Browser Preview semantic preflight: refresh + read-only fingerprint check before old output clear, strict authored-source validation only, optional summary/report, host environment tool paths. Default legacy unaffected; no generated module publish/typecheck or target compiler/bundler. New tests/semantic_build.rs and actual Windows CI step pending. Next worker/staged output and M2/M3 target module closure. See SERIALIZATION_ROADMAP.md.

## M2a Web resolution spike — 2026-12-04

Prior cancellation/shutdown CI [47152720497](https://github.com/PhuNope/cocos-editor-rust/actions/runs/47152720497) SUCCESS. M2a Web resolver spike: tools/semantic-index/module-resolver.cjs exports targetOptions and createModuleResolver using pinned TS5.8.3 Bundler resolution, browser custom condition and per-edge import/require mode. Separate declaration and runtime candidates, project-relative canonical paths, local db://assets alias, JSON, exports encapsulation, nested npm resolution, cc external; reject Node builtins, missing/type-only modules, unsupported extensions/targets and out-of-project resolved paths. No module execution or install. Three actual local Node22.16.0 tests PASS using global TS5.8.3; CI npm test includes them. Standalone API only, not yet used by semantic Program or Build.

Limitations: compiler internal noDtsResolution option is pinned and tested, not a bundler runtime contract. TS extension substitution, package main/exports behavior are compiler candidates; legacy browser/module mappings, tsconfig paths/baseUrl, editor-only filtering, package imports/self refs acceptance, type-only edge skipping, dynamic import/require, graph traversal/cycle/identity, target capability beyond Web, bundler parity and real runtime remain pending. Reject hoisted/outside-project modules; canonical path check is not a filesystem sandbox. Node builtin list reflects host Node version. No native target enabled. Next M2b static AST dependency graph, diagnostics and fixture coverage; then M3 bundler spike and shared semantic/build integration.

## M2b AST module graph — 2026-12-04

Prior M2a host-tools job in CI [47160572296](https://github.com/PhuNope/cocos-editor-rust/actions/runs/47160572296) SUCCESS; Windows/Linux in progress at check. M2b AST graph baseline: explicit runtime entry list, iterative traversal of local and transitive npm files through M2a resolver, source-positioned import/re-export/require/import-equals/literal dynamic import edges; explicit type-only declarations skipped, JSON validated, cc external, canonical module identity, deterministic graph v1 and iterative SCC including self loops. Computed dependencies, malformed syntax/JSON and unresolved reachable candidates fail with diagnostics. Limits 2048 modules, 16384 edges, 32 MiB decoded source text. Four local Node 22.16.0 / TS5.8.3 tests passed; host CI npm test extended. Standalone API, no Build activation.

Local source/test blob hashes (verify uploaded content): 445b18572fcf713910abab8dcc3761e1f28758a2 / 3384b73579006b103c41c6d3d25e646d8274c141. Graph is conservative syntactic discovery, not emitted-code or runtime dependency proof. Bare require calls are treated as dependencies even if shadowed; aliases, require.resolve, module.require, eval, optional/computed loading forms and import attributes are not fully modeled. Explicit type-only declarations skipped, mixed named type specifiers retained conservatively, no TS emit or dead-code analysis; dynamic-import cycles are potential graph cycles, not proof of synchronous initialization failure. JSON lower-case extension assumed; canonicalization is not a sandbox; size limits checked after reads/AST parsing, not hard memory quotas. No editor-only filtering, target-specific globals/capability checks, transform parity, bundle execution or native integration. Next M2c capability validation and strict AST edge coverage, then M3 bundler parity.
