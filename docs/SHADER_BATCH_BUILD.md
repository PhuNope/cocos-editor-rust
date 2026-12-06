# Shader batch build (experimental)
In Build Window enable Compile shader batches (Linux Vulkan), set recipe to settings/shaders/build.json, then Compile Shader Batches. Save/load batch profile stores only the recipe path. Existing single request mode remains available. Set COCOS_SHADER_NODE, COCOS_SHADER_CLI and COCOS_SHADER_HOST_OPTIONS in the trusted host environment; optional COCOS_SHADER_ENGINE_ROOT for curated built-ins. Toolchain SHA is identified at build. No browser or runnable output.

Example for a project compute Effect with matching .effect.meta UUID and Material:

```json
{
  "version": 1,
  "features": {
    "version": 1,
    "target": "linux-vulkan",
    "enable": [
      "ui"
    ]
  },
  "boot": [
    "base"
  ],
  "onDemand": [],
  "packages": [
    {
      "id": "base",
      "assetRoot": "",
      "dependencies": [],
      "chunkRoot": null
    }
  ],
  "effects": {
    "60f7195c-ec2a-45eb-ba94-8955f60e81d0": {
      "requires": [
        "ui"
      ],
      "defaults": {}
    }
  },
  "retained": [],
  "enginePackages": {},
  "policies": [
    {
      "effectUuid": "60f7195c-ec2a-45eb-ba94-8955f60e81d0",
      "technique": 0,
      "pass": 0,
      "preparation": {
        "mode": "reflected",
        "policy": {
          "id": "kernel"
        }
      }
    }
  ]
}
```

For graphics use explicit material context (vertexBuffers, colorFormats, depthFormat, sampleCount) or a reflected graphics policy. Each discovered pass must match exactly one policy; variants of a pass use that policy. Engine package roots and chunk roots are relative to trusted editor/assets; enginePackages maps package IDs to curated Effect/Material paths. Project assets roots are relative to assets. Recipe has no executable or absolute Engine paths. Output build/shader-batches is replaced only after all groups verify; index digest is in BuildReport. Cache hit counts reflect stage compilation, PSO count is a sum across groups, unique bytes are content identity not disk allocation. No GPU qualification.

## Inspect variants before compilation

In shader batch mode click **Discover Variants**. This runs host identify, asset collection and verified Engine discovery on the existing BuildJob, not shader reflection or compilation. The result is read-only and never replaces build/shader-batches. Search by Effect URL/UUID, owner, macro or consumer ID/package; filter missing policies, expand stages/consumers and page skipped passes. Empty policy lists are allowed for inspection, not compilation; duplicate or malformed rules still fail. Policy presence is not a proof of valid renderer layout. Rerun after changes. Discovery currently requires at least one active pass and a configured host compiler identity. No GUI recipe mutation in this milestone.

## Editing an existing recipe

Open **Shader Recipe Editor** in shader batch mode and click Load recipe. Add/edit/remove retained variants or pass policies, choose declared Effect/package and technique/pass, edit the nested macro maps or preparation payload as JSON, then Apply to draft. Save recipe checks structural validity and the original on-disk SHA-256 before replacing the file using a same-directory temporary file. If another editor changed the recipe, discard the draft and reload; there is no force-save. Pending row edits/draft changes disable the Build Window's shader commands. Saving clears an older inspection report; run Discover Variants again. This edits existing valid JSON recipes only, not missing recipes or package/Effect declarations. It does not validate reflection/device capability. Cooperative writer locking plus optimistic digest checks do not guarantee exclusion against arbitrary external writers. Save normalizes JSON formatting.

## Visual preparation controls

For a pass policy, select **Replace payload with mode template** to explicitly replace all existing preparation JSON. Complete the policy/context in the JSON editor; templates are structural starters, not renderer defaults. Dynamic modes expose Depth bias, Stencil write mask and Stencil reference / compare mask (flags 2, 16, 32); at least one flag must remain selected. UI mask modes expose disabled/depth 0 and five supported stages at depths 1–8. Existing stage order and context are preserved by toggles, and the last stage cannot be removed. Raw JSON remains editable; invalid text is not silently replaced. Apply to draft and Save recipe still required. Engine reflection/compiler checks remain authoritative.

## Visual renderer context

Material, UI mask and their dynamic modes expose Renderer context. For an empty object click Initialize empty renderer context, then specify color attachments (ordered, up to four), depth format, samples (1 or 4), vertex buffers and attributes. Add buffer starts empty; Add attribute selects a free location and a free aligned float32 span, so increase stride first if necessary. Edit actual layout to match your renderer. Incomplete drafts can be edited; Apply rejects duplicate locations/slots, invalid ranges, missing attachments and unsupported formats. Unknown or malformed raw context is preserved and must be fixed in Advanced JSON. Reflected policy mode remains JSON-only. Context checks are structural, not reflection/device qualification. Save recipe still uses the revision guard.

## Incremental Shader Build

After a successful shader batch build in the same Editor session, click Incremental Shader Build. The Editor retains the trusted index digest in memory (not project settings). Prior output must pass full verification, then discovery/preparation run again. Only exact matching prepared batches are copied into new staging; changed policy groups compile normally. A catalog/discovery change conservatively disables reuse for all groups. A rejected receipt stops the build; use Compile Shader Batches to explicitly rebuild. Reused groups are separate from compiler stage cache statistics. No previous-output hard links or GPU qualification. Preparation still performs its normal host work.

## Cross-catalog incremental reuse

Supersedes the earlier conservative catalog-wide invalidation rule: a same-group exact prepared request and identical source fingerprint may reuse the compiled payload across catalog/discovery changes. New preparation provenance is generated from fresh discovery, bound to the unchanged compiled manifest, and independently checked by Engine verify-prepared and Rust aggregate verification. A changed request is compiled normally. Rebound groups are a subset of reused groups, not stage cache hits. Session receipt, full build recovery and cancellation behavior remain unchanged.

## Persistent incremental receipt

After a successful full or incremental Editor shader batch build, the verified aggregate digest is saved outside the project in the current user's configuration directory (APPDATA/cocos-editor-rs/shader-receipts-v1 or HOME/.config/cocos-editor-rs/shader-receipts-v1). The receipt is keyed by canonical project path, not the project name. Restarting Editor restores it; no build runs automatically. Incremental build still verifies the previous output against that receipt, then runs fresh discovery/preparation. If output is missing, corrupted, or receipt is stale, run Compile Shader Batches explicitly. If receipt persistence fails, current session reuse still works. Moving a project requires a new full build. Do not copy receipts between projects or treat receipts as signed manifests. No separate historical artifact cache is created; the latest build directory must remain available.

## SP3a — Package verified shaders for delivery

After a successful shader batch build, use the trusted index SHA-256 from the Build Window report:

```sh
cocos_editor_rs --package-shaders /absolute/project <trusted-index-sha256>
cocos_editor_rs --verify-shader-delivery /absolute/project/build/shader-delivery <trusted-manifest-sha256>
```

The first command returns JSON containing manifestSha256 and counts. The second takes that independently recorded digest and verifies the complete object store. Output is separate from build/shader-batches; the global manifest lists each selected package's directGroups, requiredGroups and dependencies, bootGroups, per-group bundle filenames mapped to content hashes, and unique object sizes. Each object is stored once; consumer package demand, not Effect owner phase, drives boot selection. No runtime loader, signed manifest or per-package archive yet. Keep the trusted digest separately, not a hash recomputed from an untrusted directory.

## SP3b — Package manifests and delta plans

New exports use global manifest v2. The packageManifests map pins one package inventory object per selected package, with transitive group file mappings and a deduplicated payload object list. Package names are opaque IDs, not directories. Legacy global v1 remains verifiable. Archive the old delivery directory and independently record its manifest digest before repackaging, then run:

```sh
cocos_editor_rs --diff-shader-delivery /archive/old <trusted-old-sha256> /project/build/shader-delivery <trusted-new-sha256>
```

Both stores must be complete and verified. Same target/toolchain required. Output JSON lists downloadObjects, reusedObjects, obsoleteObjects and byte counts, plus targetManifestBytes (zero if unchanged), added/changed/removed packages. Obsolete objects are not safe deletion commands; other versions may reference them. Download byte counts assume the complete verified base store is available; network compression, signatures and partial device cache are not modeled. No network access, actual patch files, runtime activation or cache deletion occurs.

## SP3c — Delivery in Build Window

Open Shader Delivery / Delta. Package Verified Shaders uses the trusted receipt from the last successful shader publication (restored across sessions), not unsaved recipe changes. Archive the prior delivery directory and independently record its digest before packaging again. The report shows package payload sizes including dependencies; they overlap, so use global unique bytes for total storage. For Compare Verified Deliveries enter an absolute archive directory and trusted archive/current manifest digests; Use latest published delivery digest copies the current report digest into the target field. Comparison is read-only and assumes complete stores. All IO runs on the existing cancellable BuildJob; neither command alters the active build profile or launches a preview.

## SP3d — Scoped transfer planning

Use a complete verified v2 delivery source and an independently recorded global manifest digest. Choose Boot or a package ID; the dependency closure includes required package manifest objects and group files, not unrelated DLC or global audit index/discovery. A cache directory is the flat object directory (files named by SHA-256), not a full delivery directory; omit it for cold cache. Required cache entries are verified by size and hash, invalid entries count as downloads, unrelated files ignored. Global manifest bytes are charged separately even if already cached. No mutation or network transfer.

```sh
cocos_editor_rs --plan-shader-transfer /project/build/shader-delivery <trusted-sha256> boot /device-cache/objects
cocos_editor_rs --plan-shader-transfer /project/build/shader-delivery <trusted-sha256> package:dlc
````

In Build Window > Shader Delivery / Delta, enter trusted current digest, select scope and optional absolute cache object directory, then Plan Scoped Transfer. Results are a snapshot, not runtime activation proof.

## SP3e.1 — Detached delivery signing (host only)

Use a trusted Editor checkout and Node 22.16.0. Generate/manage Ed25519 keys outside the project (for example, OpenSSL genpkey -algorithm ED25519 and pkey -pubout). Never commit private keys; use restricted permissions and secure custody. First verify the complete delivery using its independently pinned digest. Then run:

```sh
node tools/shader-compilation/delivery-signing.cjs key-id /secure/public.pem
node tools/shader-compilation/delivery-signing.cjs sign /delivery/shader-delivery.json <trusted-sha256> /secure/private.pem studio stable 7 > /separate/signature.json
node tools/shader-compilation/delivery-signing.cjs verify /delivery/shader-delivery.json /separate/signature.json /trusted/policy.json
```

Policy JSON v1: publisher (e.g. studio), channel (stable), minimumSequence (positive safe integer), keys array containing keyId (SHA-256 SPKI DER, from key-id) and publicKeyPem (SPKI PEM string). Provision independently of the download; never accept a key from the bundle. The envelope binds exact bytes, publisher/channel/sequence and signing key. The verification report returns authenticated manifestSha256; pass that to cocos_editor_rs --verify-shader-delivery to verify full artifact integrity. Store the signature outside the strict delivery directory; it is detached. Sequence floor must be managed by trusted deployment configuration; this is not persistent anti-rollback. No unsigned fallback, loader or GPU qualification. The signing command accepts an unencrypted private key PEM; do not put it in project settings or pass contents on command line.

- 2026-12-06 SP3e.1 Windows follow-up: CI 47657117797 signing CLI failed at lstat/fstat identity comparison. Compare stable path snapshots plus opened handle type/size on Windows; retain POSIX handle identity checks. Trusted local input paths required; this is not a hostile filesystem race-proof sandbox. New CI pending; no release.

## SP3e.5 — Cross-repo signed delivery acceptance test (2026-12-06)
Editor previous 1b032a3 CI 47657500207 passed. Engine aa74fb2 activation tests passed; Chrome profile cleanup ENOTEMPTY failed and Windows matrix cancelled. Engine follow-up 240bd5c4e01bf62ab9cd8c2805565b68dc9ddc00 implements scoped package lease/read/release and fixes profile cleanup retries. Editor Linux shader CI now pins that Engine revision, exports explicit trusted COCOS_SHADER_DELIVERY_BRIDGE and asserts it exists; actual_multi_shader_batches invokes it with real rebound multi-batch v2 delivery path, trusted manifest digest from Rust publication, and absolute Editor host signer path. Bridge creates ephemeral test Ed25519 key, signs via actual Editor tool, activates Boot, restores, loads every selected package twice, verifies scoped metadata/bytes, warm cache and lease release, checks no audit fetch; Rust checks bridge status, digest, package count and runtimeQualified=false. No private production key, network, persistent runtime device or GPU. Local ignored test without bridge env keeps older host-only behavior, CI requires bridge. New CI pending on both repos, no actual acceptance claim until it passes. Next resource ownership/GPU integration and native adapters; no tag/release.

## SP3e.8 — Real signed shader delivery to native Vulkan dispatch CI (2026-12-06)
Previous Editor a947a9b CI 47661286126 passed signed metadata/cache integration; Engine 1de4d67 CI 47663766071 passed standalone Lavapipe compute import/dispatch. Linux CI now pins Engine 194c01db45378a9ca16e7cd6885cbbfc405e275c, installs Vulkan SDK/Mesa Lavapipe for tests, builds explicit CMake opt-in native probe, requires executable and ICD, passes absolute COCOS_VULKAN_COMPUTE_PROBE to Engine signed delivery bridge in actual_multi_shader_batches. Actual rebound multi-group Rust v2 export and Editor ephemeral signer feed Engine active root/lease, compiled binary resolver, ShaderPipelinePool and VulkanBinaryComputeFactory, reserialized bytes must match signed artifact SHA-256 before subprocess VkCompute dispatch. Rust asserts 2 groups, 2 dispatches, one unique binary, 64 verified values, 2 projected requests created/retired, runtimeQualified=false. CI opts in explicitly; local absent probe keeps prior metadata-only test path. Probe uses isolated software Vulkan devices and fixed 128-byte storage buffer/workgroup 8x4x1; no production JSB/native renderer integration or persistent GPU handle claims. No Rust/npm dependencies; Vulkan tools are CI only. New CI pending, no local Vulkan headers/glslang. Next actual external COCOS_X_PATH source/binding access, graphics pipeline subset and fence-aware retirement. No tags/releases.

- SP3e.8 CI pin correction: Engine e10eec03e39ff6a774b8069fda86f11ec3554cf0 decodes detached Uint8Array compiled metadata before JSON.parse. No other runtime changes; signed native fixture CI pending. No release.
