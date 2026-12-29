# GD3a · Editor-only node visibility, locking, isolate and selection filters

Goal: provide Hierarchy/Scene View authoring controls with no effect on authored
Node.active, scene serialization, runtime Build/Play, history or recovery bytes.

- Move session-local EditorNodeState with Scene/History/Selection/Camera when
  parking a document or entering a prefab stage. Separate IDs, default on new,
  reload or recovery, discard when closed. Prune deleted local IDs; never copy
  flags across duplicate or reincarnated nodes. Parent hide/lock inherited.
- Manual visibility excludes node and descendants from authored draw, physics
  gizmo, picking, box selection and vertex snap. Isolate selected roots and
  their descendants, suppress other authored content/reference outlines;
  clear isolate separately, existing manual flags remain. Hierarchy rows remain
  visible to restore controls. Runtime debugger overlay is independent.
- Lock excludes selection, prevents direct Inspector/gizmo/property edits and
  structural operations on locked branches. Central preflight each known
  Command and Batch before any mutation/asset write; protect locked descendants
  against ancestor transformation/activation/removal/reparent. Unknown extension
  commands fail closed only while locks exist. Standalone asset-only editing
  remains allowed; prefab propagation conservatively requires unlock. Explicit
  Undo/Redo replays existing history regardless of editor-only locks. Lock
  does not change authored bytes; rejected primitive edits do not commit history.
- Selection filters: All, Visual 2D, Mesh 3D, Camera/Light, Physics. Filter by
  current node component types, not descendants; affects selection/picking,
  Shift range, Ctrl+A, ping/select, Inspector pin and physics handle admission,
  not render/runtime visibility. Existing selection is pruned when rules change.
- Hierarchy row buttons with local/inherited state; toolbar shared filter,
  Hide Selected, Lock Selected, Isolate, Show All, Unlock All. Scene toolbar
  mirrors filter, isolate/exit (when active) and counts; use stage activation
  stamp for routed actions. Clear stale selections and gestures/previews after
  flag change, prevent cross-stage commands. Frame and selection bounds reflect
  visible authored content; explicit layout import is whole document, rejects
  changes to locked owners; layout export remains full authored scene.
- Regressions: real routed Hierarchy/Scene controls, nested inheritance,
  underlying authored/serialized/snapshot equality, stale epoch, collision
  document/prefab IDs, lock Batch and parent changes, restore and filter.
  Write tests with implementation and run all only after entire phase.
- Windows x64 MSVC CI only; paired Engine runtime docs/pin, no format/runtime
  changes, fast-forward main both repos; no tag or release.
