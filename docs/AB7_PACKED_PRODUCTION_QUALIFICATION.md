# AB7 — Packed production qualification (WebGL2)
Addressables > Build profile > Settings / Web stores the per-profile
`web` policy in the existing versioned document. Older documents without
the optional block preserve their canonical representation and default to
`persistData: true`. The policy is fingerprinted by Analyze and copied to
the verified player config. Unqualified targets are not offered by the
managed WebGL2 exporter; BF platform capability work remains separate.

- **Persist .data to IndexedDB**: on by default, verified durable metadata
  and archive cache, bounded to 256 MiB with actual cache error telemetry.
  Cache names use the complete 64-hex receipt pin; no invalid overlong name.
  Unavailable/quota-limited IndexedDB is reported; a cache is an optimization,
  not a guarantee of retention. Off: no cache database open/read/write/clear;
  RAM cache only; full reload re-downloads actual required archives. Existing
  databases are left untouched. AB6 signed remote updates are deliberately
  blocked in RAM-only players, since the atomic signed generation journal and
  durable anti-replay floor cannot be discarded without weakening security.
  Re-enable and rebuild when signed content updates are required.
- Optional exact packed payload installed, archive total and boot closure
  byte caps are independent saved Web settings. FC6 absolute total caps also
  apply to the actual packed Player, not merely staging. FC6 loose source
  comparison and per-source categories remain distinct; no inferred
  per-feature/texture byte attribution inside mixed physical archives.
- AB5 report includes optional AB7 measured qualification: per-file hash,
  actual packed installed payload (includes player receipt; excludes host-only
  AB5 report/production envelope), actual identity full served inventory,
  gzip/Brotli encodings via FC6 encoder (comparison, not HTTP wire claims),
  selected boot logical dependency closure and actual physical bytes, source
  receipt and FC8 eligibility witness. Build verifies this report and enforces
  budgets **before** the Rust publication transaction, rechecks on readback.
  Old AB5 v1 reports remain readable; rebuilding is required for AB7 production.
  The WR profile is explicitly unqualified/unset; no native claims.
- `CocosAddressableProfiler.Sample()` returns exact active generation, bundle
  and asset leases, pending operations, archive transport and cache counters,
  persistent stats, sampled JS heap where supported, GPU null.
- AB7 local production action in Addressables checks FC8 clipped Release
  eligibility captured from the independently pinned GD15 source; sealed
  exact AB5 player and AB7 measurement, optional Ed25519 key (local only),
  independent manifest/signer pin. Same-volume staging/readback uses FC8
  promotion/rollback; mismatch never overwrites previous output.
  Production is a local candidate, not deployment or device certification.
- CLI `node scripts/content-addressables/ab7-package.mjs package <absolute-AB5-root> <report SHA> <absolute-new-output> [PEM]`.
  Verify/serve with independent manifest SHA and signer SHA for signed package.
  Raw inventory is verified on every host. Matching Node/zlib recomputes exact compression; another host retains the independently pinned original encoded counts without calling them newly measured.
- `ab7-demo.mjs` builds all three modes from the same independently pinned
  FC8 source and a PackAll RAM-only variant, signs and verifies, rejects
  incorrect signer, corrupt candidate and actual size cap keeping prior
  package intact. `ab7-browser.mjs` tests rendered actual production
  player, native camera, raw source, cold/warm HTTP, persistence check,
  no IndexedDB in opt-out, no leaked temporary leases, sampled Chromium JS heap and process working sets.
  Browser measurements are separate from deterministic receipt; process working sets can double-count shared pages, no GPU or
  native device estimate. See evidence JSON for specific measured values.
