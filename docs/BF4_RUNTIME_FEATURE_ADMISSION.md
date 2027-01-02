# BF4 — Runtime feature registry & admission

Addressables Settings → Engine Features → Runtime admission (BF4).
Select the exact previously compiled BF3 output and manifest fingerprint;
click **Seal installed admission package**. Creates a fresh detached
`build/bf4/admission-...` with verified executable bytes, runtime loader
and installed admission manifest. This is not an exported game and does not
change normal AB8 Build or saved feature policy. Actual runtime qualification
is the managed WebGL2 fixture; BF5 integrates AssetManager/Addressables.

- Build-time TS AST records exact literal specifier spans of the sealed
  BF3 code, static/dynamic graph and acyclic dependency order. Installed
  manifest binds BF3 fingerprint, compiled ABI, exact module bytes/hash,
  feature/class owners and bundle routes. Arbitrary unknown/native/remote
  executable modules, wrong ABI and cycles fail closed.
- Trusted application supplies same-origin base + exact admission manifest
  SHA-256 + compiled ABI pin. Verify raw bytes with WebCrypto and bounded
  streaming fetch (no redirect/fallback), then create verified Blob ESM
  with only known literal imports rewritten to verified dependency URLs.
  No fetch-then-import URL race. CSP must allow script-src blob: for this
  verified installed loader. Server compression is allowed; SHA is over
  exact decoded bytes.
- Boot loads core, application initializes the Engine, then CompleteBoot
  admits later bundle routes. Concurrent downloads share promises across
  callers; activation is serialized, dependencies evaluated once, file and
  module identities retained. Each caller can cancel/timeout without
  canceling another; a transaction with no waiters before evaluation never
  publishes. Retry only transport/timeouts automatically; integrity errors
  fail before evaluation. Late features register actual classes, Graphics
  assembler, audio download/factory handlers and Tween/Animation systems
  (Director INIT may have passed). Validate callable documents via existing
  trusted EV2 registry before evaluation; unknown types and class registry
  mismatches reject before native deserialization.
- Stage features, publish registry only after complete validation. If a
  real ESM evaluation or registration throws, new admission is poisoned;
  previously working scene and ready feature handles remain. JS ESM
  side effects cannot be undone and modules cannot be unloaded; no fake
  rollback, memory eviction or replacement. BF5 owns asset refs/leases.
- Detached browser fixture uses actual BF3 compiled ESM and existing
  Builtin pipeline. Verifies WebGL2 camera render, late Graphics/Tween and
  audio class/loader/factory, actual native deserialization, shared load,
  one caller cancel, all waiters timeout, retry, SHA tamper, wrong ABI,
  unknown bundle/class/callable/native physics rejection. Physical/native
  runtime unsupported; no arbitrary gameplay code or remote executable
  updates. Fixture-qualified receipt is not player certification.

CLI: `node scripts/bundle-feature-stripping/bf4-qualify-cli.mjs --seal <BF3 directory> <exact BF3 manifest fingerprint> <absolute TS> <new output>`.
Trusted actual managed fixture only: `--qualify <BF3 fixture> <pin> <TS> <Chrome> <new output>`.
`--verify <output> <receipt fingerprint>` verifies all exact files.
