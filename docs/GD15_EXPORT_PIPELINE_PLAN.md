# GD15 · Export presets, resource packs and build queue

Goal: from the native Windows Build panel, explicitly save named project export
presets and queue reproducible WebGL2 exports of saved scenes. Reuse the verified
managed V2 producer, not the legacy Canvas placeholder or an invented native
target. The current Windows-only Editor decision does not remove Engine runtime
platforms; unsupported export backends are shown as unavailable.

- GD15a: versioned preset catalog, slug identity, exact saved scene UUID, Debug
  (uncompressed Engine) / Release (compressed Engine), Web/HTML5 WebGL2, explicit
  resource bundle selection, compare draft vs saved, validation and reload.
- GD15b: bundle dependency closure from the saved GD4e graph, no missing,
  editor-only or undeclared references in included packs, no scripts in packs.
  Package raw resource bytes into UUID-addressed files with a manifest and actual
  bytes/digests. Runtime's native managed scene, textures, mixer and mesh packets
  are independently bound by the existing producer; extra packs are raw
  deployment resources, not a new Cocos AssetManager loader. Config, saved scene,
  selected resources, and tool outputs have deterministic receipts. Refuse
  changed sources or stale identity before atomic publication. Keep previous output.
- GD15c: bounded FIFO queue, capture saved profiles/scenes at enqueue, worker-only
  staging, per-row pending/running/succeeded/failed/cancelled state, cancel pending
  and cooperative active, report size and receipt, open exact output, explicit
  verified loopback launch using portable Windows launcher (Node installed).
  No deployment, auto release, npm hooks or new Editor host targets.

Tests: preset validation/unique IDs and closure with missing and forbidden asset
references; byte-exact receipt, changed bytes, rollback and queue cancel;
engine launcher verifies entire inventory and HTTP serves only sealed routes,
denies traversal and foreign Hosts, stops on close. Real Engine boot via paired
Windows managed-stage tests; no claims for unsupported arbitrary user scripts,
native mobile/desktop packaging, signing or arbitrary runtime asset streaming.
Code full phase and then run comprehensive checks (owner preference).
