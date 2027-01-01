# Serializable Event profiling and verification

## Capture a debug player
Use a matching EV9 native WebGL2 build. In an external IDE add this temporary debug-only snippet (or use the browser console through your application's own debug entry point). The engine exports the functions from `cc`. Do not enable profiling automatically in Release.

```ts
import { startEventProfile, stopEventProfile, eventProfileSnapshot } from 'cc';

startEventProfile();
// Now play normally: interact with Button, Toggle, invoke your authored events.
const liveSnapshot = eventProfileSnapshot(); // detached copy; undefined when off
// When finished (for example, from a debug button):
const result = stopEventProfile();
if (result) console.log(JSON.stringify(result));
```

Use separate start/stop actions around actual interaction, not a synchronous start-stop in one frame. Starting resets the previous session; stop disables measurement and returns the final detached report. Events do not retain payloads or target objects. Runtime-only callbacks aggregate under `$runtime`; invalid argument/depth observations under `$event`. Untyped runtime events share `$runtime` event ID. Persistent rows aggregate by event and listener ID across clone instances. Disabled counts mean encountered disabled rows in an enabled dispatch, not a disabled owner/event. Inclusive elapsed time includes resolver, converter, callback and nested work; summing rows is not frame-exclusive CPU time. Timer resolution can yield zero. 256 distinct keys, dropped observations reported; do not interpret truncated capture as complete. Capture is opt-in and adds overhead, so benchmark with capture off.

## Editor manual acceptance (Windows)
1. Open a scene with a typed event (see EV4 inspector). Open its listener list; copy Event ID and listener ID. Find stored uses by stable method ID (current document plus saved assets; capped).
2. Build native WebGL2 through the existing native event packaging path. Use a debug capture as above; trigger an event containing enabled, disabled, missing/destroyed and throwing listeners only in an isolated fixture. Verify normal listeners still execute and one Node notification remains unchanged.
3. Open Game View → Profiler / Frame Debugger (or the Profiler panel). Expand **EV9 · Serializable Event listener profiler**. Paste JSON, click Inspect event profile, filter by the copied stable event/listener ID. Read called/disabled/unresolved/failed, invalid arguments/depth, total/max time; copy report if needed. It works without running the managed static preview. Invalid/oversized snapshots rejected, Clear removes imported data; no authored asset or runtime mutation. An imported snapshot is not a live preview bridge.
4. Confirm disabled profile leaves event behavior unchanged and another Start begins a clean capture. No script editor or Dashboard change.

## Benchmark
From Editor root with the pinned semantic-index dependencies installed:
```sh
node tools/serialized-events/ev9-benchmark.cjs
```
Set COCOS_EV9_REPORT to a JSON output path. Baseline is exact EV8 Editor commit (fetch if absent), not a legacy runtime or Unity. Same minified ESM-source-to-CJS standalone module, same esbuild/version and machine. Alternating exact component/static listeners. First configured dispatch excludes construction/configure time and includes cold callable-cache resolution; warm batches include normal dispatch, no profiling. Same order, number, argument checksum is asserted. V8 sampling runs separately, including collected objects requested; sampled bytes are estimates, not exact allocation totals or zero-allocation evidence. CI records median, p95 across nine batches, raw/gzip module bytes, source/bundle hashes, host version, and budgets (wide regression ratio plus absolute noise floor; not hard product latency guarantees). The exact paired Windows Chromium suite tests live native UI profiling. Actual JSB/Android/iOS/PC native and physical devices remain unqualified. Manual acceptance checklist is not a claim of a human review. No release/tag without approval.

## Migration
For older EventHandler/ClickEvent authored data, use the EV7 offline migration procedure in [EV7_EVENT_MIGRATION_PLAN.md](EV7_EVENT_MIGRATION_PLAN.md) and the EV8 rejection contract. Review custom TS in an external IDE, migrate source assets before rebuild, fix ambiguous matches, apply only the reviewed fingerprint, retain backup and undo transaction. Old signed data does not bypass admission. Never restore old runtime paths.
