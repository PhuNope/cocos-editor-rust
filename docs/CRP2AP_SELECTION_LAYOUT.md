# CRP2ap · Native Scene View selection layout

The current viewer has layout tools, but authoring via JSON interchange is
unnecessary for a local selection. Add a compact optional Layout section
to the native Scene View. Scope matches the qualified layout bridge:
active static direct-root mesh leaves, DEFAULT layer, identity scene root;
saved scene, no Prefab Edit, preview, build, package operation or competing
viewer import. This step works on **pivots**, not geometry edges.

- Align X / Align Y sets every selected owner's corresponding coordinate
  to the first selected owner's coordinate. At least two distinct owners.
- Distribute X / Distribute Y sorts by that world coordinate, breaking
  ties by authored NodeId; fixed extreme pivots; at least three owners.
- Preserve other coordinates, Z, rotation, scale, assets, unselected nodes
  and selection. Preview produces only ghost positions. Frame Preview
  fits old/new pivots. Cancel, Escape, panel toggle or observed stale
  selection/scene/history/busy state discard. Apply is one native Batch
  with Undo/Redo. No changes and rejected selections preserve redo.
- No JSON round trip, no scene save, no runtime or camera modification.
  Scene View ghost is 2D, not a rendered 3D mesh.

## Implementation and verification
- Application: SelectionLayoutPlan in layout_import.rs reuses owner
  qualification, validated positions and snapshot/Batch machinery.
- UI: selection_layout.rs and existing ScenePanel toolbar/ghost projection.
  Distinguish selection ghost captions from viewer import.
- Tests: align anchor, distribution extreme/tie ordering, invalid selection,
  busy/stale/no-op; actual egui pointer Preview/Cancel/Apply and Undo.
- Native Windows workspace, packaged EXE, paired saved-layout Camera V2.
  No Linux/macOS Editor qualification, no tags/releases.
