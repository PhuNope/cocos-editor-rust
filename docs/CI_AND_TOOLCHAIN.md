# G0 — Verification and toolchain

Status: baseline workflow added, acceptance requires real green jobs. The local sandbox has Node 22.16.0 but no Cargo/Rustc and cannot resolve GitHub/crates hosts. No local Rust test/build claim. See workflow runs for the exact revision tested.

## CI
`.github/workflows/verify.yml` runs on main pushes, pull requests and manual dispatch. Read-only contents permission, pinned checkout/setup-node actions, no tag, artifact publication or release. Three independent jobs:

- host-tools (Ubuntu 24.04): Node 22.16.0, exact TS 5.8.3 install with scripts disabled; semantic/generator tests, strict ES2015 shared runtime compile and runtime tests, static scene-format contract. The compiler package has no committed npm lock yet; only direct version pinned.
- windows (Windows 2025, MSVC): fresh producer fixture via actual generator/runtime roundtrip, explicit Rust fixture consumer, locked workspace test/debug build, fresh native export fixture generation. Exporter fixture generation is NOT native Cocos deserialize/instantiate acceptance.
- linux-x11-probe (Ubuntu 24.04): system OpenGL/X11 development packages, explicit eframe/x11 feature and locked test/build. Existing Cargo.lock may not cover that feature graph; fail visibly rather than silently regenerate. Native Linux UI is not qualified. Resolve feature/lock changes with Cargo and review before committing.

CI now pins Rust 1.100.1 (both successful runners used this exact compiler). Cargo.lock untouched; Node pinned and TypeScript exact direct dependency, npm lock still pending. No automatic CI status promotion or release.

## Windows MSVC (recommended CI baseline)
Install Rust via rustup and Visual Studio C++ Build Tools/Windows SDK. From Editor root:
```powershell
rustup toolchain install 1.100.1-x86_64-pc-windows-msvc --profile minimal
cargo +1.100.1-x86_64-pc-windows-msvc test --locked --workspace
cargo +1.100.1-x86_64-pc-windows-msvc build --locked --workspace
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

## Accepted Editor host verification — run 47121983572 (2026-12-03)
[Actual run](https://github.com/PhuNope/cocos-editor-rust/actions/runs/47121983572), revision bc15677a98bb1d9783a3b048314063c35d10f2f8: all three jobs SUCCESS. Both Rust runners report rustc 1.100.1 (20ddd0171 2026-11-25), cargo 1.100.1 (3acc79c0c 2026-11-05). Linux explicit eframe/x11 with unchanged locked dependency graph: 82 passed, 0 failed, 1 ignored (producer fixture), debug build passed. Windows MSVC: same 82 workspace tests pass, producer_generated_metadata separately 1/1 pass (actual strict TypeScript-generated JSON), locked debug build and export_runtime_fixtures example succeeded. Host tools 13+20 tests and static scene mapping pass. This establishes Rust metadata adapter acceptance for tested v3 fixture and Editor host CI baseline. Pin exact Rust in workflow now; new revision still requires its own CI. No native Cocos E2 execution, real GUI screenshot acceptance, Linux default backend or Windows GNU acceptance. Dashboard verification workflow added separately at 7ea4e7495ecd487457d150565e33b7d31bbac5a6, pins shared crate to tested bc15677 and Rust 1.100.1. G0 broader gate remains open. Next E2 engine execution and opt-in semantic generation/Build port; keep native loader disabled until qualification.

## Pinned toolchain re-verification
Editor run [47123641431](https://github.com/PhuNope/cocos-editor-rust/actions/runs/47123641431) at 95bf7c58b892f46b32e943a3ae2311bd52bead11: all three jobs SUCCESS with pinned Rust 1.100.1; Windows/Linux each 82 workspace tests, Windows separate actual producer test and exporter fixture, host 33 tests. Dashboard run [47123389721](https://github.com/PhuNope/cocos-dashboard-rust/actions/runs/47123389721) at 7ea4e7495ecd487457d150565e33b7d31bbac5a6: both jobs SUCCESS, 8 tests each and locked debug builds, including D6.1 update logic. New Rust-to-Node service integration step added to Windows CI; check new revision separately. GUI and native E2 not accepted.

## Generator service acceptance and fingerprint extension
Run [47126544124](https://github.com/PhuNope/cocos-editor-rust/actions/runs/47126544124) at e431eb5 all three jobs SUCCESS, including actual Rust-to-Node roundtrip. New fingerprint revision extends the same tests; expect 16 semantic/generator and 20 runtime tests and one more Rust regular test. Review actual current CI before accepting fingerprint. No native E2 acceptance.

## Semantic preflight gate
Fingerprint run [47131441126](https://github.com/PhuNope/cocos-editor-rust/actions/runs/47131441126) green: 36 host tests, 86 Rust workspace tests per platform, two explicit Windows integrations. New Windows step runs real_build_preflight with trusted host environment and disposable generated project; both Build and Browser Preview verify old output survives invalid source. New revision pending; see serialization checkpoint. No target/native acceptance.
