# cocos-shared

The small library shared by the **Cocos-style editor** (`app`, crate `cocos_editor_rs`) and its
**Dashboard** (`dashboard`). Both programs depend on it; they never depend on each other.

| Module | What it holds |
|---|---|
| `engines` | `EngineEvent`, find installed Cocos Creator versions (`installed_creators`, `creator_engine`, `is_creator_builtin`), read a custom engine (`inspect_custom_engine`), create one in the background (`start_engine_setup`), `walk_sources` / `SKIP_DIRS` |
| `engine_features` | The TypeScript engine features in `engine-features/` (ScriptableObject, ISerializable, getComponent<Interface>, inspector attributes, editor API) as `FEATURE_FILES` / `FEATURES_DTS`, and `sync_engine_features` |
| `contract` | **The Dashboard ↔ editor contract**: `EditorArgs` (`--project`, `--engine`, `--from-dashboard`), program and repository names, `config_dir()`, `locate_program()` |
| `os` | `open_folder` |
| `style` | `ThemeProfile` (colours as data, no GUI dependency) |
| `theme` (feature `ui`, default) | egui palette, `install`, drawn icons: `kebab_menu`, `trash_button`, `tree_arrow` |

```sh
cargo test          # contract round-trip, sibling program lookup, minimal custom engine set-up
```

Rules: keep it small and free of editor or Dashboard logic; anything here is a promise to both
programs, so change the contract only with both. See `AGENTS.md`.
