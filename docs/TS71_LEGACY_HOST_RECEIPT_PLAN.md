# TS7.1a — Pinned legacy semantic host receipts

This slice is intentionally the existing qualified compiler lane, **not**
migration to TypeScript 7 CLI/API, and no integrated Script Editor or LSP.

- Commit an npm v3 lockfile with exact TypeScript 5.8.3 and esbuild 0.25.12
  package tarball integrities and platform-specific optional binary packages.
  Install explicitly with `npm ci --ignore-scripts --no-audit --no-fund`
  under `tools/semantic-index`, never as a project-open side effect. Existing
  Windows qualification uses Node 22.16.0; receipt records the actual exact
  host Node version. Other supported Node >=18 hosts are observations, not
  native Editor qualification.
- A strict receipt v1 distinguishes `semantic-v1` (legacy TS JS API) and
  `web-generated-v1` (legacy TS API plus pinned native esbuild). Hash the
  actual Node executable, TS API/CLI/wrapper/engine and package metadata,
  editor host package and lock, receipt code, and in Web profile the exact
  esbuild JS API/package/native package/executable. Roles are sorted unique,
  logical identifiers with SHA-256 and bounded byte counts, no executable
  paths supplied by project or receipt. Separate TS7 CLI and LSP are not active.
- Snapshot CLI produces `toolchain.json` before successful exit. Managed Web
  module build report contains the same typed evidence. Toolchain records
  participate in compiler input fingerprints; rehash at each freshness check
  and before staged output acceptance. This invalidates old cache fingerprints
  without changing stable interface IDs or existing JS/decorator semantics.
- Rust validates the strict role/profile/version schema, resolves exact files
  from explicitly configured trusted Node and tool paths (TypeScript
  root or lib/typescript.js) and compares bounded actual bytes before accepting
  stage artifacts. Existing subprocess cancellation/deadline retained;
  incremental reads honor cancellation. No downloads, npm hooks, engine
  lookup from project settings or implicit native compiler promotion.
- `npm run toolchain:receipt` prints a read-only diagnostic snapshot. Receipts
  attest observed host bytes and pinned package versions, not an independently
  signed system or proof that pre-existing installed bytes were never
  compromised. Use trusted installations; this is not a malware scanner.
  Existing semantic generation lock/ID publication contract unchanged.
- Unit + existing real Node/Rust roundtrip tests verify the observed receipt,
  exact artifact hashes, stale/changed role rejection, stage reporting and
  unchanged persistent mappings on compiler failure. Windows MSVC paired
  runtime qualification still required. Remaining TS7.1 items: counterpart
  Engine inventory/baseline including ccbuild and TypeScript 4.x APIs;
  separately pinned native TS7 compiler binaries/declarations/LSP and
  compatible engine profile/rollback. TS7.2 shadow comparison must pass
  actual native CLI tests before TS7 is considered default.
