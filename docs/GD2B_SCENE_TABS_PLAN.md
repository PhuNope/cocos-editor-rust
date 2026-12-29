# GD2b — Complete scene tab workflow
- Use the GD2a move-only SceneDocuments registry, not a second graph or history.
  Ctrl+N creates a distinct unsaved scene with Main Camera template; File/Assets
  Open and exact-identity Quick Open activate an existing document or park the
  active graph. Keep low-level startup/test open/new routines compatible.
- Native horizontal scroll tab strip once the document workspace is engaged,
  active highlight, dirty asterisk, stable ID/URL tooltip, +, close and context
  menu Close Others. File menu and keymap: New, Save, Save As, Save All
  (Ctrl+Alt+S), Close Scene (Ctrl+W), Close Others, Reopen (Ctrl+Shift+T).
- Save All writes dirty documents directly to their own destinations with no
  activation. Unique new scene path uses fresh asset scan and an exclusive
  create port; no overwriting an existing path on race; partial failures
  preserve remaining dirty documents and report counts. Save As creates a
  new independent file, retains document ID; existing named scene save unchanged.
- Application owns pending close token (stable document IDs, history versions,
  URL/dirty snapshots), with single explicit Save & Close, Discard & Close,
  or Cancel. Close Others applies same decision to target set. No removals
  until all requested saves succeed; on partial save failure dirty documents
  remain open. Stale confirmation rejects. Close active selects a neighboring
  existing scene; closing last leaves clean empty shell. Reopen last closed
  named file uses disk only, new ID; no discarded unsaved data resurrected.
- OS close intercepts dirty workspace (including never-saved document), uses
  same modal Save/Discard/Cancel, preserves worker lifecycle and prefab-stage
  guard; no silent discard, no input routing through modal. No forced release
  or unrequested write. GD2c handles named external change detection/recovery.
- Verify full phase in one pass: menu/shortcut contract, disk-backed tests with
  colliding node IDs, receipt and failure cases, actual UI tabs/dialog, old
  GD1/GD2a regression plus paired Windows camera qualification; Windows only.
