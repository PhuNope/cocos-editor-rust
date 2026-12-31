# GD17 · Dashboard, Git & Project Health

Complete Dashboard/Editor/Engine integration for Windows x64; no Linux/macOS
Editor/Dashboard qualification. Keep the separate Dashboard using shared crate.
No automatic commit, pull, push, merge, restore or deletion from project tooling.

- GD17a Dashboard All/Recent/Favorites and persisted pins, exact canonical
  project identity, explicit engine assignment and structural compatibility /
  managed-V2 capability (not a promise of arbitrary runtime compatibility).
  Missing pinned engine is a blocker, never silently replace it. Health scan
  is read-only; show project/editor/engine paths and repair guidance.
- GD17b native Project > Git: project-root-only porcelain status, literal
  file review (both worktree and index diffs plus exact SHA), worker timeout,
  deliberate stage / unstage one reviewed file, revalidate before mutation.
  No shell, external diff/textconv/filters/hooks/submodule traversal, unsafe
  paths or silent merges. Conflict stages base/ours/theirs for Cocos typed
  files, reference UUID differences and missing dependency checks; manual
  resolve and review again, never synthesize a merge or overwrite file bytes.
- GD17c Project > Health: saved dependency/identity audit, startup scene
  and current authored refs, schema and engine compatibility, dirty/conflict
  tabs, recovery listing, build/export results & recent warnings/errors,
  explicit copyable JSON report, links to existing repair views. No automatic
  mutation. Native interaction fixtures and Windows Dashboard ZIP/CI pinned
  to exact Editor shared crate and paired Engine.
- GD13/GD14 carryover: native UI Space/arrow must never auto-focus a control
  in an unfocused canvas. Native WebAudio compressor uses auto makeup gain;
  verify actual ordered compressor reduction + two measured input levels
  and compressed dynamic range, not an invalid absolute RMS oracle.
