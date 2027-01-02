# BF3 — Actual compiled WebGL2 split

Windows Editor → Addressables → Settings / Engine Features → **Compiled
WebGL2 split (BF3)**. Save metadata, select matching saved WebGL2 preset,
click Compile saved split. Default compares same-preset Full Engine and
Project Clipped actual single-module outputs. Disable comparison to compile
only the split. New detached package under `build/bf3/<preset>-...`; never
overwrites prior packages or changes normal AB8 player build/persistent policy.
This is **not** a playable exported game; BF4 owns runtime admission.

- Fresh BF2 checked saved plan; pinned ccbuild 2.3.16 / HTML5 / BUILD / ESM,
  exact features, units, flags, Release/Debug. Real Chromium caught upstream
  shared-name-cache corruption (global screen renamed to an unbound symbol).
  All BF3 modes therefore compile with ccbuild compression off, and Release
  independently compresses each ESM with pinned Terser 5.36.0, no mangle or
  unsafe transforms. Compare actual export and dependency surfaces before
  and after compression. Actual ccbuild split:true
  compiler modules; tiny deterministic facades use StatsQuery's real entry
  exports, without placeholder code. Non-code/native outputs, unresolved
  module paths, unreviewed dynamic computed imports, critical warnings and boot coupling
  to deferred entries/exclusive source code fail closed. Physical shared JS
  files have one owner; every file's actual local dependency graph is audited.
- Compiler source maps establish exclusive source provenance. Four pre-existing
  legacy Cocos computed script imports are replaced by explicit rejection only
  when mapped to their exact reviewed source call and pinned source hash;
  all other computed/unsealed imports fail. Normal FC3/AB8 builds unchanged. Maps remain
  private during audit; published JS excludes map trailers. Manifest binds
  actual emitted executable bytes and hashes, dependency graph, planned
  facade and source-plan pins, exact source ABI, actual compiled ABI and file
  inventory. Installed runtime ABI and registry artifact remain null.
- Strict TS 5.8.3 source-derived boot/installed declaration archive probes
  match actual public export surfaces, no invented `any` types. Materialize
  boot support for boot API; installed support for deferred feature declarations.
- Actual boot, potential startup, deferred and total executable file bytes
  with gzip/Brotli per-file comparison; no network/CPU/device claims. Actual
  Chromium import oracle checks boot requests and optional export isolation
  without initializing a game or activating a bundle.
- Input recapture before/after compiler; atomic fresh publication only if
  exact BF2 plan unchanged. Verify every file and pin readback; unknown or
  conflict blocks compile, prior artifacts retained, no fallback. Native and
  non-WebGL2 disabled. BF4 implements runtime verified activation next.

Host CLI:
`node scripts/bundle-feature-stripping/bf3-compiled-cli.mjs --compile <absolute project> <absolute TS module> <canonical BF1 request.json> <new output directory> [--split-only]`.
Use trusted Engine checkout with locked dependencies installed.
`--verify <absolute output> <manifest fingerprint>` rechecks exact file
inventory and pinned receipt. Set COCOS_TEST_CHROME to run actual Chromium
qualification; never load arbitrary user project/gameplay scripts.
