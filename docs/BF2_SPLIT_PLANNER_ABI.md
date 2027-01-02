# BF2 — Split Build Planner & Source ABI

Open the Windows Editor's **Addressables → Settings / Engine Features —
Split Plan & ABI (BF2)**. Save Addressables metadata and select a saved
WebGL2 preset matching Debug/Release mode. Click **Plan split from saved inputs**.
BF2 recaptures BF1 and the exact pinned BF0 ccbuild/TypeScript source graph.
No setting is changed. Copy the sealed JSON, compare three modes, expand
chunk dependencies, feature ownership and bundle routes.

- **Full Engine** means the existing managed WebGL2 FC6 full baseline, not
  incompatible native/physics/platform features. **Project Clipped** uses
  the exact conservative FC3 feature mapping. **Bundle Lazy** is an opt-in
  preview of a future feature policy, not a Build or runtime setting.
- Boot contains the BF0 host closure, startup demand, resident features,
  unscoped/explicit installed preserves and compile-time flag-dependent
  requirements. A shared entry that reaches boot promotes its feature.
- Other source paths are partitioned by demanding compiler feature, shared
  sources have a single owner, multiple entry roots of one feature are
  coalesced, then quotient SCCs are coalesced. Every static/require edge is
  inside a chunk or a dependency; the DAG has dependency-first ordering.
  Bundle routes include boot, all demanded feature/source chunks, their
  transitive dependencies and exact source byte accounting.
- Source ABI binds selected compiler features/units/flags, pinned TS/ccbuild,
  lock, source graph, registry source contracts and placement. Stable planned
  paths and SHA-256 hashes identify source plans, **not executable JS**.
  Content archive packing does not alter Engine source ABI/chunk paths.
  Compiled executable hashes, declaration/registry artifact and installed
  ABI are null until BF3/BF4. No runtime loader or arbitrary remote code.
- Startup and total are measured unique normalized-LF source bytes, not
  executable, transfer, or gzip bytes. Compiled startup/total are explicitly
  unknown until actual BF3 compilation. Static/dynamic/external boundaries
  are recorded; no source-plan report qualifies executable splitting.
- BF1 Unknown/conflict or unsupported installed demand blocks all new split
  plans; never silently fall back. Existing AB8 player builds remain unchanged.
  BF6 owns persistent Addressables settings; non-WebGL2 remains disabled.

Host:
`node scripts/feature-clipping/plan-project-cli.mjs --bundle-split <project> <trusted TS path> <canonical BF1 request.json>`
Set `COCOS_FEATURE_TYPESCRIPT` and optionally `COCOS_BF0_CCBUILD` to the
trusted pinned ccbuild installation; if omitted uses Engine's installed
package. `node scripts/bundle-feature-stripping/bf2-fixture.mjs <output>`
generates actual saved-input fixture evidence for three packings and blocked
Unknown/conflict scenarios. Next BF3 actual compiled WebGL2 split.
