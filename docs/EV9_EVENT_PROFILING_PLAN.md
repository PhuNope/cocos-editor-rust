# EV9 — measured event qualification
Owner scope: full phase, then comprehensive verification; Windows Editor/WebGL2; no tag/release or Dashboard repin.

- Pin EV8 source commit 49b8c8a647ccf5641340b3373c443c6c9433d1de as typed comparator. Compile the same fixture with the same pinned TypeScript/esbuild, minify the same standalone event/registry entry points. Do not compare ZIP or imply ExtEvents/legacy parity.
- Precompute argument index/constant/converter plans at configure; preserve resolver liveness, argument order, disabled and failure isolation, reentrancy and next-dispatch mutations. Cache runtime snapshots until mutation. No native wire/ABI change.
- Opt-in bounded listener diagnostics: stable event/listener IDs, result counts, inclusive elapsed time, no payloads or objects; snapshots are detached. Aggregate clone IDs intentionally. Start/reset explicitly; stop capture by default. Support built-in and custom events without a second dispatcher.
- Editor Profiler imports a bounded reviewed snapshot JSON from a real player diagnostic session; search stable IDs, copy report, distinguish no capture, truncated, disabled/unresolved/failed and runtime aggregate. Inspector shows exact method/listener/event IDs alongside existing usage search. No pretend live bridge for the managed static preview.
- Bench first invocation on fresh configured events, warm mixed component/static batches (0/1/8/32 listeners), deterministic exact callback count/order+arguments, compare EV8 vs current, allocation sampling in separate V8 inspector run, minified event-module raw/gzip bytes. Record environment, exact input hashes, medians/p95, budget and limits; no zero-allocation claim. Relative regression budgets with noise floor; package budget separately. Test profiler disabled, bounded, reset, exceptions, reentry and snapshot isolation. Actual Chromium regression and reported profiling included in paired pass; docs for manual Windows UI acceptance. Keep native/mobile/JSB scope unqualified.

## Measured local qualification (2027-01-01)
[Raw evidence](evidence/EV9-local-node24-linux-x64.json), Node 24.24.0 Linux x64, esbuild 0.25.12, exact same workload with capture off. Windows Editor remains Windows-only; this is runtime-module host measurement, not Linux Editor acceptance.

| Listeners | Cold EV8 → EV9 (ns/invocation) | Warm EV8 → EV9 (ns/invocation) | Sampled allocation EV8 → EV9 (bytes/invocation) |
|---:|---:|---:|---:|
| 0 | 961 → 643 | 90 → 85 | 320 → 154 |
| 1 | 3858 → 2267 | 605 → 461 | 1066 → 560 |
| 8 | 13998 → 13826 | 3499 → 2764 | 5631 → 3008 |
| 32 | 43348 → 41325 | 13855 → 10404 | 21324 → 11601 |

Minified standalone module bytes 12,457 → 14,111; gzip 4,170 → 4,767. Added diagnostics cost size; no size reduction claim. All measured budgets passed; samples are estimates, timing machine-specific. Actual ccbuild + Chromium 136/136, EV5 12/12, EV6 18/18; isolated Rust domain suite 84 pass and exact egui profile panel pointer test pass (isolated, not full Windows host). Windows GNU check for tests/examples passed; native Windows workspace/ZIP and independent Windows benchmark pending CI. Human manual checklist remains separate.
