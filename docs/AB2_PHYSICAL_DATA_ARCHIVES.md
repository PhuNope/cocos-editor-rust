# AB2: physical .data writer and verified readback

AB2 is an explicit host-side content stage, not an archive-enabled game build. It consumes a **sealed** GD15/FC4/FC5 WebGL2 export and an exact AB1 request copied from the Editor's saved analysis. The receipt SHA-256 must be obtained independently from the build result; it is not a signature. AB2 refuses an unsealed, stale, unknown or mismatched export, or a retained set different from the selected AB1 closure. It does not rewrite the existing player or fetch code. If AB1 includes assets that FC4 pruned, adjust the build's retained roots and rebuild instead of falling back to source files.

- PerBundle (default), PackAll, Custom route the **same logical asset identities** into physical CCDATA v1 archives. PackAll embeds the catalog; other modes use the external catalog. Payload bytes come from admitted runtime files (baked scene, effect metadata, baked texture/audio where present) and exact retained FC4 source objects. Source entries remain `source:<kind>`, not imported native assets. Runtime route table uses reviewed literal filenames, attached to main. No executable, unclassified or unretained content is packed.
- Compatible aliases share one exact decoded SHA-256 frame. Shared source owners live in the generated logical shared bundle; asset route verification checks its transitive dependency closure. Equal bytes with incompatible import identity or type in the same archive fail closed under the v1 SHA identity rather than silently merging. Isolated archive/delivery scopes may retain their own exact byte copies; they are never deduplicated across scope. Empty archives contain a real bounded metadata marker.
- Archive layout uses fixed-point canonical index length, 16-byte zero padding, little-endian header, codec none and streaming 64 KiB chunks. Reader verifies exact index, both digests, each object, padding, complete size, route, catalog and whole-file hash. No unknown files or loose payload copies in archived-content directory. Per-object ≤32 MiB, index ≤4 MiB, archive/package archive bytes ≤256 MiB, bounded entry count. GD15's existing verified snapshot is bounded in memory; AB2 does not claim browser streaming or compressed payload support.
- Same-parent exclusive lock and staging; old dedicated AB2 output is checked before promotion, restored on verify/cancel failure. Existing unrelated directories are not replaced. Old backup retained if restoration fails. Explicit cancellation and source receipt revalidation before promotion.
- Receipt preserves logical bundle delivery policies (local/remote, channel, boot/on-demand); baked runtime main must remain local boot. Separate `catalog.json`, `pins.json`, `ab2-receipt.json`; externally anchored receipt binds routes and pins without self-hashes. Independent Rust physical verifier checks independently generated cross-language golden data and archive inventory. FC8 signing and browser cache/download/provider are not implemented here (AB3/4/6/7).

## Usage

Analyze saved Addressables metadata in Assets → Bundles, then **Copy exact AB2 input request JSON**. Save unchanged UTF-8 JSON (no BOM or trailing newline). Run from a trusted Engine checkout with absolute paths and existing output parent:

```powershell
node scripts/content-addressables/ab2-package.mjs build "D:\Game\build\web" "<sealed GD15 receipt sha256>" "D:\Game\ab2-request.json" "D:\Game\build\packed"
node scripts/content-addressables/ab2-package.mjs verify "D:\Game\build\packed" "<AB2 receiptSha256 returned by build>"
cargo run --example ab2_verify --manifest-path D:\Editor\Cargo.toml -- "D:\Game\build\packed" "<AB2 receiptSha256>"
```

Use `ab2-demo.mjs <absolute FC6 clipped export> <receipt pin> <output dir>` to reproduce the actual prior fixture in all modes. Fixture adds two declared empty bundles if the original has only main; separately, automated multi-bundle fixtures exercise nonempty members, shared ownership and custom grouping. The fixture readback proves byte equality, not a game launching from archives. AB3 introduces network providers; AB4 changes actual runtime loading; AB5 delivers the full visual Build Window.
