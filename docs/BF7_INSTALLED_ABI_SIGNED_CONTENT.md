# BF7 — Installed ABI and signed content updates

Rebuild the installed BF6 player with BF7. In Addressables → Signed content
updates, retain that exact build and previous generation, select AB5 or AB2
candidate and local Ed25519 signing key. The signer reads the pinned BF7
installed witness recovered from the verified player, never private key
bytes in logs or settings. Existing AB6 non-BF6 players keep their original
data-only path. Older BF6 players return NEW_APP_REQUIRED.

- Signed manifest binds the existing installed compiled ABI, BF4 admission
  SHA, BF5 base binding, authorized logical bundle feature/chunk closure,
  next verified data binding SHA, catalog/archives and changed UUID bytes.
  A signed claim cannot expand the installed feature set, substitute a
  route or executable, or alter protected native/runtime data. Audio
  requires the installed audio feature in its own bundle route.
- Runtime authenticates Ed25519 and independently rederives the feature
  section from immutable installed witness + authenticated candidate
  archive metadata before fetching archive data. Wrong ABI/unknown feature/
  missing binding or changed route yields NEW_APP_REQUIRED, with no new
  executable requests and no generation change. Raw updates preserve AB6
  existing UUID/type/address/dependency and immutable native scope rules.
- After data verification, prefetch only required **already installed**
  ESM module bytes from the installed same-origin manifest (never the
  signed data endpoint). A separate bounded IndexedDB cache uses manifest
  and file SHA-256, verifies every read and rejects corrupt entries. No
  evaluation during patch admission. Durable cache write/readback and
  generation journal CAS occur before publication; failed verification/
  quota/cancellation leaves current generation and ready assets intact.
- Updated ResourcePackage owns fresh signed raw catalog/feature leases and
  shares the same Engine registry. Existing immutable native AssetManager
  mount is retained, existing native assets and active scene remain valid.
  Previous raw generation leases remain valid until release and Collect.
- Cold reload requires the installed player shell; after online shell boot,
  offline journal restoration and late module activation can use cached
  verified installed bytes. Offline HTML boot and cache permanence after
  browser eviction are not promised. If a required cache entry is corrupt
  or missing while offline, reject without activating the generation; on
  reconnect, obtain exact pinned bytes from the app origin and recover.
- Web persistent database must be enabled for signed update anti-replay and
  durable installed module cache. No remote executable update, no native/
  arbitrary gameplay script runtime, no automatic deployment/release.
- Actual fixture: signed data-only WAV (silent PCM) updates across two
  generations, trusted-signer invalid ABI/feature/binding/executable
  claims, corrupted archive/signature/cache, actual deferred AudioSource
  feature, prior leases, replay and offline IndexedDB restore/reconnect.

The BF7 API remains CocosArchivedUpdates.Open(trust, options), then
Install(endpoint) and Current().LoadBundle/LoadSource; signatures and
receipt pin are generated locally; public trust must be shipped by the
application owner. BF8 owns production/device/benchmark qualification.
