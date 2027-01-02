# BF5 — Native AssetManager / Addressables parity

Addressables Settings → Engine Features → Addressables native admission (BF5).
Seal an independently verified BF4 compiled Engine package and AB2 archive
directory with both receipt pins. Re-seal older BF4 packages from BF3 with this
version to include the additional native asset class inventory. The new bundle
binding pins exact BF4 manifest/compiled ABI, AB2 receipt/catalog ABI/package
identity/generation, logical dependencies, class witnesses and features.
No bundle ID guessing, no executable bytes from a content archive. Distinct
FC5 archive and compiled ABI are explicitly pinned (not assumed equal).

```js
const registry = await RuntimeFeatureRegistry.Open({
  base: '/installed/', expectedManifestSha256, expectedCompiledAbi
});
const cc = await registry.Boot();
// Initialize actual game and verified built-in materials, then:
await registry.CompleteBoot();
const provider = await ArchiveProvider.Open(contentBase, archiveReceiptSha256);
const featureAdmission = await AddressableFeatureAdmission.Open({
  registry, provider, cc, bindingBytes, expectedBindingSha256
});
const pkg = new ResourcePackage(provider);
pkg.BindNative(cc, location.origin + '/native-imports', {featureAdmission});
const lease = await pkg.LoadBundle('levels');
const instance = await pkg.Instantiate({ address: 'levels/prefab' });
const scene = await pkg.LoadScene({ address: 'levels/scene' });
// Scene is inert until pkg.ActivateScene(scene); retain while active.
instance.Release();
lease.Release();
```

- LoadBundle verifies data archive and preflights the complete logical feature
  dependency closure. LoadAsset/Instantiate/LoadScene inspect exact native
  object-table bytes and dependencies, check pinned class inventory, admit
  required modules, then validate the existing EV6 native table/managed
  event schemas before mounting or deserializing through actual AssetManager.
- Concurrent feature closure admission verifies all executable files before
  evaluation, caches shared files, serializes initialization, and publishes
  only after the full closure validates. Per-caller signal and
  featureTimeoutMs are passed through. Failure creates no new asset/feature
  lease; JS evaluation cannot be rolled back after a runtime failure.
- Default Preload only verifies data. Preload(selector,type,{preloadFeatures:true})
  activates the feature closure and releases its temporary refs;
  PreloadFeatures(bundle) returns an explicit lease to release.
- Stats().featureAdmission tracks logical feature/chunk reference counts and
  resident Engine counts separately. AssetManager Asset addRef/decRef and
  detached prefab instances remain independent. Active scene lease cannot
  be released. Closing requires zero leases/operations; shared JS modules
  remain resident for page lifetime. No false JS/GPU memory reclamation.
- Explicit imported native JSON/Prefab/Scene and qualified native class routes
  only. Unregistered project code/native/physics are rejected. BF6 owns saved
  Build Policy/default player selection; AB8 no-binding paths remain intact.
- CLI: node scripts/bundle-feature-stripping/bf5-binding-cli.mjs --seal
  <BF4> <BF4 receipt fingerprint> <AB2> <AB2 receipt SHA> <new output>
  Generic sealed binding is not player certification. The synthetic WebGL2
  fixture exercises real CCDATA per-bundle, pack-all and custom archives,
  actual native AssetManager, prefab/scene/UUID dependencies and lease refs.
