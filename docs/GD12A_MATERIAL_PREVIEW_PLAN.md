# GD12a — Material Inspector and real isolated pass preview

Windows-first. Complete GD12a before running qualification. Existing V2 Render
Objects and managed Sprite Material/Effect subset are the rendering authority.
Do not introduce a mock shader renderer, generic customMaterial promise, native
PBR preview or fallback renderer.

- Inspect an existing .mtl, resolve its exact runtime Effect .meta UUID and
  pass-local texture dependencies; expose unresolved/ambiguous dependencies.
- Select a runtime PNG carrier, pass and preview background. One private scene:
  left original Sprite, right same Sprite filtered by one Material override.
  Use actual managed Camera V2 capture and existing worker/Stop+Join lifecycle;
  no game input, scripts, camera pilot, source scene or project writes.
- Inspector assignment to an explicit existing inline Render Objects feature
  on a Camera, preserving filter, stencil, pass ordering and enabled state;
  set overrideMaterial, materialAsset and passIndex in one Undo. Reject locked,
  prefab-stage or reusable renderer-owned targets, stale source, busy runtime.
- Tests cover detached scene, selected pass, negative identities/capability,
  grouped undo and real Windows pixel evidence with two passes and Stop/Join.
- GD12b graph, GD12c particles, GD12d detailed render/warmup diagnostics remain
  separate planned phases. GD12a qualifies the V2 Sprite effect override only.
