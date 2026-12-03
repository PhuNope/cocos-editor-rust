# Repositories

The project is three repositories. Clone them **side by side** under one folder, **with these
folder names** (the programs find each other by them):

```powershell
git clone https://github.com/PhuNope/cocos-editor-rust.git    app
git clone https://github.com/PhuNope/cocos-dashboard-rust.git dashboard
git clone https://github.com/PhuNope/cc-engine-custom.git     engine
```

```
CocosEditor-Rust/
  app/                editor (Rust)              ← cocos-editor-rust
    cocos-shared/     shared crate (Rust library) ← engines, engine features, launch contract, theme
  dashboard/          Dashboard (Rust program)   ← cocos-dashboard-rust
  engine/             custom Cocos engine (TS)   ← cc-engine-custom
```

```
dashboard ──► app/cocos-shared ◄── app (editor)
     │                               ▲
     └── starts the editor ──────────┘   (--project <dir> --engine <dir> --from-dashboard)
```

- **Editor and Dashboard never depend on each other's code.** They share only `cocos-shared`
  (kept in the editor repository, `app/cocos-shared/`) and the launch contract in
  `cocos-shared/src/contract.rs`. Change the contract only together with both programs: commit
  the editor repository first, then the Dashboard.
- The Dashboard depends on it by path: `cocos-shared = { path = "../app/cocos-shared" }`, so the
  Dashboard builds only with the editor repository cloned beside it as `app`.
- Each program finds the other beside itself, or in a sibling checkout:
  `<parent>/app/target/{release,debug}/cocos_editor_rs[.exe]` and
  `<parent>/dashboard/target/{release,debug}/dashboard[.exe]`. The Dashboard also lets you type
  the editor's path (Engines → Editor program). The editor finds the engine at `<parent>/engine`.
- The engine features (TypeScript: ScriptableObject, editor API...) live in
  `app/cocos-shared/engine-features/`: one copy, used by the editor (sync, builds, IDE files) and
  by the Dashboard (creating a custom engine).

## Build

```powershell
cd app       ; cargo build ; cargo test --workspace   # editor + cocos-shared
cd dashboard ; cargo build ; cargo test
cd engine    ; npm install                            # node_modules is not committed
```

Windows: Editor CI uses MSVC. GNU users configure the full MinGW dlltool locally in CARGO_HOME/config.toml; see CI_AND_TOOLCHAIN.md. Dashboard's own repository config must be migrated separately.

This file is the reference for how the repositories fit together; the Dashboard repository keeps
a copy in its `docs/`.
