# GD2d · Isolated authoring stages

Goal: finish explicit prefab stage lifecycle and optional additive scene references
on Windows. No runtime multi-scene composition or Engine format change.

- One active mutable stage: Scene(document ID) or Prefab(owner document ID,
  activation ID). Enter a valid prefab from a dirty scene without saving it,
  park graph/history/selection/camera as one value, return exactly to that owner.
  Nested editing is deliberately disallowed until cross-prefab dependency edits
  can be represented safely; exit before opening another prefab.
- Route Exit, Ctrl+W and native Quit through a stage-specific Save/Discard/Cancel
  prompt. Bind the prompt to the stage activation, history state and source;
  rejected saves or stale decisions never drop a draft. Quit continues to the
  existing scene-document confirmation after the prefab is resolved.
- Validate prefab graph before entering and publishing; atomic compare-and-replace
  the prefab bytes using the same synced staging primitive as GD2c, preserving
  variant representation and immediate base validation. Block rename/delete of
  the open prefab or its parent and direct other-prefab writes while editing.
  No true CAS against non-cooperating concurrent renames; no cross-file transaction.
- Clear queued local-ID commands, clipboard, transient UI and pending node pings
  at stage boundaries. Block Play/build while in prefab edit. Build snapshots
  never merge/reference inactive scenes.
- Optional additive editor composition: pin up to four open scene documents as
  read-only wireframe references in the active Scene View; separate document IDs
  and explicit tab activation, no reference hit targets, no union graph,
  no runtime loading, no serialization of overlay flags. References are live
  authored parked graphs; when a reference is activated it becomes the only
  editable graph, other pinned documents remain read-only. Remove on close,
  suppress in prefab mode.
- Write regression tests with implementation, run all checks once full phase is
  coded per user direction. Validate exact Windows package and G0/paired Engine
  gates. Push both main fast-forward, no tag/release.
