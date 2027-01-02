# Bundle Engine Feature Stripping (BF) roadmap

Requested after AB5/AB6. This is separate from FC3 static project feature
clipping and AB6 **data-only** signed archive generations. Complete the
Windows Editor first; HTML/WebGL2 qualification first. Do not change other
Editor platforms or enable unproven native/runtime targets.

## Goal

Do not include every optional Engine feature in the boot executable. Build
an immutable startup core and statically compiled dependency-closed Engine
ESM chunks. Bundle metadata declares the exact feature IDs/chunks/ABI needed
for that bundle. The loader requests and initializes missing chunks before
any native asset deserialization, managed graph hydration or scene/prefab
lifecycle, and shares the initialized feature across bundles. Boot-required
features remain in core. A physical .data archive is still data-only; the
separately sealed executable ESM module is not hidden in a .data patch.

## Addressables Settings (authoritative authoring location)

The feature-strip controls belong **inside Addressables Settings**, not a
separate global Build window. Package/profile Settings → Engine Features
defines the baseline; each logical bundle Inspector → Engine Features
inherits it and can override exact Engine feature IDs. Feature tree shows
category, direct/transitive dependency status, reason, resident/lazy
placement and measured/estimated bytes separately.

- Auto: infer from checked bundle and startup closure.
- Include: explicitly preserve in that bundle's lazy Engine closure.
- Strip: exclude from that bundle; if required by its actual graph, reject
  the draft/Analyze/Build with the dependency chain instead of silently
  restoring it. Package-level Strip conflicts with any required bundle
  Include until the owner resolves it.
- Force Boot: include as startup core resident, even if first used later.
- Inherit/Reset override: restore selected package policy.
- Search/filter feature tree; bulk include/strip only via explicit draft
  changes, review required/unused/shared badges; Save/Discard persists
  versioned Addressables settings with immutable snapshot and migration.
- Show shared feature modules once, report which bundles request them,
  and show native/platform-specific capability tooltip on each disabled
  feature or mode. Global Build reads the saved Addressables policy;
  it never overrides it behind the user's back.

Supported targets have an explicit capability matrix. Disabled targets show
a hover tooltip in Build/Addressables, e.g. `Only works on HTML/Web` or
`WebGPU unqualified`, `Native runtime does not support dynamic engine
modules`; never silently fall back or erase user settings. WebGL2 initial
implementation; WebGPU, native desktop/mobile and mini-game platforms
remain blocked until separately qualified. Do not pretend native linkers can
unload engine classes, symbols or graphics backends.

| Phase | Scope / completion evidence |
|---|---|
| **BF0 — Capability & source inventory** | Inspect FC3 ccbuild module graph, static imports, WASM/native dependencies, initialization order, singleton registrations, Cocos class/serialization registry, shader/physics/audio backends. Identify mandatory resident core vs truly lazy-capable vs unsupported. Editor target matrix and disabled hover tooltips. |
| **BF1 — Bundle feature discovery** | FC1 semantic/dependency graph evaluated by saved bundle, Prefab/Variant/SO, managed refs/events, dynamic preserve and startup services. Report per-bundle direct/transitive feature demand, reasons, conflicts, shared dependencies; explicit Unknown blocks stripping, not guessed. |
| **BF2 — Split build planner & ABI** | Startup closure + deterministic shared feature chunks; SCC/coalescing for cycles, one owner per feature, exact compiler/module/registry ABI, feature manifest and stable paths/hash; plan Full Engine, Project Clipped, Bundle Lazy (opt-in). Measure startup and total bytes separately. |
| **BF3 — Actual compiled WebGL2 split** | ccbuild produces real static ESM core and optional chunks, not placeholder JS or arbitrary CDN code. Strip optional exports from boot where possible, reject static coupling or dynamic native symbols. Validate declarations, pinned executable hashes, build manifests; native/device targets remain disabled. |
| **BF4 — Runtime feature registry & admission** | Initialize feature DAG exactly once (concurrent bundle dedup, cancellation, timeout/retry). Verify executable bytes against installed manifest before load; register component/class/callables/asset loaders before deserialization; wrong type/ABI/unknown feature rejects without partial activation, keep older working bundle. Runtime boot and actual lazy-load render/physics/audio fixtures. |
| **BF5 — Native AssetManager / Addressables parity** | ResourcePackage.LoadBundle/LoadAsset/Instantiate/LoadScene preflight lazy features and dependencies before activation. Preload feature option, refs/leases, shared feature reuse. Old assets stay valid during release. JS modules cannot truly unload; document resident modules; unload safe transient resources only, no false memory claims. |
| **BF6 — Addressables Settings / Analyze** | Package/profile Engine Features baseline and per-bundle inherited override (Auto/Include/Strip/Force Boot); feature tree and dependency/size tooltips, explicit include/strip conflicts, versioned settings Save/Discard, physical packing/Preview/Build Queue reads the same saved settings. Unsupported controls disabled with reason tooltip. No separate Build-window authority or fallback. |
| **BF7 — Installed ABI and signed content updates** | AB6 patch can require only feature chunks shipped/authorized in original app manifest; new executable or missing feature -> NEW_APP_REQUIRED (new player rebuild), never download arbitrary engine JS from data patch. Journal/cache coexist with pinned executable chunks, offline and prior generation handles. |
| **BF8 — Qualification & budgets** | Same game baseline FC3 vs BF: boot requests/bytes, late bundle/module requests, actual first playable frame/load latency, JS heap/GPU scope, reuse/rollback/missing feature, release artifact and Windows Editor CI. WebGL2 real regression; other targets remain unsupported until explicit evidence. |

### BF0 checkpoint
[BF0 source capability inventory](BF0_SOURCE_CAPABILITY_INVENTORY.md):
actual pinned ccbuild StatsQuery feature-unit graph and TypeScript AST,
boot source overlap/SCCs, source/registry/initialization/backend witnesses,
read-only Addressables Settings target matrix and disabled hover controls.
Source candidates only; no executable-split or lazy runtime qualification.
Next BF1 bundle feature discovery.

### BF1 checkpoint
[Saved bundle feature discovery](BF1_BUNDLE_FEATURE_DISCOVERY.md): advisory
per-logical-bundle and startup scope, direct/transitive reasons, observed vs
conservative compiler demand, shared dependencies, explicit Unknown/conflicts.
No executable feature stripping or lazy policy authoring; next BF2.

### BF2 checkpoint
[Split planner & source ABI](BF2_SPLIT_PLANNER_ABI.md): actual saved BF1 /
BF0 graph, deterministic core/deferred source-owner DAG, three mode
comparisons, source ABI and planned hashes/paths, exact source byte counts.
No executable bytes/installed ABI; next BF3 actual compiled WebGL2 split.

### BF3 checkpoint
[Actual compiled WebGL2 split](BF3_COMPILED_WEBGL2_SPLIT.md): pinned ccbuild
actual ESM, compiled graph and file/ABI verification, strict source-derived
declarations, detached comparison and actual Chromium import oracle.
No runtime bundle activation/player claim; next BF4.

### BF4 checkpoint
[Runtime feature registry & admission](BF4_RUNTIME_FEATURE_ADMISSION.md):
verified installed ESM/Blob DAG, feature and class registry, exact admission
pins, concurrent dedup, timeout/retry and fail-closed data preflight.
Real managed WebGL2 fixture; BF5 integrates AssetManager and Addressables.

### BF5 checkpoint
[Native AssetManager / Addressables admission](BF5_ADDRESSABLES_FEATURE_ADMISSION.md):
independently pinned BF4 and AB2 binding, complete bundle-class closure
preflight, ResourcePackage native loads, explicit preload and reference
leases; actual WebGL2 fixture across three physical archive modes.
BF6 owns saved policy and normal player packaging; JS modules stay resident.

### BF6 checkpoint
[Saved Addressables Engine Features](BF6_SAVED_ENGINE_FEATURE_POLICY.md):
versioned inherited profile/bundle policy, exact saved source Analyze and
normal Build Player/Preview path compiling the selected Engine and binding
verified CCDATA. Legacy omitted policy remains AB8; no fallback on policy
conflicts. BF7 owns installed-ABI signed updates; BF8 qualification separate.

### BF7 checkpoint
[Installed ABI signed content updates](BF7_INSTALLED_ABI_SIGNED_CONTENT.md):
signed exact compiled ABI/manifest/feature routes and next data binding,
durable verified same-origin installed-module cache, old leases and
generation journal; incompatible or executable demand requires new app.
BF8 owns production qualification; native and arbitrary code stay excluded.

### BF8 checkpoint
[Local WebGL2 qualification & performance budgets](BF8_WEBGL2_QUALIFICATION_BUDGETS.md):
same pinned FC3/Project Clipped/Bundle Lazy game and archives, actual
cold Chromium frames and response payload, late/repeated load/lease checks,
bounded optional renderer heap, worst-sample caps, exact local candidate
or blocked report. Paired Windows and BF7 signed rollback regression.
Managed WebGL2 only; device, native, WebGPU and production certification
remain unqualified. BF0–BF8 roadmap complete within this scope.
