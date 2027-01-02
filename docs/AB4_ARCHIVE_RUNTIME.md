# AB4 — archive-backed WebGL2 runtime

AB4 is an explicit archived player, not a replacement for the GD15 loose
export or a new Editor build queue. AB5 is the addressables Build Window
and Preview/Build connection. Windows Editor only; WebGL2 runtime.

## Host commands

```
node scripts/content-addressables/ab4-player.mjs stage <absolute sealed GD15/FC4 path> <source receipt sha256> <absolute AB2 path> <AB2 receipt sha256> <new absolute output>
node scripts/content-addressables/ab4-player.mjs verify <player> <AB4 player receipt sha256>
node scripts/content-addressables/ab4-player.mjs serve <player> <AB4 player receipt sha256>
```

Each input is independently pinned. The AB4 receipt binds exact executable
bytes, two reviewed boot-reader modules, config, AB2 metadata/payload;
it does not inherit FC8 qualification. The separate staged player contains
no loose runtime resources or retained raw source. No fallback to loose
content. FC5 remote patch on an archived player is blocked until AB6.
The loopback server serves an immutable verified snapshot. Do not deploy
the Node server publicly.

## Player

The game boot creates ONE ArchiveProvider/ResourcePackage, loads declared boot
bundle closure, and routes scene, effect+layout, sprite material/pass,
RGBA and audio through literal verified runtime paths. Existing native
Cocos deserialization and rendering are preserved. FullFile keeps up to
256 MiB verified bytes so the admitted PackAll archive needs only one
cold data GET (three pinned metadata GET plus executable/bootstrap GETs
are separate). Range is optional provider policy, not a whole-file
qualification. AB4's runtime API:

```js
const pkg = CocosContentPackages.Get('package-id');
const bundle = await pkg.LoadBundle('main');
const bytes = await pkg.LoadSource({address:'levels/one'}, 'source:scene');
bytes.Release(); bundle.Release();
const typed = await pkg.LoadAsset({uuid: nativeUuid}, 'cc.JsonAsset');
const instance = await pkg.Instantiate({address:'prefabs/item'});
instance.Release(); typed.Release();
```

Selectors are explicit address, uuid (root only), or exact id (subasset
included). FindLabel returns matching metadata, not live assets. Type
mismatch, missing route, missing dependency, wrong imported type, and
cancellation reject. Preload verifies bytes without activation. Bundle
and asset leases retain transitive logical owners independently; native
AssetManager handles actual references and auto-release. Node clones
remain detached; Release destroys owned clone. LoadScene returns inert
SceneAsset; ActivateScene is explicit and active lease cannot be released.
Unload rejects while requests/leases remain. Verified bytes may remain
in bounded AB3 cache after releasing a logical lease. Native mounted
immutable JSON tables are bounded by existing EV6 route quota; close the native mount when the last lease and request is gone; retired URL scopes remain fail-closed. A fresh generation requires a new package and engine-compatible registry. Do not share that import scope with
unmanaged loaders.

## Native import admission

Raw source never becomes a native asset by guessing extension/JSON.
`ab4-native-pack.mjs` accepts an independently pinned importer manifest
and exact native object tables. Root native class, UUID, declared
dependencies, bundle closure, table shape, bounds and object refs are
checked. Native class/managed graph/event preflight uses Cocos's actual
EV6 native validator before the verified import mount and AssetManager.
Explicit imported RGBA8 from bounded pixels uploads a real Texture2D and material-v1 binds an existing installed EffectAsset/technique, never shader source or executable. External arbitrary binary payloads are not supported by the JSON-table adapter;
managed baked sprite/effect/texture/audio use the qualified packet
reader. Actual arbitrary authored TS gameplay requires M5/M6.
`ab4-ev5-pack.mjs` packs exact EV5 exported native import tables from
its independently pinned manifest. Existing EV5 compiled registry
bootstrap supports an explicit ResourcePackage transport; static compiled
executable/registry remain separately verified, every native table is
fetched via archive and checked against EV5 digest before registry or
activation. EV6 signed patch evolution remains AB6.

## Qualification

`ab4-demo.mjs` stages the actual sealed GD15 export in all three modes
and includes explicit imported native JSON, prefab and detached SceneAsset
fixtures. `ab4-browser.mjs` runs actual Chromium and checks boot, camera,
native UUID dependency identity, clone independence, missing/wrong-type,
shared release, cancellation, no loose fetch, per-archive GET count,
and corruption rejection. Baseline and PackAll screenshots are emitted.
Paired Windows CI also runs the existing actual generated EV5 registry/
native managed graph/ScriptableObject/event oracle using AB4 transport.

The runtime TypeScript contract for external IDEs is
`scripts/content-addressables/ab4-resource-package.d.mts`.
For a checked importer manifest the host CLI is:

```
node scripts/content-addressables/ab4-native-pack.mjs <sealed export> <source pin> <AB1 request.json> <native import directory> <native-imports.json SHA256> <new AB2 output>
```

Each manifest row declares `uuid, classId, address, labels, bundleId,
dependencies, bytes, sha256`. Native JSON table files are named
`<uuid>.json`; direct RGBA8/material imports add `format: "rgba8"` or
`"material-v1"`. Table imports have no format field. RGBA8 uses
`{version:1,width,height,pixelsHex}` with a maximum 1024×1024 texture;
material-v1 uses `{version:1,effectName,technique}` and requires its
effect/technique to already exist in the independently pinned engine's
installed effects. Neither format can supply code, shader source or a URL.
