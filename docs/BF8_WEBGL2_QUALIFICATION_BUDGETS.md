# BF8 — local WebGL2 qualification and performance budgets

BF8 closes the BF roadmap for the **managed HTML/WebGL2 Release** path, not
arbitrary gameplay scripts or device/platform certification. It deliberately
does not mark the FC8 production manifest valid for a modified BF6 player.
The local candidate is an exact verified copy of the measured AB5 player,
not a deployed release, executable update, or native application.

## Compare the same game

1. Retain the original verified loose FC3/GD15 Release export and independent
   SHA-256 of export-receipt.json. Build a Project Clipped Player in
   Addressables Settings and retain its AB5 output and report SHA-256.
2. Change **only** the Engine Features baseline to Bundle Lazy, save,
   Analyze, and Build Player using the same source/preset/profile/generation,
   packing, assets and Web persistence. Retain that output/report pin.
   BF8 verifies all three inputs and identical physical .data pins. If the
   source receipt differs, rebuild the comparison against one retained source;
   do not edit receipts to make them match.
3. Addressables Settings → Engine Features → Qualification & Budgets (BF8).
   Enter the three absolute output folders and independent report hashes,
   choose 1–5 cold samples (default 3), and set maximums in JSON. Use the
   selected pinned output button to fill the resident or lazy slot. This is
   an explicit detached gate; normal Build Player is not silently changed.
   Chrome path comes from trusted COCOS_MANAGED_GAME_CHROME/COCOS_TEST_CHROME.
4. Compare a deterministic managed Camera scene. Fresh Chromium profiles,
   equal viewport and WebGL2 software-renderer flags. Timing is measured from
   navigation to the first observed real scene-active Camera screenshot
   (poll/capture upper bound, not exact GPU-present timestamp); verify matching
   rendered pixels and a live Camera and
   WebGL2 device. A dynamic/nondeterministic scene can fail exact parity and
   is not automatically qualified. No request-count reduction is assumed:
   a single monolith may make fewer requests than split ESM.
5. All packed bundles are loaded and released, then loaded and released
   again. Compare lease/reference counts and Engine import counts; JavaScript
   modules remain resident. FC3 loose export has no package load API, so
   those metrics are explicitly null. Packed Project Clipped is the fair
   identical-archive control for late-load comparisons and all regression caps.
   The loose FC3 reference may have a different retained compiler-feature
   union; the fixture uses the real pinned monolithic BF3 comparison as its
   FC3 source stage. Do not attribute all differences to lazy loading alone.

## Run headlessly

```sh
node scripts/bundle-feature-stripping/bf8-qualify.mjs   /abs/loose SOURCE_SHA   /abs/project-clipped RESIDENT_SHA   /abs/bundle-lazy LAZY_SHA   /abs/new-qualification /abs/budget.json 3
```

Set COCOS_TEST_CHROME to an absolute supported Chromium executable. Exit
0 = local gate pass, 2 = budget blocked, 1 = invalid input/runtime failure.
Output must be a fresh directory outside all inputs. A budget failure keeps
measurements but never copies a candidate; existing output is never replaced.

Example budget (integer maximums; omit an unconstrained metric):
```json
{
  "bootEngineRegressionBytes": 0,
  "bootBytes": 5000000,
  "lateBytes": 1000000,
  "repeatRequests": 0,
  "firstPlayableMs": 60000,
  "lateLoadMs": 30000,
  "installedBytes": 8000000
}
```

Supported caps: boot/late Requests, Bytes, EngineRequests, EngineBytes,
ArchiveRequests, ArchiveBytes; repeatRequests/Bytes; firstPlayableMs,
lateLoadMs, repeatLoadMs; jsHeapBytes; installedBytes;
bootEngineRegressionBytes, bootRegressionBytes, firstPlayableRegressionMs.
Worst observed values across cold samples; regression is nonnegative
difference of worst measured values against the packed resident control.
Bytes are actual successful identity response-body bytes, not HTTP headers,
gzip/Brotli CDN estimates or file counts. HEAD/favicon failure excluded.
JS heap is max of per-renderer CDP used-size samples before/after load,
without forced GC; not total process/GPU memory. GPU bytes unavailable.
A capped unavailable metric fails closed. The actual browser boot and late-load
probes have bounded deadlines (45 seconds scene wait, 120 seconds bundle load).
Timings depend on hardware/browser;
do not compare different machines as if they were identical.

Report includes raw request traces, per-mode sample timings, actual frame
pixel SHA, source/player pins, caps and recomputed metrics/result. It is
canonical and independently fingerprinted; Rust readback checks metrics and
budget decision. Candidate files are copied and verified against the exact
lazy player pin after successful qualification. The Windows paired gate also
executes BF7 real signed generation reuse, missing-feature/ABI rejection,
tamper rollback, lease persistence, offline restore and replay on the same
lazy player used for qualification. Those are fixture regression evidence,
not a blanket claim that every game/device or CDN is certified.

No private signing keys in evidence. WebGPU/native/mobile/mini-game runtime
targets remain unsupported; Windows-only Editor CI. No automatic tag,
release, upload, or deployment.
