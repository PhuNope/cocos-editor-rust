# AB6 — signed archive generations and remote cache

AB6 is an explicitly rebuilt archive-backed player with the new signed
generation loader; no automatic execution of FC5 loose patch code. The
verified source FC5 installed witness binds actual compiler/toolchain,
capabilities, engine executable and previous loader identity to AB2 catalog
ABI. AB6 migration removes the loose FC5 loader from the packed player and
ships independently sealed AB6 executable modules. An old AB4/AB5 player
without this loader needs a new player. No remote executable/Engine feature
install; BF lazy engine chunks are a separate roadmap.

## Editor workflow (Windows)
Addressables → Build Player → Retain selected output (immutable verified
version, separate directory). Retain the installed base and each previous
generation; increase generation then build a candidate with the same
package, layout, type/address/dependency graph and actual Engine ABI. AB6
signed update form accepts absolute verified AB5 directories, exact AB5
report pins, a signing request JSON path, an independently generated local
Ed25519 PEM private key path, and a new signed output name. The private key
is never saved in project settings, copied to output or sent to anyone.
Copy public trust policy for independent provisioning in the game.
Output is build/addressables/signed-updates/<name>; never uploads or deploys.

Request (canonical sorted-key UTF-8 JSON; exact known changed raw UUIDs):
```json
{"changes":[{"id":"<exact UUID:>","path":"assets/levels/one.txt","sha256":"<candidate object sha256>"}],"channel":"stable","publisher":"team","sequence":2}
```

CLI (paths absolute, pins recorded/reviewed independently):
```
node scripts/content-addressables/ab6-pack.mjs retain <AB5-output> <AB5-pin> <new-output>
node scripts/content-addressables/ab6-pack.mjs sign-build <base-AB5> <pin> <previous-AB5> <pin> <candidate-AB5> <pin> <request.json> <private-key.pem> <new-output>
```

The signed manifest binds base/previous/next receipt hashes, target compiler
ABI, publisher/channel/sequence, generation, next metadata hash, precise
changed raw UUIDs and archive hashes. Only changed physical .data files are
emitted, not copies of unchanged archives. Text, images, audio and fonts
follow strict FC5 raw data-only extension/feature/magic admission. Existing
known UUID, type, address, dependency and route identity is immutable; asset
addition, removal, executable/scene/effect/managed class changes or missing
features require NEW_APP_REQUIRED. Native binary importer/hot code is not
authorized. Local testing only; real CDN/security/deployment qualification
is separate. Actual precompiled game modules remain at their installed pin.

## Runtime
In a new AB6 packed player, explicitly provision a trusted publisher/channel
and Ed25519 public SPKI/key fingerprint (not from the server manifest).
```js
const updates = await CocosArchivedUpdates.Open(trustedPolicy);
const result = await updates.Install('https://cdn.example.com/patch/');
const pkg = updates.Current(); // also CocosContentPackages.Get(packageId)
const lease = await pkg.LoadSource({address:'level/config'}, 'source:text');
lease.Release();
updates.Collect();
```

FullFile verification uses AB3. All next-generation archives are staged,
matching old verified archive bytes reused by exact SHA and revalidated
against next metadata; cold reused bytes may require reading the previous
trusted archive, no loose fallback. Changed paths downloaded by actual
HTTP, data-only constraints enforced before activation. Concurrent/replay or
stale previous pin rejected. Cancellation until durable commit leaves
prior generation active. A single IndexedDB transaction stores all verified
archive bytes, signed metadata, generation and monotonic floor atomically;
transaction abort, quota or failed verification does not replace old.
On restart the signed durable generation is reverified before mounting,
and can be opened offline after the installed shell has started. HTML/ESM
offline service-worker boot is not claimed. Same-origin trusted app code is
the trust boundary; hostile XSS is not fixed by the journal.

Existing raw handles and leases keep the previous provider alive; base
native identities remain unchanged and native requests use the installed
base AssetManager. Collect releases retired generations only when no
logical/asset leases or operations remain. Before retaining a third active
updated generation, release older handles. Bound generation raw archives
to 128 MiB. Local journal uses one complete generation (atomic record);
AB3 cache and old live memory are separate. Generation-only Pack All
embeds new catalog so the whole archive changes; PerBundle/Custom reuse
unaffected physical SHA. New app rebuild for changed baked runtime scene,
effect, sprite, audio packet, native types, Engine or route graph.

## Evidence
AB6 demo stages a real archived player from the prior sealed compiler
export, edits one byte of existing text to create v2/v3, uses ephemeral
test Ed25519 key (never stored), verifies 3 layouts and local loopback.
Actual Chromium tests valid signature, wrong signed ABI, changed payload
tamper, cancelled actual download, authenticated replay, real IndexedDB
transaction abort, live old handles, registry pointer, cache reuse and
same-origin offline durable reopen. Base shell starts online before
disabling network for the offline content test.

For a raw-only update without recompiling Engine, build a detached inspected
AB2 candidate directly: ab6-pack.mjs make <previous-AB2-root> <receipt-pin>
<generation-request.json> <new-output>. The canonical request has
version:1, a strictly higher generation, and changes rows with id,
path (data-only source path), file (absolute local changed bytes), and
sha256 (independently checked file pin). The resulting AB2 candidate is
not a replacement sealed GD15 player. Select AB2 content mode in the
Addressables signed update form or run sign-content with installed AB5
base/report pin, previous/candidate AB2 roots/receipt pins, signing request,
local Ed25519 PEM and new empty output. Retain installed version first.
