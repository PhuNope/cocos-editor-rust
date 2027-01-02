# Addressable content packages and .data archives — AB0–AB8
**2027-01-02 · Planned, owner request.** Refines CP0–CP4 / CP8–CP10, FC4–FC8 and Editor 5.10/8.6/8.9/15.8. One content system on existing Cocos V2 runtime, not another Legacy mode. Windows x64 Editor only; actual WebGL2 game first. Native game platforms, WebGPU, JS/WASM profile and arbitrary gameplay TypeScript keep independent WR/M/E/CP5–7 gates. No release, tag, CDN upload or deployment without owner. This is a design/phase roadmap, not a working archive switch.

## 1. Requirements and product decisions
- Addressables-style Build/Content Window: packages, collector groups, addressable entries, addresses/labels, logical bundles, build/load path profiles, physical archive groups, dependency analysis, versions, content build/update and reports.
- Keep logical bundle IDs separate from physical files. Three saved packing modes:
  - **PerBundle (default after qualification):** one .data for each included logical bundle.
  - **PackAll:** one .data containing ALL selected logical bundles, startup content and shared dependencies in the compatible build delivery scope.
  - **Custom:** create named archive groups and choose any nonempty set of logical bundle IDs per group; drag/move a bundle between groups, never duplicate it. Unassigned bundles each produce their own .data.
- For a local PackAll + FullFile build, one actual successful HTTP GET for the entire **bundle resource payload** after bootstrap on a cold cache; zero on a verified cache hit. The archive contains its index/catalog. HTML, Engine/gameplay JS, WASM when selected, bootstrap/trust config and optional remote version requests are outside the bundled payload. Not a claim that the entire executable website is a single request. Runtime scene/sprite/mesh/audio/effect/texture/etc payloads must actually use the archive reader, not remain loose downloads.
- FullFile is default; explicitly selectable Range mode (after qualification) can issue multiple requests and requires valid HTTP Range/identity encoding. PackAll may trade fewer requests for a larger first download/patch and storage cost; no promise of faster loading. Preserve separate package/generation/trust/channel/local-vs-remote/optional delivery policies. Reject mixing incompatible scopes into one archive, show diagnostic. To get one file across all build bundles, select one compatible content scope. No surprise boot download of optional DLC.
- All modes load through the same resource API and resolver; no loose-file fallback, no silent alternate graphics/physics/runtime adapter, no source files merely renamed to .data.

### Example
For logical main, ui, characters, levels, audio; shared is a generated logical dependency bundle when needed:

| Mode | Output aliases (real immutable names may append hash) |
|---|---|
| PerBundle | main.data, ui.data, characters.data, levels.data, audio.data, shared.data |
| PackAll | game.data (all six logical bundles) |
| Custom | frontend.data (main + ui), characters.data, levels.data, audio.data, shared.data |

Actual output count includes generated shared bundles. UUIDs, addresses, types, dependency edges, callable identities and runtime loading are identical across modes. The URI may be data/frontend.<sha256>.data with frontend.data the stable human-facing alias. Validate case-fold and DOS reserved names, invalid paths, duplicate group membership and collision with unassigned defaults. No automatic address changes on renaming assets.

## 2. Source study: YooAsset and Unity
Reviewed actual source [YooAsset yoo3, 8cb910de899050d95b01644e7a3bd7a643f226c0](https://github.com/tuyoogame/YooAsset/tree/8cb910de899050d95b01644e7a3bd7a643f226c0), Apache-2.0 license. Source-design reference only, not a runtime dependency, stable-version claim or Unity AssetBundle compatibility. If source is copied later, separately review license/attribution and notices. Implement equivalent concepts against existing Cocos native AssetManager, not copy Unity C#.

| Source actually examined | Adaptation |
|---|---|
| [DefaultBundlePackRule](https://github.com/tuyoogame/YooAsset/blob/8cb910de899050d95b01644e7a3bd7a643f226c0/Assets/YooAsset/Editor/BundleCollector/DefaultRules/DefaultBundlePackRule.cs) / BundleCollector | Collector folder/file/group, pack/filter/address rules. Separate logical bundle planning and physical archive grouping. |
| [ArchiveFileBuildPipeline](https://github.com/tuyoogame/YooAsset/blob/8cb910de899050d95b01644e7a3bd7a643f226c0/Assets/YooAsset/Editor/BundleBuilder/BuildPipeline/ArchiveFileBuildPipeline/ArchiveFileBuildPipeline.cs), [ArchiveFileBuildHelper](https://github.com/tuyoogame/YooAsset/blob/8cb910de899050d95b01644e7a3bd7a643f226c0/Assets/YooAsset/Editor/BundleBuilder/BuildPipeline/ArchiveFileBuildPipeline/ArchiveFileBuildHelper.cs), [TaskBuilding_AFBP](https://github.com/tuyoogame/YooAsset/blob/8cb910de899050d95b01644e7a3bd7a643f226c0/Assets/YooAsset/Editor/BundleBuilder/BuildPipeline/ArchiveFileBuildPipeline/BuildTasks/TaskBuilding_AFBP.cs) | Actual archive pipeline: deterministic sort, header/index offset/length, alignment, streaming copy, separate hash/manifest/report/package/catalog tasks. YooAsset groups raw files under a logical bundle name. Cocos adds a second physical grouping layer across any logical bundle IDs. |
| [ArchiveBundleHelper](https://github.com/tuyoogame/YooAsset/blob/8cb910de899050d95b01644e7a3bd7a643f226c0/Assets/YooAsset/Runtime/BundleHandle/Services/ArchiveBundleHandle/ArchiveBundleHelper.cs), [ArchiveBundle](https://github.com/tuyoogame/YooAsset/blob/8cb910de899050d95b01644e7a3bd7a643f226c0/Assets/YooAsset/Runtime/BundleHandle/Services/ArchiveBundleHandle/ArchiveBundle.cs) | Versioned magic, bounded child ranges, file/memory slice access and lazy materialization/cache. Its child CRC is reserved, not checked at runtime in reviewed revision. Cocos requires strict disjoint ranges and encoded/decoded SHA-256 plus independent trust signature/pin; no YARK compatibility. |
| [PackageManifest](https://github.com/tuyoogame/YooAsset/blob/8cb910de899050d95b01644e7a3bd7a643f226c0/Assets/YooAsset/Runtime/ResourcePackage/PackageManifest.cs), [ResourcePackage](https://github.com/tuyoogame/YooAsset/blob/8cb910de899050d95b01644e7a3bd7a643f226c0/Assets/YooAsset/Runtime/ResourcePackage/ResourcePackage.cs) | Manifest maps addresses/GUID, bundle and version; explicit initialize/load/update/download/unload. Cocos typed UUID/subasset/address, immutable catalog, generation leases. |
| [ResourceManager](https://github.com/tuyoogame/YooAsset/blob/8cb910de899050d95b01644e7a3bd7a643f226c0/Assets/YooAsset/Runtime/ResourceManager/ResourceManager.cs), [LoadBundleOperation](https://github.com/tuyoogame/YooAsset/blob/8cb910de899050d95b01644e7a3bd7a643f226c0/Assets/YooAsset/Runtime/ResourceManager/Operations/Internal/LoadBundleOperation.cs), [ProviderBase](https://github.com/tuyoogame/YooAsset/blob/8cb910de899050d95b01644e7a3bd7a643f226c0/Assets/YooAsset/Runtime/ResourceManager/Providers/ProviderBase.cs) | Provider/loader reuse, main/dependency leases, reference counts and async scheduling. Archive, logical bundle, native asset/instance handles have separate ownership. |
| [IFileSystem](https://github.com/tuyoogame/YooAsset/blob/8cb910de899050d95b01644e7a3bd7a643f226c0/Assets/YooAsset/Runtime/FileSystem/Interfaces/IFileSystem.cs), [WebNetworkFileSystem](https://github.com/tuyoogame/YooAsset/blob/8cb910de899050d95b01644e7a3bd7a643f226c0/Assets/YooAsset/Runtime/FileSystem/Services/WebNetworkFileSystem/WebNetworkFileSystem.cs), [DownloaderOperation](https://github.com/tuyoogame/YooAsset/blob/8cb910de899050d95b01644e7a3bd7a643f226c0/Assets/YooAsset/Runtime/ResourcePackage/Operations/DownloaderOperation.cs) | Provider/cache/delivery separation, concurrency, retries, progress bytes/count, explicit init/version/update/cancel. Web full fetch to staged storage; optional qualified partial reads. |

Unity UX inspiration: [Addressables Groups packing](https://docs.unity3d.com/Packages/com.unity.addressables@1.21/manual/PackingGroupsAsBundles.html), [BundledAssetGroupSchema](https://docs.unity3d.com/Packages/com.unity.addressables@1.21/api/UnityEditor.AddressableAssets.Settings.GroupSchemas.BundledAssetGroupSchema.html). Groups, labels, addresses, profiles, packing/loading and update controls inspire the window; physical multi-bundle .data is our independent extension.

## 3. Existing seams and migration
Baseline Editor [25f2999](https://github.com/PhuNope/cocos-editor-rust/commit/25f2999002a36234b9692e5ea7ce11fc419198a6), Engine [8584ee2](https://github.com/PhuNope/cc-engine-custom/commit/8584ee20299ff95243bf85fa62b4ba9e63d610c9); FC8 Windows paired PASS.
- Editor src/application/asset_bundles.rs: existing BundleConfig v1, root UUID/implicit main, declared DAG, dependency report; infrastructure/asset_bundles.rs store and presentation/panels/asset_bundles.rs authoring. Extend with address/label/collector/package metadata and checked version migration/backup; no second database.
- src/application/export_presets.rs + presentation/panels/build/export_presets.rs: saved presets, build queue, FC6 limits, FC8 local production panel. Add saved archive packing/delivery profile, immutable snapshot and explicit Save/Discard. Until actual gate do not enable or claim physical archive default. Previous published builds untouched, rebuild needed.
- src/infrastructure/build/export.rs and export/{resources,installed,readiness,size_report,production_package}.rs: FC4/5/6/8 inventory, exact hash and rollback. Update those contracts together; do not reinterpret previous receipt hash/version. Engine scripts/feature-clipping/resource-plan.mjs and scripts/managed-game/{export-server,fc5-contract,fc5-resource-loader}.mjs already implement verified objects, alias graph, signed data admission, but do not implement full archive-native bundle loading. Use them as input/verification, not competing branches.
- cocos/asset/asset-manager/{asset-manager,bundle}.ts: exact native request/admission/dependency/release bridge. No second native deserializer. AB0 captures every actual shipped content fetch (scene, Sprite/mesh/material/effect/animation/audio/font/texture, etc), separate source extras from runtime objects, route boot and runtime payload through verified reader. Simply archiving FC4 resources/shared/*.bin while actual player still fetches scene/sprites separately fails AB4. JS, core bootstrap and qualified runtime executable binaries remain separate. CP5 executable modules aren't data.

## 4. Contract and archive representation
Versioned canonical data:
- ContentPackage: stable packageId, target/backend/runtime profile, generation/version/monotonic sequence, feature/compiler/registry/WR ABI, manifest identity, local/remote trust/channel and delivery policy.
- AddressableEntry: stable source UUID/subasset/type, unique package-scoped normalized address, label set, logical bundleId and typed dependencies. Reference by exact UUID/type first; explicit reviewed address alias, no runtime path guessing. Duplicate or ambiguous IDs/addresses/types rejected; dependency-only objects need not be public addresses.
- LogicalBundle: stable bundleId, addresses and owned object IDs, dependency bundle IDs, logical hash, activation policy. Deterministic closure, exclude editor-only, diagnose missing refs/cycles (SCC coalescing only if explicitly defined later); deterministic shared owner for byte-identical and compatible imported objects, no hidden duplication. Per-bundle may include generated shared archive; PackAll includes it.
- ArchivePackingProfile v1: id, mode per-bundle/pack-all/custom, archiveGroup IDs/aliases and exact member bundle IDs, compatible delivery scope, transfer mode, codec, cache/transport/memory budgets, boot/preload labels. Every included bundle maps exactly once, unassigned custom members mapped individually, hidden assignments in non-custom modes rejected; stale removed member diagnostic, explicit validation.
- PhysicalArchive: immutable relative URL, encoded whole-file SHA-256 and bytes, index SHA/bytes, contained bundle IDs, distinct dependent archives, object rows mapping typed identities to encoded/decoded bytes/offsets. PackageCatalog binds package/version/target/compiler/registry/WR/FC ABI and typed asset->bundle->archive/object graph. Deterministic sorted explicit canonical UTF-8 JSON, duplicate keys/invalid UTF8/prototype reserved keys, unsafe paths and integer overflow reject; source bytes distinct from actual packed bytes.

### CCDATA v1 proposed golden format
Fixed 64-byte little-endian header, independent of compression:
~~~text
offset size  field
0      8     ASCII CCDATA01
8      2     version = 1
10     2     reserved flags/codec capability (0 initially)
12     4     entry count
16     8     indexOffset = 64
24     8     indexLength
32     8     payloadOffset (16-byte aligned)
40     8     fileLength
48     16    reserved zero
~~~
Bounded canonical index/catalog, zero alignment padding, deterministically ordered independent object frames. Rows contain object ID/hash, codec, encoded+decoded SHA/length, absolute offset, type/kind and logical owners/aliases. Validate header/version/flags, quotas of FC4/FC8 until measured, entry count and index bytes, checked ranges/no overlaps/duplicates/overflow/unsafe JS integers, exact data boundaries, zero padding, decoded caps before materialization. Never extract arbitrary paths; read verified slices. Initial codec none, later per-object Deflate/Brotli only with actual support and measured decompression/time/memory. Optional authenticated encryption explicit future task, off by default; no promise of secrecy for client keys. Never whole-container compress when seeking. HTTP compression separate from archive codec; Range requires identity encoding.

For local PackAll embed the full selected logical catalog and routing table in index, referencing its own archive only by stable local archive ID (never its own whole-file/index hash). Trusted bootstrap separately pins URL/length/whole hash/index hash, no separate content catalog GET. For every mode the embedded index excludes self-hashes and signature bytes that would cause a cycle. For multi archive include pinned catalog/route map in bootstrap; archive indexes bind membership. Remote signed catalog references immutable archive hashes; signatures/trust anchors outside self-hashed bytes; no hash cycle. Existing FC5 independently pinned Ed25519 signer, ABI and monotonic generation policy reused. Whole SHA integrity is not publisher authentication without trusted pin/signature.

## 5. Windows Addressables Build Window
**Window > Asset Management > Addressables / Build** integrates existing GD15 export queue, FC2/6/8, not new competing worker.

- Left tree: package -> groups -> logical bundles; search/filter names/labels/type; local/remote, Boot/OnDemand, add/rename/duplicate/remove, drag files/folders from Assets; shared dependency group visible, dependency debugging. 
- Center table: address, path, UUID/subasset, type, labels, group/bundle, dependencies/used by, source/imported/actual packed bytes; multi-select/batch edit, address/collector rules, immutable UUID. Duplicate/missing/type/dependency warnings. Detached draft + Save/Discard; use existing command model, no unreviewed writes.
- Right Build Profile: preset, startup scene, target, Debug/Release, content package/version, feature profile, Build & Load Path profiles, local/remote/base prefix, compression none first, FullFile/Range (gated), memory/cache budgets, concurrency/retry/timeout and optional prefetch labels. No secrets in project.
- Radio **Per Bundle (Default) / Pack All / Custom**. Custom archive cards with name and selected logical bundle rows, drag bundle to move between groups; create/remove archive returns unassigned, membership/duplicates/mixed policies validated. Preserve detached custom draft when switching modes; explicit save. Preview exact computed archive count, group membership, generated shared archive and logical dependencies, predicted bytes labelled source estimate. 
- Bottom Analyze/Validate, Build Content, Build Player + Content, Update Previous Build (staged local diff, no auto deploy), cancellation/progress, build report/size analyzer, Open Output, clear only unpinned cache via explicit action. Compare previous build (affected archives, reuse, boot/download bytes), exact receipt/manifest; stale/invalid builds fail before publication. 
- Editor simulation explicit diagnostic using same IDs/handle API; Packed Preview actual same selected catalog/archive/runtime as player; no runtime fallback to files if packed verification fails. Native Windows pointer/save/reopen tests.

## 6. Runtime management, transport and update
Proposed public facade (adapt names to engine conventions with explicit access modifiers on touched classes):
~~~ts
const pkg = await ContentPackages.InitializeAsync({ id: 'main', profile: 'web-release' });
const card = await pkg.InstantiateAsync<Prefab>('shop/card');
const tex = await pkg.LoadAssetAsync<SpriteFrame>('ui/icon');
await pkg.PreloadAsync({ labels: ['boot'] });
card.Release(); tex.Release();
await pkg.UnloadUnusedAsync();
~~~
- Versioned ResourcePackage, exact typed AssetReference<T> (package+UUID/subasset+type), GetPackage, initialize/request version/load pinned catalog, GetAssetInfos/label, GetDownloadSize, LoadBundleAsync, LoadAssetAsync<T>, LoadSubAssetsAsync, LoadByLabelAsync, InstantiateAsync, LoadSceneAsync/unload, PreloadAsync, CreateDownloader, Release/UnloadUnused. Real runtime validation, generic T alone insufficient. Native AssetManager references/dependency resolution before onLoad/onEnable; no half activation.
- Archive open/download cache keyed packageId+generation+archiveHash; logical bundle lease keyed bundleId, asset/instance lease by UUID/subasset/type, independent ownership. Reuse in-flight operation, cancel individual waiter without aborting others, bounded retries/timeout/concurrency, progress actual downloaded/verified count/bytes. Last waiter may abort; failed in-flight promises evicted for explicit retry. Release double-call idempotent, unload native objects only when all dependents/instances/scene leases released. Old generation retained while leased, only unpinned cache evictable.
- Provider ports OpenArchive/ReadVerifiedObject/Close, CatalogProvider, ArchiveStore, AssetManager loader bridge: local install, Web FullFile network/cache, later native adapters. FullFile fetch once, stream to verified temporary persistent store or bounded memory mode, incremental SHA worker/provider, commit only after exact complete bytes/hash/index, lazy slice/decode without holding all decoded assets in RAM. Browser storage/SHA support missing: explicit bounded policy or error, no silent huge allocation. CacheStorage/IndexedDB/OPFS candidate capability review; no claimed browser parity until actual tests.
- Explicit Range: 206/Content-Range/416, identity encoding, archive immutable hash/ETag and authenticated pinned index + encoded/decoded per-object digest, no unverified partial asset exposed. Unexpected 200 rejected unless explicitly allowed full fetch within budget, no silent fallback. Server request instrumentation counts actual GETs; single full GET per archive on cold cache, zero verified cache hit. No arbitrary source path or unexpected download origin. 
- Remote data-only FC5 signature, exact feature/compiler/type/callable/WR ABI and generation floor; NEW_APP_REQUIRED for stripped/incompatible capability; no executable payload disguised as data. Version fetch, signed catalog compare/diff, staged archive downloads with retry/progress/verification/resume only on authenticated partial identity, atomic catalog admission and rollback. Offline previous version only explicitly allowed/verified, running leases pinned old.
- Compare previous build by immutable archive hashes (reuse unchanged), affected archives re-packed. A 1 KB change inside PackAll may mean full archive transfer; per-bundle/custom reduce patch granularity. Incremental update plan, cache reuse, staged failure preserves old. Object/chunk-level deltas only later experiment after baseline; not v1 default. No automatic deploy/upload.
- Build/Resource Analyzer reports archive count, source/retained/unique/actual installed bytes, raw/gzip/Brotli served, cold/warm actual HTTP request count, boot/prefetch/update bytes, time to first scene/render, current/peak sampled RSS, JS heap, cache/decoded bytes/leases; GPU unknown null. Exact receipt and same scene/profile compare, never guessed FPS/savings.

## 7. Implementation phases and acceptance
Each named phase full code then comprehensive test/build; maintain exact regressions, no weakening oracle. AB0/AB1 independent while WR1b and M5 pending. AB4 real arbitrary game integration waits M5/M6 and asset support; no fake qualification. AB6 builds on FC5/CP policy. Engine WebGL2 first and Windows Editor CI.

| Phase | Scope, implementation and acceptance |
|---|---|
| **AB0 — Source audit & contract** | Pin source, map actual boot/resource fetch paths from GD15/FC4/5/8 (EV5, native data, scene and all actual runtime objects vs raw extras), baseline measured cold/warm HTTP, wire/header/catalog/trust/ABI specs, compatibility/migration. Cross-repo golden positive/negative fixtures and explicit unsupported features. No new runtime switch. |
| **AB1 — Addressable groups & packing planner** | Rust DTO/config v2 with checked migration and Engine-owned deterministic planner; collect/address/filter/label/import type/dependency graph, generated shared owner, 3 exact modes/custom group mapping. Golden cross-repo roundtrip and same UUID/type/graph across modes; duplicate/cycle/missing/mixed-policy/stale profile rejected; saved custom groups reopen. |
| **AB2 — Physical .data writer & readback** | Staged streaming writer + bounded verified reader (header, index, offsets, hashes, exact bytes), resource closure/actual admitted content, same-filesystem publication and rollback. Actual archive count/membership/zero duplicate loose payload, deterministic repeat hash, shared object dedup; invalid ranges/overflow/tamper/codec/name/quotas/changed source negative tests; failed output preserves prior. Rust/Node golden interop. Not yet game-qualified. |
| **AB3 — Archive providers / Download & Cache** | FullFile one transfer per hash, staged storage & lazy slice, shared concurrent loader, progress/abort/retry/timeout/offline/cache quota. Optional verified Range with HTTP server changes. Real browser HTTP requests, shared waiters/cancel/hit/miss/corrupt/offline/truncated/invalid Range/200 rejection, actual bytes and zero duplicate fetch. |
| **AB4 — Runtime AssetManager lifecycle** | ResourcePackage typed facade, native scene/prefab/material/texture/SO/managed graphs & events resolution and dependency ownership, archive boot loader. Actual Chromium same fixture loaded all three modes, render/interactions, one cold data GET PackAll after bootstrap, no loose content fetch, multi-bundle shared leases, unload/Cancel/release, wrong type/missing asset no partial lifecycle. Arbitrary authored TS waits M5/M6. |
| **AB5 — Addressables Build Window** | Windows egui package/groups/address/labels/collector tree, inspector, packing profile & drag custom groups, Build Content/Player + Content/Update Prev/Analyze, detached Save and snapshot, cancellation, report/packed preview. Real pointer/save/reopen/invalid group tests and actual same archives loaded through Preview and Build (no fake build worker). |
| **AB6 — Signed content update & remote cache** | FC5 ABI migration, versioned remote archive catalog/generation, compare previous/reuse hashes, staged signed data install and atomic admission/rollback with existing journal/floor, local HTTP simulation only. Actual v1→v2→v3, one-byte change changes expected archive and measured downloads each mode, tamper/mismatch/replay/crash/cancel/offline preserves old, live old handles remain valid. NEW_APP_REQUIRED diagnostics. |
| **AB7 — Qualification/FC6/FC8 integration** | Extend sealed receipts/readiness, actual size totals/transport, FC8 signing/promotion, WR profile pin/ABI when qualified, resource profiler/lease counters and size budget rollback. Actual 3-mode build/browser and production package evidence, memory measured separately, no native claims without SDK tests. |
| **AB8 — Full regression, migration, docs** | Same-source/profile fixture with boot/lazy/shared/DLC, cold/warm, update/cache/leak/stale tests, benchmark measured boot/total/patch/request/time/memory, publish Windows Editor ZIP and real archive demo after tests. Retire loose resource route only after archive-qualified path parity, retain old receipt reader/offline migration as needed. No legacy runtime fallback or auto deploy. Further chunk delta, authenticated encryption/codecs and native devices only independently qualified. |

### Code boundaries for implementers
Proposed Engine modules cocos/asset/asset-manager/content-package/ (catalog, provider ports, reader, operations, leases, AssetManager bridge), scripts/content-addressables/ (planner/writer/verify/update CLI, cross-repo golden tests). Reuse FC4/5 source and validation and feature clipping/module export registration; no second deserializer. Rust src/domain/content_addressables/ (pure models), src/application/content_addressables.rs (snapshot/services/ports), src/infrastructure/content_addressables/ (checked stores/worker), src/presentation/panels/addressables/ (egui). Reuse asset_bundles, GD15/FC2/6/8, UUID index and queue; exact schema bump and backup/migration. Existing Cocos style/lifecycle; new/touched class members explicit public/protected/private; custom facade PascalCase, no hierarchy-path lookup. Target cooperation: real native data first, arbitrary game TS and executable updates retain separate plans. Build content settings do not invent native Editor hosts or remove policy gates.

### AB0 implementation checkpoint
[AB0 contract and source audit](AB0_CONTRACT_AND_SOURCE_AUDIT.md): pure shared canonical DTO/header/index/pin validation and golden cases, actual prior loose V2 baseline probe, documented AssetManager/boot/CRP/FC5 seams. No archive writer, physical layout producer, Addressables UI or runtime loader switch. AB1 planner/collector/profile next.

### AB1 implementation checkpoint
[AB1 guide](AB1_ADDRESSABLE_GROUPS_PLANNER.md): same-store v2 migration/backup, collector rules and detached saved config, exact Engine source-based packing layout and shared source owner, all/custom/per-bundle logical identity invariance, Rust verification, FC1/FC4 explicit address preserve. Candidate only; .data writer/readback is AB2.

### AB2 implementation checkpoint
[AB2 physical archive guide](AB2_PHYSICAL_DATA_ARCHIVES.md): sealed GD15/FC4/FC5 content, actual three-mode .data stage with bounded writer/readback and native Rust verification; no loose copies in archive artifact. No player change until AB4. AB3 provider next.

### AB3 implementation checkpoint
[AB3 provider guide](AB3_ARCHIVE_PROVIDER.md): browser-safe shared wire and receipt validation, FullFile/explicit authenticated Range, memory + IndexedDB cache, shared cancel/retry/timeout/quota, verified loopback server and actual Chromium qualification. AB2 Windows canonical-parent staging corrected. AB4 runtime AssetManager integration next.

[AB4 archive runtime guide](AB4_ARCHIVE_RUNTIME.md): explicit sealed archived WebGL2 player and typed ResourcePackage. AB5 Build Window/Preview parity next.

[AB5 Addressables Build Window guide](AB5_ADDRESSABLES_BUILD_WINDOW.md): Windows visual authoring, exact checked build queue, Content/Player/Update Previous local and Packed Preview. AB6 signed remote updates next.

## Bundle engine feature stripping
[BF0–BF8 roadmap](BUNDLE_ENGINE_FEATURE_STRIPPING_ROADMAP.md): WebGL2
optional feature ESM chunks, loaded on bundle demand; disabled target
controls have reason-specific hover tooltips. Separate from AB6 data updates.

[AB6 signed archive update guide](AB6_SIGNED_ARCHIVE_UPDATES.md): retained
version, offline signed data update, verified generation/cache and rollback.
AB7 next.

[AB7 packed production qualification](AB7_PACKED_PRODUCTION_QUALIFICATION.md):
Addressables Settings / Web persistence toggle and exact packed byte budgets,
FC6 actual payload totals, FC8 local signed production packaging/readback,
active resource profiler and real WebGL2 cold/warm browser qualification.
AB8 regression/migration/docs next. WR and BF remain separate scopes.

[AB8 complete workflow, migration and qualification guide](AB8_ADDRESSABLES_QUALIFICATION_GUIDE.md):
saved Addressables metadata selects the normal packed player build route,
legacy diagnostic remains explicit, non-destructive pinned migration for
older qualified exports, actual nonempty boot/lazy/shared/data-only DLC
fixture, same-source browser and signed regression benchmark. Native
platforms, WR, BF, codecs/encryption and chunk delta remain separate.
