# Guide for AI agents — cocos-shared

This crate is the common ground of two separate programs: the editor (repository
cocos-editor-rust, cloned as `app`; this crate is its `cocos-shared/` folder) and the Dashboard
(repository cocos-dashboard-rust, cloned as `dashboard`, depends on `../app/cocos-shared`). Read
`../docs/REPOS.md` for how the three repositories (editor, dashboard, engine) fit together.

## Rules
- Only code **both** programs need goes here: engine discovery and set-up, the engine features,
  the launch contract, the theme and drawn icons, tiny OS helpers. No scenes, panels, projects.
- `contract.rs` is an interface between programs that ship separately. Adding a flag is fine;
  renaming or removing one breaks older editors/Dashboards — change both and say so in both
  repositories' `docs/HANDOFF.md`.
- `engine-features/` (TypeScript) is the **single source** of the features the editor writes into
  a custom engine and into builds. Edit them here; `FEATURE_FILES` must list every file.
- GUI code stays behind the `ui` feature (default on) so non-GUI users don't pull in egui.
- After a change: `cargo test --workspace` in the editor folder, then build and test the
  Dashboard (`../dashboard`) against it; commit the editor repository first.

## Traps
- egui 0.37 with `monochrome_emoji_fonts`: glyphs like ⋮ ⋯ ✕ render as boxes — draw icons with
  shapes (see `theme.rs`).
- Windows GNU toolchain: `.cargo/config.toml` points `dlltool` at an absolute MinGW path; change it
  on another machine.
