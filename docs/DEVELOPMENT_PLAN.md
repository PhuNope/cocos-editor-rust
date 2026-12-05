# Development plan — cocos-editor-rust

## CURRENT POLICY — 2026-12-05: new runtime only

[UNIFIED_RENDERING_CANVAS_VFX_ROADMAP.md](UNIFIED_RENDERING_CANVAS_VFX_ROADMAP.md) supersedes all earlier legacy-default/opt-in/dual-renderer/legacy-fallback and separate legacy Build/Preview requirements below. V2 only; no Legacy selector or runtime adapter. M4b's module-only build is an internal stage/diagnostic in target architecture, not a parallel user-facing mode. Replace synthetic game preview and old source-copy pipeline with real engine V2 host. N0–N6/P0–P9 engine and Editor 10.4/11.13–11.14/13.16–13.20/15.7/8.5/4.1 cover world SpriteRenderer, three Canvas modes (Overlay no camera), new CPU ParticleSystem and GPU VFX Graph with collision. Old code is reference until replacement tests pass, then remove obsolete paths; optional offline migration/backup, preserve new staged build rollback. WebGL2 CPU simulation explicit, GPU compute targets separately qualified; no silent fallback. Do not delete unrelated working APIs. Planning only, no new runtime/UI acceptance.


Ngày: 2026-12-03. Đây là plan đi tiếp. Nhật ký feature đã làm nằm ở [PLAN.md](../PLAN.md). Kiến trúc hiện tại: [ARCHITECTURE.md](ARCHITECTURE.md). Context phiên gần nhất: [HANDOFF.md](HANDOFF.md).

## Mục tiêu

Editor desktop kiểu Cocos Creator 3.8, viết bằng Rust (`eframe` / `egui`), dùng thực tế để mở project, sửa scene/prefab, đọc script TypeScript, import thư viện JS/TS không phụ thuộc Node.js runtime và build game đa nền tảng (Web, desktop, mobile, mini-game theo capability). Game logic không được viết lại bằng Rust. Engine runtime vẫn là TypeScript (`cc-engine-custom`).

Lấy cảm hứng từ Cocos Creator 3.8 và Unity Editor. Không sao chép asset, tên sản phẩm hay UI có bản quyền.

Người dùng cuối không clone repo này trước. Họ tải Dashboard. Dashboard lấy editor theo plan D0 của `cocos-dashboard-rust`: một bản Release, git `main`, hoặc một folder custom.

## Phân phối (hợp đồng với Dashboard)

- Tên binary giữ `cocos_shared::contract::EDITOR_PROGRAM` (`cocos_editor_rs`, thêm `.exe` trên Windows). Dashboard chỉ nhận đúng tên đó.
- Bản "phiên bản" trên Dashboard là GitHub Release `v*` do chủ repo tạo. Repo này không tự tag.
- Asset của release, khi có, là đúng file exe đó (một file, không bộ cài riêng). Dashboard tải và chạy.
- "Git mới nhất" là clone nhánh `main` của repo này. Binary dev vẫn là `target/release/cocos_editor_rs`. Không thêm installer vào repo editor.
- Folder custom là đường dẫn user đã có, trỏ tới exe hoặc tới checkout có `target/{release,debug}`.

Phase 1–8 giữ số hiệu; bổ sung Phase 9–17 cho nâng cấp toàn diện 2D/3D, xem [EDITOR_CAPABILITY_ROADMAP.md](EDITOR_CAPABILITY_ROADMAP.md). Việc cài editor là việc của Dashboard; build game không phải build/release Editor.

## Nguyên tắc (không phá)

- Dependency đi vào trong: `presentation` → `extension` / `infrastructure` → `application` → `domain`.
- `domain/` thuần dữ liệu, không I/O.
- Mọi sửa scene đi qua `EditorContext::execute` và một `Command` (undo, merge drag).
- Panel không gọi panel. Giao tiếp bằng `ctx.post(message)`.
- Feature built-in đăng ký qua cùng API với extension (`CoreExtension`).
- Data-first: menu, shortcut, layout, component schema, asset type là JSON khi có thể.
- Editor và Dashboard không depend crate của nhau. Contract nằm ở `cocos-shared/src/contract.rs`. Đổi contract thì commit editor trước, Dashboard sau.
- Source of truth của feature TypeScript là `cocos-shared/engine-features/`. Thư mục `engine-features/` trong repo engine là bản sync, không sửa tay ở đó.
- Push thẳng `main`. Không tạo tag, không build release cho đến khi chủ repo chốt.
- Mỗi commit (hoặc mỗi phiên đẩy code) cập nhật [HANDOFF.md](HANDOFF.md).

## Baseline đã có

Dock layout, Hierarchy, Scene view 2D, Inspector, Assets, Console, History, Build, Extension Manager, undo/redo, prefab + prefab variant, ScriptableObject, import `@ccclass` / `@property`, editor API TypeScript, web build/preview (vẽ scene, chưa chạy script), hot reload script 2 giây, settings/shortcuts, editor-only folders.

Giới hạn hiện trạng (không còn là giới hạn scope dài hạn): Scene view chỉ 2D; preview chưa execute script; scene nội bộ là JSON của editor, native scene/prefab exporter đã có implementation opt-in nhưng chưa nghiệm thu runtime; build game hiện mới có pipeline web legacy. Chưa có GitHub Release nào để Dashboard tải.

## Thứ tự làm

Thứ tự ưu tiên mở rộng: G0 toolchain/CI + nghiệm thu 1–3/E2 → 4.0/E5 module pipeline → 4/E3 real preview → 5/E7 asset import/meta/bundle → 8.1/8.2 Web game + 9/11 essentials → native targets 8.3–8.6 + 6/12/14/15 → 10/13 full 3D authoring, 7/16 extensions, 17 production workflow; task độc lập làm song song theo dependency. Xem gate chi tiết trong [EDITOR_CAPABILITY_ROADMAP.md](EDITOR_CAPABILITY_ROADMAP.md). Giữ số phase cũ để không gãy handoff; có thể làm độc lập khi task bị chặn, ghi rõ trong HANDOFF. Chi tiết chung Editor/Engine: [MODULE_AND_PLATFORM_BUILD_PLAN.md](MODULE_AND_PLATFORM_BUILD_PLAN.md).

### Phase 1 — Prefab dùng được như Unity

Mục tiêu: sửa prefab mà không phá scene đang mở, thấy override từng property.

1.1 đã code 2026-12-03: `enter_prefab_edit` / `save_prefab_edit` / `exit_prefab_edit`. 1.2 và 1.3 đã code cùng ngày (chưa chạy trên UI thật): Apply prefab lồng qua `refresh_nested`; Inspector in đậm property lệch và chuột phải Apply/Revert property. 1.4 đã code cùng ngày: Inspector của variant liệt kê override theo node / component / field, Revert từng dòng. Apply variant vẫn chỉ ghi `diff`.

| # | Việc | Chỗ đụng | Xong khi |
|---|---|---|---|
| 1.1 | Prefab edit mode | `domain/prefab.rs`, `application/context.rs`, `application/commands.rs`, `presentation/panels/hierarchy.rs`, Inspector prefab bar | Double-click `.prefab` mở cây riêng. Save ghi lại file. Exit trả scene cũ. Một undo stack riêng hoặc một mốc rõ trên history. |
| 1.2 | Nested prefab | `domain/prefab.rs` (`resolve_prefab` đã có chain + loop guard) | Prefab A chứa instance của prefab B. Apply B cập nhật instance trong A và trong scene. Không vòng lặp vô hạn. |
| 1.3 | Override từng property | Inspector + `diff_prefabs` / `apply_overrides` | Property khác base in đậm. Chuột phải: Apply property / Revert property. Không Apply cả prefab. |
| 1.4 | Variant override list | Inspector của prefab-variant | Danh sách override (node, component, field). Apply variant chỉ ghi phần `diff` so với base, đúng hành vi hiện có. |

Test: mở rộng `tests/editor_flow.rs`. Drop/UI thì thêm case trong `tests/ui_drag.rs` nếu có drag mới. Không phá `released::<T>()` trong `presentation/dnd.rs`.

### Phase 2 — Scene view 2D đủ công cụ

| # | Việc | Xong khi |
|---|---|---|
| 2.1 | Vertex snapping (giữ `V`) | Kéo handle hút vào vertex/cạnh gần nhất của sprite khác. Undo một bước. Đã thêm code 2026-12-03: giữ V hút cặp vertex UITransform gần nhất (24 px), giữ trục X/Y, đánh dấu điểm hút; test hình học đã thêm nhưng chưa chạy. Cạnh (edge-only) chưa hỗ trợ; cần nghiệm thu Undo/UI. |
| 2.2 | Pivot / Center | Đã thêm code 2026-12-03: toolbar Pivot/Center, tâm world bounds của selection/subtree, Rotate/Scale cập nhật position + TRS cùng gesture. Rect giữ hành vi cũ. 4 test hình học chưa chạy; cần nghiệm thu UI, multi-select, undo. Multi-node dưới parent non-uniform scale có giới hạn TRS/shear. |
| 2.3 | Local / Global | Đã thêm code 2026-12-03: Global world axes, Local theo world X của selected root đầu tiên + Y vuông góc; chung frame cho gizmo/hit-test/Move/Scale/grid/vertex snap, giữ frame khi drag. Rotate 2D chung Z. Non-uniform scale lệch trục xấp xỉ TRS (không shear). 7 unit test chưa chạy, cần nghiệm thu UI. |
| 2.4 | Camera bookmarks | Đã thêm code 2026-12-03: Bookmarks (Save new/restore/Update/Delete), world center + zoom lưu `settings/project.json` qua `SettingsStore`; validate, chống tên trùng, commit profile sau khi save thành công, clamp zoom giữ tâm. 3 unit + 2 integration test chưa chạy; cần nghiệm thu UI/reopen. |

Scene view 3D không nằm trong phase này.

### Phase 3 — Xuất scene/prefab cho engine TypeScript

Editor giữ format nội bộ để undo/diff. Thêm adapter xuất, không đổi domain thành bản sao serializer của Cocos.

| # | Việc | Chỗ đụng | Xong khi |
|---|---|---|---|
| 3.1 | Đặc tả lệch format | [SCENE_FORMAT_MAPPING.md](SCENE_FORMAT_MAPPING.md), `data/export/cocos38-mapping.json`, `tests/fixtures/cocos38/`, `tools/check-scene-format.mjs` | Đã đối chiếu 2026-12-03: 5 fixture thật, 51 object, 8 component / 59 property, 82 reference; static check pass. Chưa có exporter/engine load. |
| 3.2 | Export `.scene` | `infrastructure/scene_export/`, Build opt-in | Đã thêm adapter 2026-12-03: strict two-pass, 8 builtin, registry class/asset, typed values, globals, diagnostic, `scenes/current.cocos.scene`. 6 test chưa chạy. Engine load E2 vẫn pending. |
| 3.3 | Export `.prefab` | `scene_export/prefab.rs`, Build opt-in | Đã thêm 2026-12-03: plain native prefab, resolve variant chain, explicit flatten nested/scene snapshots, dependency/override validation, file IDs + prefab metadata; 7 test chưa chạy. Chưa native instance inheritance/byte compatibility. |
| 3.4 | Round-trip tối thiểu | `examples/export_runtime_fixtures.rs`, engine `scripts/editor-export-smoke/` | Đã thêm harness 2026-12-03. Export thật từ Rust -> Cocos ESM deserialize/Details/instantiate -> assert hierarchy/TRS/props/refs. Chưa chạy end-to-end; import/bundle và reverse importer chưa có. |

### Phase 4 — Preview chạy script

Phụ thuộc phase engine E3 (entry preview) và E5 (module pipeline). Editor Rust điều phối external JS/TS toolchain, không tự viết compiler/bundler. Phase 4.0 là prerequisite cho 4.1.

| # | Việc | Xong khi |
|---|---|---|
| 4.0 | Project JS/TS module pipeline (Engine E5) | M1 baseline đã code 2026-12-03: npm port/adapter, project manifest, lock/ci, exact add/update/remove, UI background, ignore scripts. npm CLI offline smoke pass, Rust chưa compile. M2 resolver/M3 bundler/runtime parity chưa làm; chưa chạy thư viện trong game. Xem plan chi tiết. |
| 4.1 | Preview trỏ vào engine đã build | Game panel / Browser mở bản preview có `cc` thật, không chỉ canvas vẽ lại scene. |
| 4.2 | Pause / Step | Toolbar Game: pause dừng `director.tick`, step một frame. Trạng thái không nằm trong panel khác. |
| 4.3 | Hot reload khi preview | Đổi script → rebuild nhẹ hoặc reload trang; nếu chưa làm được thì HANDOFF ghi "chưa", không giả vờ xong. |

### Phase 5 — Asset pipeline

| # | Việc | Xong khi |
|---|---|---|
| 5.1 | `.meta` theo loại asset | Ảnh, script, scene có importer settings. Sửa meta là command hoặc file write có undo nếu đang là text editor. |
| 5.1b | Runtime asset import + bundle | Map UUID/sub-asset, dependency graph, import artifact, scene list và bundle manifest; engine load thật với asset dependencies. Cần trước Phase 8 release game. |
| 5.2 | Labels | Gán/lọc label trong Assets. Lưu trong meta, không trong scene. |
| 5.3 | Favorites | Danh sách path/uuid trong project settings. |

### Phase 6 — Animation và drawer

| # | Việc | Xong khi |
|---|---|---|
| 6.1 | Curve drawer | Property kiểu curve sửa được trong Inspector, lưu vào `Value`. |
| 6.2 | Gradient drawer | Cùng kiểu, data-driven đăng ký drawer. |
| 6.3 | Animation timeline (bản mỏng) | Một clip, vài track transform, scrub. Chưa cần full Dopedsheet của Cocos. |

### Phase 7 — Extension nâng cao

| # | Việc | Xong khi |
|---|---|---|
| 7.1 | Cửa sổ extension nổi | `@editorWindow` mở được viewport/OS window, không chỉ dock tab. |
| 7.2 | Plugin runtime | Một trong hai: dylib hoặc WASM. Chọn một, ghi quyết định vào HANDOFF trước khi code. API vẫn là trait hiện có. |

### Phase 8 — Multi-platform game build (Engine E6)

Ưu tiên sau Phase 5, trước Phase 6/7. Chi tiết: [MODULE_AND_PLATFORM_BUILD_PLAN.md](MODULE_AND_PLATFORM_BUILD_PLAN.md). Mỗi target chỉ được gắn Supported sau build và chạy game thật; không coi template trong repo là bằng chứng đã hỗ trợ.

| # | Việc | Xong khi |
|---|---|---|
| 8.1 | Build orchestration + target registry | BuildTarget/BuildProfile, capability + SDK preflight, common pipeline/ports, async progress/cancel/log, output staging, reports. |
| 8.2 | Web desktop/mobile | Real engine + scripts + assets, release/minify, startup và HTTP smoke test. |
| 8.3 | Windows/macOS/Linux | Native Cocos template + JSB/runtime adapter, CMake/toolchain, game executable/app bundle chạy thật trên target. |
| 8.4 | Android / iOS | Android APK/AAB, iOS Xcode project/archive/IPA khi đủ signing; test device/emulator phù hợp. |
| 8.5 | Mini-game / HarmonyOS | Audit wrapper/template và SDK thực tế; WeChat, ByteDance, Alipay, Xiaomi và HarmonyOS theo từng capability; không giả vờ hỗ trợ mọi platform. |
| 8.6 | Release build quality | Target matrix, deterministic inputs, debug/release, incremental/cache, signing opt-in, diagnostics, package/install/run smoke, docs. Không tự publish store. |

## Phase 9–17 — Nâng cấp toàn diện (planned)

| Phase | Scope | Engine counterpart |
|---|---|---|
| 9 | Workbench, multi-scene, Inspector, prefab/data, recovery | E8 |
| 10 | Scene View 3D, renderer bridge, 3D gizmos, model authoring | E9 |
| 11 | Sprite/Tilemap/UI authoring, localization | E10 |
| 12 | Animation clips/graph, timeline/camera tools | E11 |
| 13 | Materials, lighting, particle, terrain, graph authoring | E9/E12 |
| 14 | Physics, input, audio, navigation and gameplay tools | E13/E15 |
| 15 | Real runtime inspector, Profiler, frame/debug tools | E14 |
| 16 | Extension SDK, permissions, trusted plugin execution | E8/E15 |
| 17 | Headless/CI, team workflow, migration, production quality | E6/E8/E14 |

Phase 5 mở rộng 5.4–5.6 (Asset DB, importers, bundles). Tất cả work package, benchmark nguồn chính thức, dependency và tiêu chí nghiệm thu nằm ở [EDITOR_CAPABILITY_ROADMAP.md](EDITOR_CAPABILITY_ROADMAP.md). Full 3D, terrain và particle editor nay thuộc scope, chưa triển khai.

## Ngoài phạm vi cho đến khi chủ repo đổi ý
- Giải mã hoặc nhái `.ccc` của Cocos Creator.
- Đưa game logic sang Rust.
- Tạo tag hoặc phát hành binary Editor/Dashboard/Engine khi chủ repo chưa chốt. Build Debug/Release của **game project** nằm trong phạm vi Phase 8.
- Tự viết trình cài. Cài editor là việc Dashboard (D0).

## Định nghĩa xong một việc

1. Đúng layer, không `if` đặc biệt trong UI cho rule thuộc application.
2. `cargo test --workspace` pass.
3. `PLAN.md` tick hoặc ghi ngày.
4. `docs/HANDOFF.md` cập nhật: đã làm, chưa kiểm chứng, việc kế, bẫy mới.
5. Push `main`. Không tag.

## Rendering refinement — URP benchmark (planned)
[RENDERING_TOOLS_ROADMAP.md](RENDERING_TOOLS_ROADMAP.md) defines Phase 13.5–13.10 + 11.4/15.4, paired Engine E9-R0–R11. Graphics/Quality Settings, Renderer Features, Light/Camera, Volume/Post, 2D Lighting, Material/Shader Graph, qualified Forward+/Deferred, Frame Debugger and RenderGraph Viewer. G0/E2 and M2 priority unchanged; first CRP runtime smoke/profile in G1 after E3/E7 minimum.

## SerializeReference / SerializeRecord (planned)
See [SERIALIZATION_ROADMAP.md](SERIALIZATION_ROADMAP.md): Phase 9.6 / Engine E8.2-S (S0–S7). Managed reference identity/polymorphism/cycles, typed Record keys and values, Inspector, prefab override, native export and runtime acceptance. Existing by-value serialization stays compatible. G0/E2/M2 remains priority; contract/schema work can proceed independently. No implementation yet.

- Phase 9.6 / E8.2-S S3b: SerializableMap<K,V> + SerializeMap, typed object key identity and ordered entries, Inspector/Prefab/native hydration. See SERIALIZATION_ROADMAP.md. Planned only.

- Phase 9.6 / E8.2-S1a: automatic semantic interface metadata generation in Editor and Build, paired M2/M3. Default @SerializeReference() infers declared type, stable generated IDs, no manual @Implements. See SERIALIZATION_ROADMAP.md. Planned.

- S1a baseline: standalone TypeScript semantic index CLI and 4 passing Node tests. Editor/Build integration, complete module resolution and runtime registration pending; see SERIALIZATION_ROADMAP.md.

- S1/S1a checkpoint: semantic-index v2 recursive class/interface, Record/Partial, SerializableMap schemas; 7 Node tests pass. Runtime and Rust integration pending.

- S1/S1a v3 checkpoint: canonical configured cc symbols, provisional class eligibility, external-reference descriptor for Asset/SO/Node/Component, 10 Node tests pass. Actual declarations, Rust integration, public runtime API/codec pending.

- S1/S2 checkpoint: zero-arg public decorators, SerializableMap runtime wrapper, explicit-binding ManagedGraphCodec standalone; strict ES2015 TS compile and 7 Node tests passed. S3/S3b persistence, generated registry and native/Rust integration pending.

- S3/S3b checkpoint: standalone Record/Map persistence shares managed graph, 12 Node tests pass; external refs, inline objects, generated bindings, native/Rust/Inspector pending.

- S3b external resolver baseline: optional trusted synchronous port, canonical external identity and scope checks in standalone graph codec, 16 Node tests pass. Actual Cocos asset loading, inline codec, bindings and Rust integration pending.

- S3/S3b inline object checkpoint: exact class by-value nested codec, transitive asset scope, 20 runtime tests pass. Generated binding adapter and actual Cocos/Rust integration pending.

- S1a generated binding checkpoint: strict host analyzer + TypeScript module generator with inherited field metadata, concrete constructor imports, managedBindings/hostSchemas. 13 host + 20 runtime tests passed; Rust integration, target bundling and actual Cocos load pending.

- S1/S1a Rust semantic consumer baseline implemented: typed v3 schemas, validated metadata index, candidate lookup, bounded JSON port. Five tests written, uncompiled/unrun (Cargo absent). G0 verification before integration.

- G0 CI baseline: `.github/workflows/verify.yml` adds pinned Node/TS host regression, Windows MSVC locked workspace tests/debug build/native exporter fixture generation, Linux/X11 locked probe, and explicit cross-language producer fixture acceptance. Machine-specific GNU dlltool path moved to local config instructions. Rust stable channel is recorded, not yet version-pinned; Cargo.lock unchanged, Linux feature closure may require audited regeneration. CI has not yet been accepted; see CI_AND_TOOLCHAIN.md and actual workflow jobs. No release steps.

- G0 Editor baseline verified run 47121983572 (bc15677): Windows/Linux 82 workspace tests per platform, actual producer metadata 1/1 Windows, debug builds and exporter fixture creation, host 33 tests all pass. Pin Rust 1.100.1. Broader G0 still pending Dashboard, real UI/native E2; see CI_AND_TOOLCHAIN.md.

- S1a generation service baseline: Rust port, fresh staging/process timeout/lock, validated in-memory metadata and binding source, explicit invalidation. Actual CI service test added but pending; no source fingerprint, watcher, Build/Preview activation. G0 pinned Editor + Dashboard host CI verified.

- S1a fingerprint/checked snapshot baseline implemented; prior Rust generator service CI all green (47126544124), new tests pending. Host-local semantic digest and read-only reanalysis, not target bundle fingerprint. Opt-in pipeline integration and actual E2 next.

- S1a/M3: fingerprint accepted in CI 47131441126; opt-in semantic preflight implemented in existing Build and Browser Preview, validates before output clear. New tests pending; synchronous experimental, no target compilation or runtime activation. M2/M3/G0 native E2 open.

- 2026-12-03 M3: prior semantic preflight CI 47138436436 success. M3 staged output: FsBuilder writes all artifacts/report into a same-filesystem per-output locked stage, then renames old output to previous, publishes stage and rolls back on rename failure. Report paths always refer to final output. Existing output is retained on preflight or reported generation failure. Stale lock/failed rollback requires manual recovery; no atomic exchange, crash durability, worker/cancellation, target compilation or native acceptance. See SERIALIZATION_ROADMAP.md for recovery. New tests pending.

- M3 background Build/Browser Preview: message handlers submit owned scene/metadata snapshot to one worker via BuildJob, poll on frame pump, stage progress + cooperative cancellation, atomic cancel/publication boundary, browser only on successful report. Package operations and builds are mutually exclusive in EditorContext. Asset walk fails on enumeration errors/missing assets and unsupported symlink/special entries. Synchronous Builder API retained for tools; no target compiler or native registry activation. New tests pending; process-level cancellation and target-aware module resolution remain open.

- M3 cancellation/shutdown: production NodeSemanticGenerator observes the same BuildControl during child polling (20ms interval), kills/reaps the owned direct child on cancel, checks before/after generation and freshness; normal window close defers until active BuildJob reports completion, disables pending browser launch, and stops pumping new UI commands. Publication gate remains non-cancellable. No process-tree termination or forced-exit guarantee. Previous staged/worker revision CI success (47146402930). New tests pending; M2/M3 module resolver next.

- 2026-12-04 M2a Web resolver spike: M2a Web resolver spike: tools/semantic-index/module-resolver.cjs exports targetOptions and createModuleResolver using pinned TS5.8.3 Bundler resolution, browser custom condition and per-edge import/require mode. Separate declaration and runtime candidates, project-relative canonical paths, local db://assets alias, JSON, exports encapsulation, nested npm resolution, cc external; reject Node builtins, missing/type-only modules, unsupported extensions/targets and out-of-project resolved paths. No module execution or install. Three actual local Node22.16.0 tests PASS using global TS5.8.3; CI npm test includes them. Standalone API only, not yet used by semantic Program or Build. Graph/bundler and real runtime still pending.

- M2b AST graph baseline: explicit runtime entry list, iterative traversal of local and transitive npm files through M2a resolver, source-positioned import/re-export/require/import-equals/literal dynamic import edges; explicit type-only declarations skipped, JSON validated, cc external, canonical module identity, deterministic graph v1 and iterative SCC including self loops. Computed dependencies, malformed syntax/JSON and unresolved reachable candidates fail with diagnostics. Limits 2048 modules, 16384 edges, 32 MiB decoded source text. Four local Node 22.16.0 / TS5.8.3 tests passed; host CI npm test extended. Standalone API, no Build activation. M2c/M3 and native acceptance pending.

- M2c Web portability baseline: opt-in buildPortableModuleGraph uses graph's same-read inspectModule hook. Conservative AST policy rejects direct Node global value references (process, Buffer, global, __dirname/__filename, setImmediate/clearImmediate), explicit global-object members, require aliases/property/optional calls, module references except module.exports, eval/Function and import.meta.resolve. Static require/module.exports remain candidates; graph rejects computed specifiers. Project assets/editor (case-insensitive) and .editor-only directories are rejected. Resolver explicitly diagnoses .node specifiers and tests backslash/NUL validation. Graph resolution/policy errors carry target and first-discovered entry-to-importer chain; JSON matching case-insensitive. Four actual local Node22.16.0/TS5.8.3 tests PASS; host npm test extended. M3 bundler and M5 full capabilities pending.

- M3a experimental Web bundler: host-only esbuild 0.25.12 exact dependency; bundleWeb uses strict M2 graph and captures the inspected source text in memory. A dedicated plugin resolves only validated importer/kind/specifier edges, no fallback, and loads the captured source; rejects CommonJS require(cc), import attributes and unexpected output imports. Single entry ESM ES2020, no splitting, linked source map, preserved legal comments, legacy decorators, no implicit polyfill, no output writes or authored-code execution by production adapter. Four tests added: actual ESM/CJS/TS/JSON/conditional exports/cycle/identity/dynamic import execution in Node VM without Node globals; decorators and cc external; negative policy/unvalidated edge; captured-source consistency. Host CI and Windows invoke actual bundle tests. Local npm registry DNS unavailable, esbuild not installed, tests not run locally; new CI required. M3/M4/M6 remain open pending acceptance.

- M3b.1 checked Web bundler: opt-in bundleCheckedWeb calls checkWebTypes on the captured runtime graph sources before esbuild, fixed TS5.8.3 strict Web profile (ES2020/DOM, Bundler/browser, noEmit, isolatedModules, verbatimModuleSyntax, legacy decorators, types:[]). Explicit project-contained .d.ts roots (e.g. cc declarations), db://assets alias in compiler resolution, compare known graph type candidates for matching import/require mode. Return typecheck summary only on success; old bundleWeb remains unchanged. Three CI tests added (typed graph/cc fixture with actual bundle execution and fail-before-esbuild; missing types/no implicit Node types/unchecked API; captured source consistency). Local standalone smoke with actual TS5.8.3 and a minimal fixture resolver confirmed cc declaration, db alias, source snapshot and TS2322; local checked module blob ce82dd892ac7787ab58d15460e67b8cc1ab30384. Full graph+esbuild tests not run locally because esbuild unavailable; verify new CI. M3b.2 transformations and native acceptance remain open.

- M3b.2 conditional source preparation: opt-in bundlePreparedWeb applies one build-local read overlay before strict graph/typecheck and esbuild. Whole-line // #if (or bare #if), #elif, #else, #endif; nested bounded grammar !/&&/||/parentheses and identifiers, true/false; BUILD/WEB enabled, EDITOR always false, other flags explicit. Invalid grammar/duplicate branches/unclosed directives fail even in inactive branches. Mask excluded text while preserving UTF-16 offsets and CRLF/LF/CR; never write source. Only canonical authored asset JS/TS files, excluding declarations and node_modules; first-read cache shared with type-only compiler reads. Summary profile web-conditional-v1, effective defines, prepared file and masked line counts. Four actual local Node22.16.0/TS5.8.3 tests PASS including graph+checker fixture (local module/test hashes verified before publishing); new esbuild debug/release execution test and host suite added, full CI pending. ComponentQuery lowering, runtime guard transform, bootstrap and Build integration pending.

- M3b.3a standalone compiler-aware ComponentQuery lowering: component-query.cjs consumes a checked TypeScript Program, resolves the actual cc.Node/cc.Component signature owner via symbols.cjs, changes type-only overloads for the four component query names. Class queries require an existing runtime value binding to a Component subclass; interface queries resolve declaration file#name to a supplied persistent interface ID, insert collision-free cc helper imports, preserve receiver once and optional boolean for getComponentsInChildren interface overload. Duplicate/invalid IDs, missing IDs, type-only class binding, unsupported type/optional/super shapes fail for recognized overloads. Explicit native constructor/string overloads and unrelated methods unchanged. Returns changed source strings, required interface IDs and counters, no file writes. Three local tests pass with actual Node22.16.0/TS5.8.3 and a minimal equivalent engine symbol resolver fixture; full repository resolver and tests pending CI. Registry/bootstrap and actual runtime acceptance pending.

- M3c.1 standalone Generated Interface Registry: interface-registry.cjs projects strict binding metadata v3 into deterministic persistent-ID -> ccclass-ID lists for ComponentQuery. Keeps active interfaces with empty lists and abstract component implementations for runtime inheritance; excludes plain managed classes and inactive historical IDs. Validates ID uniqueness, active interface consistency, required lowered query IDs, duplicate class IDs/references and component module paths. Returns generated TypeScript with explicit registerGeneratedInterfaces() and sorted componentModules metadata for future bootstrap. No ID allocation, source write, auto-registration, class import or Build activation. Three local Node22.16.0/TS5.8.3 tests PASS; runtime fixture executes shared ComponentQuery source with mocked cc Node/Component/js, not actual engine. New fourth integration test feeds real semantic analyzer with inherited component implementation, CI pending. Bootstrap and native acceptance remain pending.

- M3c.2a standalone generated runtime bootstrap: runtime-bootstrap.cjs projects strict metadata through interface registry generator and emits temp/generated/interface-registry.ts + runtime-bootstrap.ts (matching serialization-bindings.ts remains generated by existing generateBindings). Explicit initializeGeneratedRuntime shares a single Promise, registers interfaces before sequential literal dynamic imports of deduplicated indexed class modules, then loads bindings and validates ManagedGraphCodec before returning hostSchemas and createCodec(external?) factory. Failure stays rejected, no retry or partial ready context. Caller must initialize engine first and load scene only after readiness. Asset class modules restricted to project assets/*.ts (no declarations, editor directory or node_modules, traversal/absolute paths); no source writes/execution by host generator. Three local tests PASS on Node22.16.0/TS5.8.3 with mocked module loader and codec, exact new module/test blob verification. Fourth test added to bindings suite compiles generated bootstrap and actual shared codec against fixture cc and roundtrips managed identity; CI pending. Post-transform graph and actual runtime acceptance remain pending.

- M3c.2b opt-in generated Web pipeline: virtual-modules.cjs exposes exactly three reserved generated modules and captured existing-source overrides through compiler readFile/fileExists/directoryExists/realpath; rejects existing generated paths and invalid canonical parents/overrides, no source writes. generated-pipeline.cjs composes conditional overlay, generated registry/bootstrap and bindings, initial strict graph + checked Program, compiler-aware class/interface query lowering, active-ID validation, then post-transform graph/capability/typecheck. Reject authored runtime edges to generated modules to avoid early bootstrap evaluation. bundleGeneratedWeb generates bindings from same supplied index and passes final captured graph/sources directly to esbuild (no third graph scan), returns preparation/lowering summaries. Existing bundle APIs retained. Three actual local Node22.16.0/TS5.8.3 graph/checker tests PASS using minimal equivalent engine symbol resolver fixture, exact module/test/typecheck blobs verified before publish. Actual ESM VM bootstrap execution test added to CI; local esbuild unavailable. Target-scoped metadata/fingerprint and actual runtime acceptance remain pending.

- M3c.2b Windows regression follow-up: CI 47266983887 failed only Windows Execute experimental Web module bundles (8/9 passed; generated bundle test reported zero class/interface lowerings; host-tools and linux-x11-probe succeeded). Likely root identity mismatch between canonical graph/checker and original project path in lowering. Canonicalize root and source paths through the same filesystem system passed to lowering, normalize entry root before constructing generated pipeline, verify checked Program contains every graph module (case-fold only on case-insensitive host). Add project alias regression (junction on Windows, symlink on Linux), and run component-query/generated-pipeline suites explicitly on Windows before bundle tests. No tests run locally for this revision; diagnosis and fix need actual Windows CI confirmation. No change to generated bundle APIs or native runtime. Do not claim prior M3c.2b full acceptance. Target-scoped analysis/fingerprint is separate and remains pending until acceptance of the fix. No dependency/tag/release.

- M3c.2b second Windows regression follow-up: CI 47288776284 at 8d81dfd host-tools/Linux succeeded, Windows failed at generated pipeline/alias tests. All 3 standalone ComponentQuery tests, generated rejection test and junction lowering test passed; virtual read returned undefined for a generated file through original path, and read returned untransformed authored source despite successful lowering report. Fix virtual overlay lookup: first use direct lexical key, otherwise canonicalize closest existing physical ancestor and append nonexistent suffix, for readFile/fileExists/directoryExists/realpath. Keep insertion lexical/canonical validations and use ancestor-aware generated-parent check. Add two focused actual Node22.16.0/TS5.8.3 tests: all nine root/alias/canonical entry/lookup combinations (generated files/dirs, transformed existing source, missing path, no disk writes); symlink/junction parent and override escape rejection. Local Linux tests 2/2 PASS. Add both to host npm suite and Windows explicit tests. Verify exact tested blobs before pushing. Windows CI has not yet accepted the fix; do not claim M3c.2b full acceptance. The canonical alias lookup is for trusted build-local filesystem, not a hostile filesystem sandbox; extra existence/realpath probes may cost time, no memoization or full input freshness. No Rust/UI/native activation. Target-scoped semantic analysis/fingerprint remains pending. No dependency/tag/release.

- M3c.3a target-scoped semantic analysis and observed compilation: indexCheckedProgram extracts the existing semantic index logic from the checked Program; analyzeWebTarget builds a strict conditional Web graph from explicit project asset .ts roots, indexes only authored asset sources (including type-only interfaces), rejects editor-only sources and decorated class modules not reachable at runtime. bundleAnalyzedWeb derives fresh strict metadata, adds explicit roots to generated bootstrap imports, compiles the checked generated graph and returns metadata/IDs plus SHA-256 fingerprint after rechecking observed physical inputs across analysis and bundling. No project writes or cache. Legacy analyze and existing bundle APIs retained. Added 3 target-analysis tests (defines/ID stability, explicit runtime roots, input mutation) and one actual ESM fixture testing deterministic fingerprint, explicit undecorated entry execution and mutation during bundling. New revision not run locally; full CI required. Explicit roots must be ordinary assets .ts modules; no automatic scene/class discovery or entry startup contract, entry module side effects occur during bootstrap before codec readiness. Caller must persist returned IDs and publish output transactionally; freshly allocated IDs differ if not reused. Physical input observer includes compiler-visible reads/probes, host source files, project manifests and lockfiles; fingerprint is host/path-specific, not complete artifact integrity or a security boundary (does not hash esbuild native binary, engine runtime or unobserved asset data). Separate preparation passes are checked for changes by observer, not filesystem transaction; changes after finish or change-and-revert may evade detection. No cache reuse, source-map composition, native loader or Rust/UI activation. New tests not locally executed (no local complete checkout/esbuild).

- M3c.3b.1 opt-in single-entry in-memory Web build cache: createAnalyzedWebCache binds a project root and fixed TS/esbuild/system adapters. build-cache.cjs owns request snapshot/key, accepted persistent-ID mapping, replay of previous input observations, isolated cloned hit result, fail-closed miss/recompile, exclusive build/clear, and a 48 MiB serialized-result admission limit. Successful builds return cache.status hit/miss; new IDs must be passed back before a hit is allowed. compileAnalyzedWeb internally retains revalidation closure with private fingerprint input snapshot; public bundleAnalyzedWeb API remains unchanged. Three actual local Node22.16.0 cache-policy tests PASS with injected compiler; exact blobs verified. Added real esbuild integration fixture counting calls and checking declaration/lockfile/defines invalidation, caller mutation isolation and failure; new CI pending. Single successful result per cache instance, full artifact reuse rather than incremental AST/module recompilation. No cross-process/disk cache, no ID disk persistence, no actual Rust Build integration. Host must persist IDs and publish output under its own transaction policy. Cache uses observed inputs only, not whole project/engine binary/asset integrity; replay is synchronous, may be expensive, cannot prevent changes after verification or change-and-revert. 48 MiB applies to serialized result, not total heap/observer footprint. Same compiler instance assumed immutable; restart after host tool updates. Exact request array order is part of key; conservative misses allowed. Local test uses injected compiler, actual esbuild integration not run locally. Next M3c.3b.2 staged host CLI/ID persistence contract then Rust worker integration; source-map/native acceptance separate. No dependency/tag/release.

- M3c.3b.2a staged compilation CLI build-stage.cjs accepts versioned Web request JSON with absolute project root, explicit entries, previousIds and options; invokes internal compileAnalyzedWeb with pinned TS/esbuild. Requires an empty plain stage outside project root, writes five fixed exclusive artifacts (bundle.mjs, bundle.mjs.map, index.json, ids.json, report.json), verifies observed inputs and request bytes again after staging, then writes manifest.json last with request SHA-256, fingerprint, exact artifact sizes and hashes. Rejects changed prior IDs and invalid requests; best-effort removes its own files on error. No source writes or actual ID persistence; host must validate and accept staged IDs. Three local Node22.16.0 tests PASS using injected compiler, exact tested blob verification. Added actual Node child-process CLI integration test for successful stage, repeat with accepted IDs and type failure; full CI pending. Manifest is completion marker, not authentication or crash-safe transaction; accept only successful child exit plus strict Rust validation. Stage must be exclusively host-owned, no hostile concurrent filesystem guarantees; forced kill can leave partial artifacts, host must discard them. Revalidation is point-in-time, not protection after child exits. 8 MiB request/each JSON artifact, 32 MiB combined bundle/map; no cache across process invocations, no direct persistent ID file writes, no Rust consumer yet. Next M3c.3b.2b Rust manifest validation and ID persistence under project lock, then worker/process cancellation and staged publication, with native runtime acceptance separate. No dependency/tag/release.

- M3c.3b.2b Rust staged manifest consumer: src/infrastructure/web_compilation.rs adds Serde request/options/report/manifest DTOs and independent verification of request hash, protocol, exact stage filenames, bounded plain-file reads, combined bundle size, SHA-256 and actual bytes. Reuse SemanticDocument -> SemanticIndex validation, require strict bindings and preserve previous IDs, require staged IDs equal index IDs; check report profile and source map version. Return verified in-memory code/map/metadata/IDs/report/fingerprint (no reread, no writes). Added 3 Rust policy unit tests and ignored actual Node-stage cross-language test invoked explicitly on Windows CI. Added pinned sha2 0.10.9 with Cargo.lock entries based on official crates.io-index metadata; no local cargo/rustc, lock resolution and compile/tests must be confirmed by CI. Independent stage verification only; caller must require successful trusted child exit, exclusive stage and immutable request bytes. Not a security boundary against hostile filesystem changes or forged producer manifest; no full report graph DTO/semantic validation, no source freshness after Node exit, no process adapter/cancellation, no persistent ID file writes or publication yet. Existing Build/Preview unchanged. Next process adapter and project lock/ID persistence, then staged output integration. No tag/release.

- M3c.3b.2c Rust Node Web compiler adapter: extract shared ProjectLock, RunDirectory, bounded diagnostics and controlled direct-child wait into infrastructure/host_process.rs, reuse in existing semantic generator. NodeWebCompiler accepts trusted absolute Node/tool paths (host env COCOS_SEMANTIC_NODE and COCOS_WEB_COMPILER_TOOL), writes private request and empty stage outside project, removes NODE_OPTIONS/NODE_PATH/ESBUILD_BINARY_PATH, handles timeout/cancellation, verifies successful child artifacts using Rust consumer, checks prior ID bytes unchanged, returns PendingWebCompilation holding same settings/.semantic-generation.lock as semantic generator. Explicit accept_ids uses exclusive sibling temp, sync_all and same-directory replacement after checkpoint and original-byte comparison; preserves identities and keeps lock until pending is dropped. Three actual Node adapter tests added to Windows CI (lock/existing IDs/replacement/type failure, timeout/cancel, external mapping change/cancelled acceptance). No local Rust toolchain; compile and tests pending CI. No Build/Preview activation or automatic ID acceptance. ID acceptance is a separate reservation, not an atomic transaction with build output; cancellation racing the final rename or later publication failure can leave newly reserved IDs, which should not be reused for another identity. Lock protects cooperating writers only; external changes after comparison and source changes after Node exit are not prevented. Direct child kill/reap only, no guaranteed esbuild process-tree kill; diagnostic read bounded, file size not capped; cleanup best effort. No fsync directory/crash recovery guarantee. Pending result owns lock; keep it alive through publication. Next M4 staged artifact output and M6 opt-in worker integration; native/browser bootstrap acceptance separate. No new dependencies/tag/release.

- M4a experimental standalone Web module publication: infrastructure/build/web_modules.rs exposes publish_web_modules using NodeWebCompiler + verified in-memory artifacts + existing StagedOutput. Fixed build/web-modules destination; refuses to replace output without exact ownership marker .cocos-module-output. Writes bundle.mjs, map, index.json, report.json and module-output.json receipt with SHA-256/byte lengths, fingerprint, runtimeActivated:false and bootstrap export. No standalone ids.json in output; IDs reserved in project settings after staging. Output lock acquired before semantic lock; Publishing CAS before ID acceptance, holds pending project lock through publication; prior output remains on compilation/cancellation failure, existing StagedOutput rollback on rename failure. Two Rust unit tests for ownership/pre-cancellation and one actual Node->Rust publication/rebuild/failure/ID continuity fixture wired into Windows CI. Existing legacy build/web and preview unchanged. Module-only artifact, not runnable game output: no engine external cc provisioning, browser loader/HTML, Scene/Prefab/asset load, native runtime or Build UI activation. API requires explicit entry/declaration roots, fresh BuildControl, trusted Node tool. Source freshness is checked in child before exit, not a filesystem transaction through publication. Ownership marker protects unmarked directories, not hostile modification; same-directory two-rename rollback is not crash-atomic. IDs reserved before output rename remain on later publication failure. No local Rust toolchain; new code/tests not run locally, CI pending. Next M4b module-only opt-in Build Worker/Panel adapter and explicit configuration, then engine loader acceptance separately. No new dependency/tag/release.

- M4b opt-in module-only Build Worker and Build Panel: optional serde-defaulted WebModuleBuildOptions in application BuildOptions, typed WebModuleOutputReport moved to application and re-exported by infrastructure. FsBuilder dispatches explicitly to trusted NodeWebCompiler + publish_web_modules with effective defines; legacy remains default, no scene/assets or runtime activation. Module mode rejects Preview/non-Web/native exports/legacy semantic preflight and empty roots; reserved legacy platform web-modules (case insensitive) rejected before touching output. BuildJob checks options and suppresses browser auto-launch. Build Panel adds experimental checkbox, editable entry/declaration path lists, incompatible-option validation, Build Modules label, disabled Browser Preview button, separate module report/fingerprint/output paths; context logs module-specific result. Added old JSON compatibility assertions, invalid mode test and actual Node-backed worker test in Windows CI. Previous M4a three CI jobs succeeded. New Rust/UI code not run locally. No actual graphical UI smoke, Rust toolchain unavailable locally, new CI pending. Module roots explicitly specified; no persistence beyond existing in-memory BuildOptions, no automatic entry discovery, no runnable browser/engine host, native scene integration, asset packaging or runtime acceptance. Module mode rejects legacy flags rather than silently changing them; switching off module mode restores legacy options but drops module root list. Preview in Editor stays existing path. No new dependencies/tag/release. Next M5 explicit browser runtime host/engine external contract and real engine acceptance; source-map composition separately.


- 2026-12-05: custom shader/renderer plan expanded in [RENDERING_TOOLS_ROADMAP.md](RENDERING_TOOLS_ROADMAP.md), paired R12–R20 Engine. M4b CI accepted; M5/E3/E7 critical path retained. No runtime code.


## Rendering V2 and Light 2D (2026-12-05)
[LIGHT_2D_AND_RENDERING_V2_ROADMAP.md](LIGHT_2D_AND_RENDERING_V2_ROADMAP.md) controls new Editor 13.14–13.15, 11.7–11.12, 5.8, 15.6, 8.4 paired engine V0–V5/L0–L10 (R7/E10.1 refinement). Owner permits high-level engine renderer rebuild after ADR/real baseline; no duplicate Rust game renderer. Keep legacy projects and explicit migration/rollback. ScriptableObject Renderer2D settings, Light2D/ShadowCaster2D inspector and gizmos, normal/mask/emission import, tilemaps, pixel-perfect, Shader Graph and real lighting debugger. M5/E3/E7/R0 first; V1/R12a/R13a then L0/L1 + 13.14/11.7 vertical slice. No implementation or GPU/UI acceptance in this planning session.


## Runtime systems and content delivery refinement — 2026-12-05
[RUNTIME_SYSTEMS_AND_CONTENT_DELIVERY_ROADMAP.md](RUNTIME_SYSTEMS_AND_CONTENT_DELIVERY_ROADMAP.md) adds PS/TX/IN/CP paired work: Unity-style Particle modules and UI particle output, TextMeshPro replacing game Label/RichText, Input Actions/PlayerInput/UI, Content Groups/address/labels/external packages and signed content + permitted gameplay patch pipeline. CP5 replaces single ESM artifact limitation with package/chunk graph and registry/ABI contracts; restart activation default, live module swap opt-in later. Explicit target policy, no legacy runtime, no auto deploy/release. Planned; real M5/E3/E7/N2 gates before acceptance. Engine plan commit f720a9fdb99e26ea92dda38782f0715508023f6e.


## Feature Clipping / Web-Mobile-PC target refinement — 2026-12-05
[FEATURE_CLIPPING_AND_PLATFORM_ROADMAP.md](FEATURE_CLIPPING_AND_PLATFORM_ROADMAP.md) pairs FC0–FC8 with Editor 8.10–8.13-FC/5.11-FC/15.9-FC. Engine de4cf43 implements planning-only FC0a feature catalog and dependency resolver, 5/5 local tests passed (exact remote blobs verified); no physical clipping yet. Engine-owned catalog, discovered roots and preserve declarations for serialization/reflection/DLC, explicit target/backend/ABI/policy and actual device gates, measured size reports. M5/E3/E7 real runtime critical path; no legacy fallback, unsupported/untested target errors, no automatic release/deploy. Editor plan only.


## Shader pre-compilation and cross-bundle warmup — 2026-12-05
[SHADER_PRECOMPILATION_ROADMAP.md](SHADER_PRECOMPILATION_ROADMAP.md) pairs SP0–SP8 with Editor 13.22/13.23-SP, 8.14/8.15-SP, 5.12-SP and 15.10-SP. Engine b7ce6e3 implements planning-only SP0a package closure, boot/on-demand shader variant dedup, feature/target rejection, stable hashes (5/5 local tests, exact blobs verified). Actual offline compilation, GPU PSO warmup, late-load remote bundle activation, signed manifests, feature clipping and hot-update integration remain planned. No legacy fallback, no code/release/deploy in Editor. M5/E3/E7 critical; SP0b actual descriptor/evidence next.

## SP2c.1 — Rust shader artifact-only compilation and staged publication (2026-12-06)
Engine CLI pinned [8d87311](https://github.com/PhuNope/cc-engine-custom/commit/8d87311034eeb0d69db159ea1cdd5cce3ffb74d1), Engine CI [47555591945](https://github.com/PhuNope/cc-engine-custom/actions/runs/47555591945) passed. Application ShaderCompiler port, ShaderCompileInput exact request JSON/hash store and typed summary/metrics/report. Infrastructure NodeShaderCompiler trusted absolute COCOS_SHADER_NODE/COCOS_SHADER_CLI/COCOS_SHADER_HOST_OPTIONS, host config snapshot, versioned identify/compile envelope, direct-child wait_controlled cancellation/120s per CLI invocation, bounded response reads, no shell. Rust shader_artifacts verifier independently checks manifest digest, toolchain/effect/qualification/counts/metrics, consumer closure from request, role/source/entry reference integrity, exact file set, raw SPIR-V size/magic/SHA-256 and aggregate 64 MiB, returns in-memory snapshots. It trusts Engine for compiler semantics and JS PSO hash canonicalization, not a duplicate shader planner. New infrastructure::build::shader_artifacts::publish_shader_artifacts uses existing StagedOutput and BuildControl, fixed build/shader-artifacts output with ownership marker, writes only snapshots, publication cancellation boundary; no legacy Web/Preview mutation. Windows/Linux workspace tests guard unowned/cancelled output; Linux CI additionally checks out pinned public Engine, installs compiler and runs actual Rust-to-Engine CLI integration including cold/warm cache, valid publish and invalid PSO rollback. CI pending at commit; no local Cargo/real compiler execution. This is an opt-in callable service, not wired to BuildOptions/BuildJob/UI yet, one effect, Linux Vulkan artifacts only, not playable game/native GPU qualification. Direct child stop only (grandchildren may outlive cancellation); stdout/stderr use private log files with bounded reads, not hard disk-write quotas; trusted local host and directories required. Next SP2c.2: worker integration, UI/profile explicit request selection, typed diagnostics/progress, tests for malformed CLI output, tampering and timeout/cancellation; then automatic variant discovery and cross-bundle package manifests. M5/E3/E7 remain critical. No dependencies/tag/release.

## SP2c.2a — Shader artifact build profile, worker and Build Window (2026-12-06)
Prior Editor SP2c.1 CI [47556075327](https://github.com/PhuNope/cocos-editor-rust/actions/runs/47556075327) passed all jobs including real pinned Engine CLI. BuildOptions optional ShaderArtifactBuildOptions {request,source_store} default settings/shaders/request.json and settings/shaders/sources, Linux Vulkan explicit target; rejects Preview, module/native/semantic flags, extra defines and reserved legacy output platform identifiers; project-relative settings/ paths only, plain file/dir per component, bounded request snapshot on worker. FsBuilder routes before legacy pipeline to NodeShaderCompiler + StagedOutput, BuildReport optional shader_artifacts, BuildJob suppresses browser launch, BuildStage::ShaderCompilation added to atomic state mapping, Console logs metrics on success and existing errors on failure. Build Window checkbox selects profile, edits request/store, disables settings while busy, exposes Compile Shaders, disables Browser Preview, shows actual stage/binary/pipeline counts, binary KiB, wall/stage time, cache rate and manifest hash; existing module/legacy outputs preserved. Debug/Release and active game defines do not alter explicit shader variants. Workspace regression for profile path/conflict/serialization and real Linux pinned Engine worker test cold/warm/invalid request rollback added; CI pending, no local Cargo test/UI execution. Settings are current BuildOptions session data (serde-compatible, no new persistent profile manager); explicit prepared request/store still required, no automatic discovery or editor asset picker. Cancellation only direct CLI child, no native GPU or runnable output; no Windows-native Vulkan qualification. Next SP2c.2b: adversarial process/output verification and cancellation tests plus project profile persistence as needed, then SP1b automatic variant discovery / SP3 cross-bundle packaging. No dependencies/tag/release.
