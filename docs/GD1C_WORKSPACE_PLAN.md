# GD1c.1 — Windows workspace
- Use existing Workbench, menu/shortcut router and user Layout settings.
- Scene Focus (Ctrl+Shift+F): render only Scene, keep top menus and status,
  restore exact prior docking, floating panels and focus on exit. Never
  save the transient focus view. Opening another panel or resetting exits it.
- Panel > Workspace: Scene Editing and Game Preview use data-defined layouts;
  first switch preserves original custom layout, Restore Custom returns it.
  Persist current layout and custom backup in existing per-user Layout JSON;
  old JSON remains readable. Reset Layout explicitly uses factory layout
  and discards backup. No document/history/engine mutation.
- Test real routed shortcuts and menu actions, dock/float snapshot, reopen,
  dirty scene and selection preservation, and focus layout non-persistence.
- GD1c.2: DPI/keyboard navigation and real Windows display scaling gates.
