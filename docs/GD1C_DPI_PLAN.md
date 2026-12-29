# GD1c.2 — Windows display scale and keyboard navigation
- Use one persisted user Preference, `ui_scale` (75/100/125/150/175/200%).
  In Panel > UI Scale or Preferences > Appearance; apply via egui zoom factor,
  relative to native monitor scale. Disable egui's separate keyboard zoom to
  avoid conflicting persisted values. Reject unsupported values, old profile
  defaults to 100%, unknown saved string falls back; no project data or camera
  scale changes. Screenshot CI neutral by default.
- Panel > Workspace > Next/Previous Dock Tab, Ctrl+Alt+Right/Left.
  Activate existing registered dock tabs in stable tree order, wrap, skip closed
  or unknown panels, exit Scene Focus on explicit cycle. Respect editor text
  input, palette modal and captured Game View; do not change scene selection.
- Compact palette uses viewport width and scroll height; PageUp/PageDown
  select result pages without text-caret Home/End conflicts. Size based on
  logical points, tested with injected native monitor DPI 1/1.5/2.
- Windows MSVC CI builds and runs routed egui tests and existing actual
  Game View qualification. Physical multi-monitor DPI still manual.
