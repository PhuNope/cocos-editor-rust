# BF1 — Bundle Feature Discovery

BF1 is a **read-only advisory** for the Windows Editor and the existing managed
WebGL2 export. Open **Addressables → Build Window**, save the Addressables
settings, select a saved WebGL2 Debug/Release preset with matching profile
mode, expand **Settings / Engine Features — Bundle Discovery (BF1)**, and click
**Analyze saved bundle features**. Select Startup, a logical bundle, or a
generated shared source bundle. Filter by logical/compiler feature, expand a
row for source path, witness location, root and dependency trace. Copy the
complete pinned JSON for review. Reanalyze after changing assets or settings.

- AB1 exact source inventory, stable UUIDs, dependency and ownership graph,
  selected logical bundles, and physical archives are bound to the saved
  Addressables revision. The FC1 semantic scanner captures the selected
  project and TypeScript declarations without running project code.
- Scene/Prefab/Variant/ScriptableObject, managed reference/event converters,
  runtime settings, script/asset/type dependencies and preservation witnesses
  contribute to the closure. Direct and transitive logical demand remains
  independent of archive packing (Per Bundle / Pack All / Custom).
- Startup starts from the selected preset, explicit startup modules, global
  preserves, startup settings and boot logical dependencies. Shared sources
  retain all requesting logical bundles. Exact compiler subject witnesses
  are distinguished from conservative logical mapping; BF0 remains the
  capability authority. Future remote content is data-only.
- Unreviewed dynamic usage, unsupported features, disabled requirements,
  missing ownership, stale snapshots and undeclared resource dependencies are
  explicit findings. Counts are occurrences across scopes, not unique
  project issues. FC1's whole-project static union remains conservative.
- Reasons are bounded samples, findings and feature unions are computed
  before sampling; source trace limits and report quota fail closed.
- No compiled bytes, new policy, executable lazy loader, pruning or build
  authorization. BF2 is the next separate phase. Normal AB8 builds unchanged.

Host command (trusted Engine checkout and pinned TypeScript 5.8.3):
`node scripts/feature-clipping/plan-project-cli.mjs --bundle-features <absolute project> <absolute TypeScript module> <absolute canonical BF1 request.json>`.
To generate deterministic sample evidence across all three packing modes and
Unknown/conflict cases, set COCOS_FEATURE_TYPESCRIPT and run
`node scripts/bundle-feature-stripping/bf1-fixture.mjs <output directory>`.
