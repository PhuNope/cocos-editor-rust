# G0 — Verification and toolchain

Status: baseline workflow added, acceptance requires real green jobs. The local sandbox has Node 22.16.0 but no Cargo/Rustc and cannot resolve GitHub/crates hosts. No local Rust test/build claim. See workflow runs for the exact revision tested.

## CI
`.github/workflows/verify.yml` runs on main pushes, pull requests and manual dispatch. Read-only contents permission, pinned checkout/setup-node actions, no tag, artifact publication or release. Three independent jobs:

- host-tools (Ubuntu 24.04): Node 22.16.0, exact TS 5.8.3 install with scripts disabled; semantic/generator tests, strict ES2015 shared runtime compile and runtime tests, static scene-format contract. The compiler package has no committed npm lock yet; only direct version pinned.
- windows (Windows 2025, MSVC): fresh producer fixture via actual generator/runtime roundtrip, explicit Rust fixture consumer, locked workspace test/debug build, fresh native export fixture generation. Exporter fixture generation is NOT native Cocos deserialize/instantiate acceptance.
- linux-x11-probe (Ubuntu 24.04): system OpenGL/X11 development packages, explicit eframe/x11 feature and locked test/build. Existing Cargo.lock may not cover that feature graph; fail visibly rather than silently regenerate. Native Linux UI is not qualified. Resolve feature/lock changes with Cargo and review before committing.

Rust stable is installed and exact versions logged; pin the verified release after first successful run. Cargo.lock untouched. This is not a full reproducible toolchain lock yet. No automatic CI status promotion or release.

## Windows MSVC (recommended CI baseline)
Install Rust via rustup and Visual Studio C++ Build Tools/Windows SDK. From Editor root:
```powershell
rustup toolchain install stable-x86_64-pc-windows-msvc --profile minimal
cargo +stable-x86_64-pc-windows-msvc test --locked --workspace
cargo +stable-x86_64-pc-windows-msvc build --locked --workspace
```

## Existing Windows GNU users
The old repository config contained the original machine's absolute dlltool path. Preserve its workaround locally: install full MinGW/MSYS2 binutils with compatible as.exe alongside dlltool.exe. Edit your machine-local CARGO_HOME/config.toml (default %USERPROFILE%/.cargo/config.toml), merge into existing config, not replace it:
```toml
[target.x86_64-pc-windows-gnu]
rustflags = ["-C", "dlltool=C:/your/mingw/bin/dlltool.exe"]
```
Replace the example with the actual path. This workaround remains necessary on the original GNU setup; do not silently switch toolchains or publish binaries. Windows MSVC CI does not validate GNU.

## Cross-language fixture
From Editor root, install the exact TS tool dependency under tools/semantic-index. On PowerShell:
```powershell
Push-Location tools/semantic-index
npm install --ignore-scripts --no-audit --no-fund --package-lock=false
Pop-Location
$env:COCOS_SEMANTIC_FIXTURE = Join-Path $env:TEMP "cocos-semantic-v3.json"
Remove-Item $env:COCOS_SEMANTIC_FIXTURE -ErrorAction SilentlyContinue
node --test --test-name-pattern '^generated TypeScript' tools/semantic-index/bindings.test.cjs
# Only continue if previous command succeeded and file exists.
cargo test --locked --test semantic_metadata producer_generated_metadata -- --ignored --exact
cargo test --locked --test semantic_metadata
Remove-Item Env:COCOS_SEMANTIC_FIXTURE
```
Fixture emitted only after successful actual shared-runtime roundtrip; writes exclusive (no stale overwrite). Rust test is ignored by default, explicitly required in Windows CI. Tests use Cocos native declaration stubs, not native engine. The 5 other Rust tests are unchanged; new test checks actual strict artifact. No stale fixture should be reused.

## Next gates
Check actual CI job logs, fix failures, pin verified Rust version and audited Linux feature closure. Dashboard depends on sibling app/cocos-shared and needs its own pinned cross-repo checkout/CI; Engine E2 actual browser smoke still required. No tag or release before owner approval.

## First remote verification — run 47121631417
Actual host-tools job PASS: 13/13 semantic/generator, 20/20 runtime tests, strict ES2015 compile, static scene contract (5 fixtures, 51 objects, 59 properties, 82 references). Windows npm install failed ENOENT at repository-root package.json when using --prefix under PowerShell; Rust steps skipped. Fixed workflow to use explicit working-directory for npm commands. Linux probe was in progress when inspected; no pass claim. Follow-up commit starts a new run; review actual results for its SHA. [Initial run](https://github.com/PhuNope/cocos-editor-rust/actions/runs/47121631417).
