# BF0 — Source capability inventory (HTML/WebGL2, audit only)

BF0 establishes a reproducible source inventory from the actual FC3
compiler input. It does **not** split, strip, load, initialize or unload
Engine executable modules at runtime. BF1–BF4 are the prerequisites for
qualifying a lazy module. No .data archive gains executable code.

## Actual source and tools

The scanner is `scripts/bundle-feature-stripping/bf0-inventory.mjs`.
It uses the pinned `@cocos/ccbuild@2.3.16` **StatsQuery**, not guessed
feature filenames: getFeatures/getFeatureUnits/getUnitsOfFeatures,
getOverriddenConstantsOfFeatures, evaluateIndexModuleSource. The package
version and Engine lock are checked. For module overrides the HTML5/BUILD
context is explicitly audited; only exact reviewed predicate strings and
literal paths may pass into upstream evaluateModuleOverrides (which uses
Function internally). The inactive mini-game template is recorded, never
evaluated. Native/WebGPU/minigame/spine alternatives and feature-specific
compile-time constants are not assumed to work in the managed FC3 host.

TypeScript 5.8.3 AST walks the real `exports`, `cocos`, `pal`, `vendor`,
`engine-features`, `extensions`, `external` and explicit root source files.
Value imports, re-exports, require (conservatively static), type-only
imports, literal/computed dynamic boundaries and declaration-only
implementations are distinguished. Static SCCs, module-to-unit edges,
source hashes, overlap with the mandatory FC3 host transfer closure,
external/native/WASM/virtual boundaries, lock versions when available,
and registration witnesses are deterministic. Sources are UTF-8,
CRLF normalized to LF for cross-host hashes; not optimized output or a
compiled size estimate. No arbitrary dependency code is executed. Native
external/WASM binaries are identified as boundaries, not recursively
treated as JavaScript or qualified. The full graph is a host report;
the compact checked summary is generated identically in both repos.

Reproduce with exact pinned tools installed locally; environment variables
point at trusted package directories (same semantic-index TypeScript as FC1):

    node scripts/bundle-feature-stripping/bf0-inventory.mjs <absolute-engine-root> summary.json full.json
    node --test scripts/bundle-feature-stripping/bf0-inventory.test.mjs

The optional COCOS_FEATURE_TYPESCRIPT / COCOS_BF0_CCBUILD paths may select
trusted installed TypeScript and ccbuild roots. The checked-in
bf0-capabilities.json pins the source graph and policy; tests compare a
fresh actual inventory and the Editor exact matching copy. Regenerate
both reports if these Engine source inputs, compiler toolchain, catalog
or classification change; never silently rely on stale audit results.

## Local measured source inventory (2027-01-02)

- 55 compiler features, 47 actual ccbuild feature units, 38 logical FC1–FC3
  feature IDs (these are different namespaces, not added together).
- 1,284 runtime-reachable inventory source files from all feature roots;
  642 in conservative FC3 boot source closure; 11,527,882 normalized source
  bytes, **not** build sizes.
- 7,198 static edges, 530 type-only edges, 28 dynamic edges, 35 static SCCs;
  zero AST parse diagnostics. 31 distinct nonlocal/virtual/computed
  boundaries with exact witness and boot edge counts.
- 353 class registration/lookup witnesses, 1,203 serialization metadata
  witnesses, 11 system-registration, 53 init-subscription, 8 asset loader
  registration, 306 legacy global assignments, 56 native symbols, 88 WASM
  boundary and 11 backend-call witnesses. Counts are potential source
  occurrences, not executed registrations or independent features.

Compiler classification (source-level advisory):

| Classification | Compiler features | Meaning |
|---|---|---|
| Resident | base, 2d, 3d, ui, custom-pipeline, gfx-webgl2, mask, rich-text | Six mandatory FC3 host features plus Mask/RichText conservative boot payload reach. |
| Lazy candidates | animation, skeletal-animation, audio, graphics, sorting-2d, tween, video, webview | Current FC3 optional statically admitted features with exclusive source roots. None executable-lazy qualified. |
| Unsupported | 39 other compiler features | No admitted FC3 managed WebGL2 compiler feature adapter (alternate renderers, physics backends, WASM/native, etc.). Source overlap does not enable them. |

Example actual Mask / RichText chains:
`exports/2d.ts → cocos/2d/index.ts → cocos/2d/components/index.ts → cocos/2d/components/deprecated.ts → cocos/2d/components/{mask,rich-text}.ts`.
Do not call these clean separate lazy chunks merely because exports include
distinct feature entry names. Graphics and sorting-2d have resident
shared roots plus exclusive sources; sorting-2d also has compile-time
constant requirements. BF2 must account for the exact shared closure,
cycles, global singletons, build flags and class ID registration.

## Initialization / registry constraints

The report pins real source path/line anchors, not guessed engine lifecycle:
- exports/base.ts imports predefine before core exports; game.ts runs
  pre/post Base, infrastructure (graphics device and AssetManager),
  subsystem (Director) then project-data init. The managed player reads
  archive/config, imports Engine, initializes game before scene deserialization
  and activates only afterward.
- class.ts registers class names/IDs; deserialize-dynamic.ts resolves
  js.getClassById; AssetManager.deserialize, ManagedGraphRegistry,
  CallableRegistry, hydrateNativeManagedOwners require admitted classes,
  managed schema and callables before hydration/lifecycle.
- AnimationManager and TweenSystem install Director systems in init-event
  callbacks; importing after the event has passed is not sufficient. BF4
  needs explicit once-only initialization adapters, cancellation and tests.
- Audio registers downloader/factory and AudioSource class metadata;
  video/webview have classes/loader/global hooks; shader pipeline uses
  device.createShader; 3D PhysX and 2D Box2D-WASM register selectors and
  PAL Web WASM instantiates executable bytes. Their presence in source is
  not proof of dynamic physical support.

## Editor / target policy

Addressables > Settings / Engine Features (BF0) is the authoritative
read-only capability location. Logical, compiler and source-module tabs
show placement, exact source/boot overlap, blockers, dependency units,
boot paths, class/registry witnesses, nonlocal boundaries and init anchors.
Search/filter and Copy source inventory JSON are available. No saved policy
fields yet (BF6), no mutation of AB1/AB8 profile or build route.
Build > Export Presets has the same read-only target matrix and link,
not a second authoring control.

All nine target entries disable Bundle Lazy. HTML/WebGL2 is **audit-only**
until BF3/BF4. WebGPU is unqualified; native Android/iOS/Windows/macOS/Linux
and mini-games display disabled hover reasons, including
`Only works on HTML/Web`. No fallback or automatic coercion of settings.
No compiled size estimates (null) or claims of unloading JS code. BF7
must bind executable chunks to installed application manifest; AB6 remains
signed data-only. Verifying bytes then importing an unpinned URL is not
execution-integrity proof; BF4 must qualify exact evaluated bytes and
transitive dependencies, including tampered transitive chunk and cached
evaluation failure vs retriable transport.

Next: **BF1 Bundle feature discovery**, evaluate exact per-logical-bundle
semantic/asset graph, shared demand, boot and dynamic-preserve reasons;
Unknown blocks stripping. BF0 does not authorize BF1 automatically.
