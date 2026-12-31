# GD16 · Plugin SDK and Custom Editor

Complete whole phase before test. Windows Editor only. Adapt the existing
ExtensionHost / Registry rather than executing dynamically loaded DLLs or npm.
A plugin is a version-1 UTF-8 JSON manifest, explicitly reviewed and installed
into a machine-local per-project catalog. Project files and loose extensions
never auto-activate. Keep the embedded core and bundled sample trusted.

- GD16a ownership: install disabled, enable/disable, update/remove, exact
  reviewed digest, compatible SDK, version and permissions. No ID collisions
  or core overrides; remove every owned route, panel instance, menu, drawer,
  inspector, scene gizmo, schema, template, shortcut and transient store.
  Retain authored components/scene/history and source assets on uninstall.
- GD16b use existing data-driven docks, custom inspectors, scoped numeric
  property drawers, 2D/3D selected-only gizmos, menus, shortcuts and component
  templates. Explicit commands edit only owned properties using one validated
  Undo batch; no arbitrary message chaining. Import hook checks source bytes
  inside existing worker; build hook validates saved/current scene snapshot
  before legacy builds and GD15 export queue. Declarative guards only.
- GD16c local package browser: read bounded JSON, review ID/version/hash,
  permissions/contributions and update diff, install disabled, confirm enable
  or remove. Catalog atomic checked writes, safe failure, no project package
  execution or archive unpacking. SDK example and docs. User-local per-project
  catalog means cloned project cannot self-grant permissions.
- GD16d explicit security boundary: no native DLL/Node/npm, shell/file/network
  actions, downloaded code on project load, WASM/VM runtime. Optional
  executable sandbox is deferred until a separate security design.

Acceptance: strict manifest rejection, reserved namespace and owner collision,
unapproved/changed bytes and stale catalog rejection, live enable/disable and
update/remove, safe scoped routing/undo and UI registry cleanup, real import
worker policy, build preflight and native Windows UI interaction. No arbitrary
runtime engine plugin claims. Engine contract documents Editor-only hooks
and retains prior GD13–15 native gates.
