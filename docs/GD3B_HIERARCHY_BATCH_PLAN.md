# GD3b · Batch hierarchy edits and typed reference remap

Windows Editor only, no runtime schema changes. Complete phase before tests.

- A detached HierarchyEditPlan captures scene/document activation, history,
  editor filter/lock revision, exact selected IDs and authored scene digest.
  Preview rows before/after names and destinations; Apply re-checks the stamp
  including raw graph digest, validates locks and cycles, one history step;
  Cancel/invalid/no-op leaves graph, allocator and history untouched.
- Rename explicitly selected nodes (even selected descendants), ordered by
  hierarchy preorder. Pattern {name}/{n}, case-sensitive literal find/replace,
  starting number and 1–6 zero-padding. Reject empty/control/slash/backslash
  names, >128 chars, duplicate final sibling names (including unaffected siblings).
  Preserve NodeId, components, references and all transforms.
- Duplicate top-level selected roots (ancestor/descendant selected only once),
  1–10 groups, preserve original parents and insert copies next to each source
  in stable hierarchy order. Allocate fresh node and component IDs using a
  scratch scene; reserve unique sibling names even for multi-copy collisions.
  One remap table across each entire copied forest, not one per subtree.
  Rewrite only typed Value::Node owner IDs recursively through Array/Object
  (component refs also store node owner), preserve same-stage external node
  references if present, clear genuinely missing references to None with count.
  Incoming references on originals and Asset/String/Int values remain unchanged.
  Preserve complete prefab instance links/file IDs; detach copied partial
  outer instance links while retaining complete nested instances. No changes to
  prefab file instantiate/apply/variant remap (GD3c scope). Existing Cut is
  copy then delete; no cross-stage clipboard/move or implicit incoming ref rewrite.
- Paste uses the same forest remapper with all clipboard roots at target slot,
  stage-bound clipboard already cleared on switch. Preview/apply duplicate
  and existing Ctrl+D share planner; Ctrl+V/Paste use same safe insertion.
- Reparent top-level selected roots to explicit existing parent / first or last;
  DnD Before/After/Inside uses same planner and pre-removal boundary. Preserve
  local TRS and reference IDs (world pose may change under new parent). One
  precise sibling-list/parent transaction: remove moving roots from original
  lists, subtract moving siblings before destination boundary, insert group
  in hierarchy order; undo restores exact prior lists, redo exact result.
  Cycle/root/missing/locked or filter-hidden source/locked destination rejects.
- New Node > Batch Edit panel and Hierarchy button, F2 multi-selection opens
  batch panel; single F2 unchanged. Preview/status, no per-keystroke writes,
  stale preview invalidates on stage/selection/history/flags change, panel
  instance resets on stage switch; close/cancel discard preview only.
- Verification: nested and cross-root typed references, external/dangling refs,
  two-copy group independence, unique names, disjoint parents, same-parent
  reorder and Undo/Redo, cycles/locks/stale document, actual egui Preview/Apply
  and serialized node/component references after save/export. Existing Windows
  ZIP/G0/paired Game View gates remain. Both main fast-forward, no releases.
