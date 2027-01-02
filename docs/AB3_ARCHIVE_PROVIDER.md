# AB3 — verified browser delivery and cache

AB3 implements a browser-safe archive byte provider for the existing AB2 physical
artifacts. It is not the gameplay/AssetManager integration (AB4). No game
file or runtime behavior is changed, and no remote upload is performed.

## Contract and API

The Node writer and browser share `ab0-wire.mjs` for canonical JSON, fixed
header/index, catalog and pin validation. AB2 and AB3 also use the same receipt
metadata, route, owner and dependency validation. An independent **AB2 receipt
SHA-256** is mandatory. The receipt pins canonical catalog/pins, which pin each
archive's byte length, whole SHA-256 and index SHA-256. Only declared literal
routes may be loaded. `source:*` entries are raw retained source bytes, not
imported Unity/Cocos assets.

```js
import { ArchiveProvider, DEFAULT_POLICY } from './ab3-provider.mjs';
const provider = await ArchiveProvider.Open(baseUrl, trustedReceiptSha256, {
    policy: { ...DEFAULT_POLICY, mode: 'full-file' },
    cacheName: 'my-game',
});
const controller = new AbortController();
const content = await provider.LoadRuntime('scene.json', {
    signal: controller.signal,
    onProgress: event => console.log(event.phase, event.received, event.total),
});
const source = await provider.LoadSource(assetId);
await provider.PreloadArchive(archiveId);
const stats = provider.Stats();
provider.Close();
```

- **FullFile (default):** exactly one shared GET per missing pinned archive hash
  within a provider, no Range or hidden loose fallback. Verify complete SHA-256,
  index, object digests, padding, bounds, ownership and exact byte count before
  admission. Return copies sliced only when requested. Repeated use comes from
  private memory LRU or reverified IndexedDB; across providers/tabs persistent
  cache is shared per DB but simultaneous network coalescing is provider-local.
- **Range (explicit):** GET bytes 0–63, then exactly the index plus header
  padding. Verify pinned index hash and route membership. Request only the
  selected object's preceding alignment padding and encoded bytes; check zeros
  and decoded SHA-256 before returning. Zero-length object needs no body if
  no padding. Reject status 200, wrong range/length, compressed transfer,
  truncated/oversized body or tamper; never implicitly fall back to FullFile.
  Range verifies individual frames/index, **not** the unfetched full archive.
- **Cache:** private bounded LRU ≤256 MiB, IndexedDB durable cache ≤256 MiB
  declared byte quota + 256 entries. Durable transactions stage only verified
  bytes and evict LRU before insertion; cached bytes are reverified on access,
  corrupt records removed. Browser storage quota errors leave verified online
  reads usable without claiming persistence. Metadata bundle is cached under
  its receipt pin (up to 12 MiB). Reopen offline with the independent receipt
  pin and `offline:true`, including after reload. Offline cache miss rejects
  without a network attempt. `ClearCache` is explicit and refuses active jobs.
  Quotas count stored binary bytes, not IndexedDB overhead or JS/GPU memory.
- **Concurrency/transport:** same hash and mode shares pending transfer; each
  waiter can cancel independently, abort actual request once the last cancels,
  provider Close aborts all. Bounded queues, concurrent byte reservation, timeout,
  exponential backoff for transient transport/408/429/5xx; integrity/invalid
  HTTP are not retryable. Progress includes attempt and received/total;
  metadata, range header/index/body progress are separate transfers.
  HTTPS origins and HTTP loopback only; no redirects, credentials, executable
  content or arbitrary URI routing. Cross-origin HTTPS must expose appropriate
  response headers via CORS. Strict Content-Length and identity transport.
- **Host:** verified loopback server serves immutable exact allowlisted package
  routes with proper 206/416 and no-store; no loose data endpoint or dynamic
  source code. AB2 Windows staging uses real canonical parent consistently
  instead of comparing Windows path spellings (drive case/8.3 aliases);
  refuses a symlink final parent and keeps same-directory rollback.

The Rust Editor has the exact shared default NetworkPolicy DTO and a copy
button in Assets → Bundles; full configuration/build window arrives in AB5.
Policy bounds: 50–120000 ms timeout, 1–5 attempts, 0–10000 ms initial backoff,
1–8 concurrent transfers, 1–256 MiB in-flight archive reservation.

## Run the real provider demo

From a trusted Engine checkout with Node 22+, provide any verified AB2 package
folder and its independently obtained receipt SHA-256:

```powershell
node scripts/content-addressables/ab3-serve.mjs "D:\Game\build\packed" "<receipt SHA256>"
```

Open the loopback URL printed by the server. Select FullFile or Range, Open
metadata, Read all runtime data, optionally toggle Offline and reopen. Verify
actual HTTP bodies in the browser qualification report, not estimated requests.
The demo displays decoded byte hashes; it does not activate a game scene.

## Acceptance

Shared golden policy DTO, Node transport/cache/limits/negative tests, and
a real Chromium qualification using AB2 archive output from the actual FC6
sealed export. It checks same-content three-mode physical GET counts, shared
one-GET read, real IndexedDB reopen with network disabled, Range slices,
cancellation/restart, corruption recovery, quota, retries/timeout/truncation,
invalid Range/no fallback and tamper. Runtime resource load integration,
signed content update, asset leases, production compression and deployment
are not AB3 qualifications.
