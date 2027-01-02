# AB8 — Addressables complete managed-WebGL2 workflow

AB0–AB8 covers the archive-qualified managed V2 WebGL2 player and Windows
Editor. It does not certify arbitrary authored TypeScript, native JSB, other
Editor hosts, WebGPU, BF lazy Engine modules or WR executable profiles.
No automatic CDN deployment, tag or release.

## New project / default build

1. Register stable Asset UUIDs. Open **Window > Asset Management >
   Addressables**, create/collect groups, assign typed addresses and labels.
2. Save the v2 Addressables settings; a pre-existing v1 Bundle document is
   migrated with the existing exact backup and stale-write checks, without
   changing asset UUIDs. Default packing is PerBundle.
3. Choose a saved Debug/Release profile (matching the export preset).
   **Per Bundle** has one .data per logical archive, including generated
   shared. **Pack All** combines the same compatible selected scope into one
   .data, not all HTML/JS/WASM. **Custom** assigns logical groups into
   named archives; unassigned groups remain separate. Do not mix delivery
   scopes/channels or duplicate membership. Analyze exact saved settings.
4. In Addressables **Settings / Web**, Persist .data to IndexedDB defaults
   on. Off = RAM only; reload re-downloads and no archive DB is created,
   read, written or cleared. Existing DB remains. Signed AB6 generation
   journal requires persistent storage; RAM-only player refuses signed
   update, not a silent anti-replay downgrade. Optional budgets are actual
   installed, all archive and boot dependency closure bytes. BF settings
   are planned separately and are not implemented by AB8.
5. Evaluate a clipped WebGL2 Feature Profile and save the export preset.
   **Build > Export Presets > Build Packed Player (.data)** is now the
   normal route once Addressables metadata is saved. Select one preset;
   mode and exact captured project/Addressables inputs must match.
   Build uses the existing GD15/FC4 staging, AB2/AB4/AB7 verification and
   rollback. No loose runtime fallback if admission fails. The old
   **Loose Diagnostic Build (FC6 / compatibility)** is explicit, not a
   default for migrated projects. With no saved Addressables document, the
   UI labels the old route as legacy and provides Open Addressables.
   Independent/Debug/non-archive targets keep their documented separate
   contracts. FC6 full baseline/comparison preset is explicitly diagnostic.
6. Packed Preview serves the exact published Player; Build Content creates
   content-only output (not a playable executable). AB7 production package
   is a separate local sealed candidate. Optional Ed25519 PEM is local;
   independent manifest and signer pins must come from trusted channels.
   Native/device support remains separate.

## Migration of previously sealed export (non-destructive)

Open Addressables, save and Analyze the matching settings. Expand
**AB8 · Migrate existing sealed loose export**. Enter absolute old export
directory, exact independent SHA-256 of export-receipt.json, and a NEW
migration name. The host checks the entire old GD15/FC3/FC4/FC5 export,
actual FC4 retained source and captured request; if they do not match,
rebuild the project rather than guess. Old independent/unclipped or
unsupported exports are not eligible.
Migrated output is under build/addressables/migrations/<name>/player.
The outer migration.json binds source receipt, saved config/source
fingerprints, AB5 report, AB4 player and AB2 pins and measured payload.
No old source files are deleted/rewritten; existing destination cannot be
overwritten, stale request/wrong pin/tamper/cancellation blocks publication.
Old AB5 v1 receipt reader remains available; AB7 production requires rebuild
of previously unmeasured AB5 players. Existing user databases are not
automatically erased.
CLI: node scripts/content-addressables/ab8-migrate.mjs migrate
<absolute-old-export> <exact-source-pin> <absolute-saved-AB1-request>
<absolute-new-output>. Verify/serve with exact independent migration pin.
Pin provenance is external: computing a hash after an untrusted download
is not publisher authentication.

## Runtime use (actual typed API)

    const pkg = CocosContentPackages.Get("main"); // saved packageId
    const bundle = await pkg.LoadBundle("ui");
    const bytes = await pkg.LoadSource({address:"ui/menu"}, "source:text");
    try { console.log(new TextDecoder().decode(bytes.Value)); }
    finally { bytes.Release(); bundle.Release(); }
    console.log(await CocosAddressableProfiler.Sample());

Native assets use LoadAsset with exact native class and typed UUID/address;
Instantiate/LoadScene return independently owned leases. Activated scene
cannot be released prematurely. Shared physical object one verified frame;
logical dependencies and native handles separately owned. Release is
idempotent. Never store a released lease or infer type from generic alone.
For AB6 signed content, retain exact installed/previous base, sign compatible
raw-only update with independent trust policy; old handles survive generation
transition. Incompatible features/ABI/executable/native scene data require
new player. Test on local HTTPS/localhost only. Production CORS/HTTPS/device
qualification and key rotation remain separate. Do not ship private PEM.

## Reproducible qualification

From a trusted independently pinned real FC8 compiled Camera export:
ab8-demo.mjs creates a **test-only derived raw fixture** with nonempty main,
lazy UI, lazy levels, shared equal bytes and on-demand data-only DLC. It
retains the same compiled ESM, scene and toolchain; derives a distinct source
receipt and exact FC4 + FC5 resource metadata, never modifies original. It
migrates all three modes from the same saved request/inventory, packages
signed production candidates, rejects stale/wrong pin/existing destination,
signs one-byte DLC updates v1→2→3. No fake empty archive counts.
ab8-browser.mjs measures boot archive closure, full cold archive downloads,
shared exactly once, warm reload and actual cache, native camera, exact
source/route hashes, temporary lease release, sampled JS heap and Chromium
working sets (GPU unknown), no loose fallback. ab6-browser.mjs verifies 30
actual fault/update/replay/rollback/offline scenarios on this same fixture, including complete Chromium process restart on the same profile and origin with offline v3 restore and replay denial. Clearing browser site data is outside this guarantee.
ab8-cache-toggle.mjs switches two independently verified AB7 production players (same physical archive hashes; config changes the outer receipt pin) on the same origin/profile: persistence ON -> OFF -> ON, one initial GET, one RAM reload GET, zero when re-enabled, actual existing IndexedDB preserved. ab0-baseline-browser.mjs measures actual prior loose boot (not all content).
ab8-evidence.mjs binds source/engine/production and joins benchmark
evidence. Do not compare boot-only loose requests to full .data inventory,
do not infer network wire overhead or unique RAM/GPU. Actual request counts,
time and sampled working sets depend on host/browser. Windows paired CI
also exercises real saved Editor default queue and detached old-export
migration, failure rollback.

Further native adapters, chunk delta, authenticated encryption/codecs,
executable scripting and BF engine lazy features have independent plans.


### Local actual benchmark (2027-01-02, Chromium Headless 159)

Source fixture receipt `38535e5bb61737482ec27b70ba9f5a7e35f9b0d235f92fffde28629cb47a879f`,
derived from independently pinned FC8 export
`23d61935e3c4a089f6017d5f65baace25508f21c476951240e9889174e7d2e54`.
Boot is the actual physical archive closure; cold all explicitly touches
all logical assets. Full served archive bodies, not JavaScript/HTTP overhead.

| Packing | Boot archive bytes / GET | All .data bytes / GET | Warm all GET | DLC v1→v2 / v2→v3 bytes |
|---|---:|---:|---:|---:|
| PerBundle | 42,315 / 1 | 44,402 / 5 | 0 | 506 / 506 |
| PackAll | 47,018 / 1 | 47,018 / 1 | 0 | 47,019 / 47,018 |
| Custom | 42,667 / 1 | 44,258 / 4 | 0 | 506 / 506 |

Actual shared archive GET once per mode; same rendered frame across packing.
One-byte signed DLC change only downloads the changed archive; whole
PackAll rewrites its entire .data. 30 signed Chromium cases include restart,
offline v3 and zero archive downloads on replay. Same-origin persistence
ON/OFF/ON returned 1/1/0 GET and preserved actual IndexedDB. Loose baseline
boot has 4 runtime resource GETs (5,694 compressed body bytes); its 11 total
HTTP GETs include executable/bootstrap and are not comparable to full archive
inventory. Sampled JS heap and process working sets are separate in the
benchmark JSON, no GPU estimate. 182 Node regression checks and Windows
x64 GNU compile check passed locally; exact Windows paired CI is separate.
