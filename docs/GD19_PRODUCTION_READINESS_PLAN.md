# GD19 — Windows production readiness and launch evidence

Follow-on to GD18, not a previously defined Godot roadmap phase. Scope the
qualification workflow to the existing Windows-first Editor and GD15 managed
WebGL2 export; don't promise parity with arbitrary native/mobile targets.

## GD19a — Readiness checklist
Project > Production Readiness opens a read-only tool. Explicit Run Readiness
Audit records GD17 structural/dependency, schema, dirty/conflict/recovery,
startup, engine/package and build health. The snapshot separates supported
scope from actual verification. Windows x64 MSVC identifies the target of the
running binary only. Paired native UI/browser runtime, actual Engine revision
provenance, physical monitor/input/audio devices remain qualification gates.
No automatic fix, build, save, external launch, environment change, deploy,
Git operations, tag or release. Export JSON via Copy JSON Snapshot.

## GD19b — Reproducible saved export evidence
For each saved named GD15 preset, read only the exact owned
`build/exports/<id>/export-receipt.json`. Shared GD15 source and settings
fingerprint algorithms are reused, including native .meta, all runtime asset
bytes, project default Input Actions/Audio settings, design size, bundle
settings and preset. Never include machine-local rebinds. Refuse stale live
vs saved export settings. Reconcile current source, settings and bundle
metadata after scan, then retain a detached point-in-time result, not a CAS
against concurrent edits. Max 16 presets, 1 GiB bounded source inventory and
2 MiB receipt, 8,192 files, 256 MiB sealed package per preset, max 16,384
inventory entries, 32 MiB individual file. Hash exact files, require sorted
portable paths, exact inventory and required runtime/launcher assets, refuse
links/reparse points and unrecognized entries; never load or run artifacts.
Verify launcher bytes against embedded Editor templates. Compare session's
actual successful publication SHA when available, never fabricate trust from
a self-consistent on-disk receipt after restart. Status distinguishes missing,
invalid, stale, internally consistent and session-matched. A session match
does not attest Engine identity or runtime execution. GD15 v1 format unchanged;
SHA-256 integrity is not signing.

## GD19c — Qualification handoff
Status cannot declare release-ready: show blocked / incomplete evidence /
awaiting runtime and device qualification. Missing/corrupt/stale exports
and health blockers direct to existing tools; no automated publish. Native
button fixture, strict negative cases, no-write and deterministic JSON
assertions. Run phase-wide tests only after code complete; native Windows
G0, ZIP and paired Engine gate must report actual results outside the panel.
No Linux/macOS Editor qualification until approved. Actual deployment,
code-signing/key management, hardware results and signed provenance remain
separate evidence requirements, not simulated pass flags.
