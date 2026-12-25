# CRP2ao · Direct startup scene (Windows)

The Windows preview should open the exact authored sample scene without
requiring an Assets search. Add an Editor-only `--scene db://assets/...scene`
argument; leave the Dashboard's shared launch contract unchanged. Require
an explicit project, one canonical asset URL, exact scanned scene identity
and normal SceneRepository opening. A missing or corrupt requested scene
must not silently open the first scene or seed a project; leave the Editor
recoverable with a Console diagnostic. Existing launch without the flag
still selects the first scene.

A read-only `--check-scene` command exercises the same EditorApp startup
without creating a native viewport or performing IDE/layout saves. It
reports the opened scene and selection, fails nonzero when the requested
scene cannot open, and requires an existing assets directory.

Ship `Run-Shared-Mesh.cmd` beside `Run-Editor.cmd`; the former opens
runtime-shared-mesh.scene and selects Left. Clear only the developer's
engine_path in the packaged sample copy, never the source or user project.
Windows workflow must run the packaged launcher from a path containing
spaces, check the exact scene and selected node, reject absent/malformed
scene arguments, and recheck package hashes before uploading.

No GPU rendering change, no Dashboard contract change, no Linux/macOS
Editor build. Game runtime and platform support are unchanged.

## Implementation / acceptance
- [x] Test CLI canonical/missing/duplicate scene handling and real EditorApp
  exact selection, error/no fallback, unchanged scene files.
- [x] Implement launch options and headless check via the existing startup
  application, without adding a second scene serializer/loader.
- [x] Test portable launcher, sample engine settings cleanup and inventory.
- [ ] Windows CI: run full workspace tests and the exact packaged EXE
  via the launcher; verify manifest both before and after.
- [ ] Record evidence and deliver Windows preview ZIP.
