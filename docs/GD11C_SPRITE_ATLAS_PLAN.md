# GD11C — atlas flipbook and rectangular Sprite clipping
Windows Editor, managed V2 root Sprite profile. Complete code before test/build.

- Grid atlas: columns/rows, first cell, count, frame rate, loop or hold last. Cells row-major, top-left origin, exact PNG identity and divisible decoded dimensions; no image duplication. Simple Sprite only (nine-slice mutually exclusive); preserve size, pivot, ordering and authored texture. Explicit Apply/Remove, one Undo, Save separate.
- Local rectangular clip: normalized x/y/width/height from bottom-left of Sprite bounds, including sliced geometry. Intersect every quad and interpolate the corresponding UVs. Empty intersections omitted. Clip follows actual Sprite resize/anchor/transform, never mutates other nodes, stencil or shared texture.
- Editor UI Sprite Editor controls, validation, default-compatible scene format, sealed optional arrays in managed UI packet. Independent runtime validation, no native export fallback. Director dt advances a stage-owned playhead; Pause/Step and Stop use existing native game host.
- Actual Windows gate: palette from two atlas cells, clipped half-width, consecutive paused steps, authored disk bytes unchanged. Retain all prior gates.
- Generic Canvas input controls, focus/navigation, arbitrary masks/nested UI and runtime localization remain separate unqualified work. No synthetic native support claim.
