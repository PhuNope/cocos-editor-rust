# GD2a.1 – independently owned scene documents
- Keep the current EditorContext scene/history/selection façade for existing
  callers. A session-local document registry parks these values as a unit,
  with unique non-recycled DocumentId and optional CameraView.
- File > Scene Documents opens a registered panel listing named documents
  and active/dirty state. Open selected scene explicitly adds or activates
  it; never re-read an already parked document. Switch retains dirty state,
  history/redo and selection, never writes files. Close inactive clean only.
  Limit 16 docs, validate target before parking; ordinary Open while a workspace
  is active routes through it, New Scene waits until parked docs are closed.
- Guard Play/build/package/prefab stages; dirty docs block OS close (save or
  undo, no silent discard). Save As cannot collide with another open URL;
  rename/delete open documents or containing folders blocked in workspace.
- Scene View persists world camera per document; reset stale panel interactions,
  geometry/layout previews, queued old-document actions and palette stamps.
  Existing prefab edit returns to original scene and view; preserve legacy
  single-scene workflow otherwise. GD2b adds tabs, Save All and explicit dirty
  close/discard dialog; GD2c adds atomic external-change handling/recovery.
- Windows tests: two scenes with colliding NodeIds; independent Undo/Redo,
  dirty/save marks, selection/camera, switch to dirty scene without reload,
  invalid targets, stale queued commands, close guard and path protection.
