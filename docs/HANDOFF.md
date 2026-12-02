# Handoff

Phiên mới đọc file này trước, rồi `docs/DEVELOPMENT_PLAN.md`, `docs/ARCHITECTURE.md`, `AGENTS.md`.
Cuối mỗi phiên đẩy code: sửa file này (entry mới trên cùng trong *Log*).

## State (2026-12-03)

- Ba repo: editor + `cocos-shared/` = [cocos-editor-rust](https://github.com/PhuNope/cocos-editor-rust), Dashboard = cocos-dashboard-rust, engine = cc-engine-custom.
- Prefab edit mode (phase 1.1): double-click `.prefab` thường (không phải variant) gửi `edit-prefab`. Cảnh cũ nằm trong `PrefabEditSession`. Save ghi lại file. Exit trả scene và undo stack cũ. Variant vẫn Instantiate khi double-click.
- Nút Hierarchy: Save / Exit. Inspector: Edit Prefab khi không phải variant. Ctrl+S khi đang sửa prefab gọi `save_prefab_edit`.
- `Scene::from_prefab` / `prefab_parts` là đường domain. Chưa có nested apply (1.2) hay override từng property (1.3).
- `cocos-shared/engine-features/README.md` ghi đây là source of truth.
- Workflow: push `main`. Chưa tag.

## Phiên này đã làm

- Phase 1.1 prefab edit mode.
- README engine-features: nguồn thật, liệt kê đủ 6 file kể cả `InspectorAttributes.ts` và `EditorApi.ts`.

## Chưa kiểm chứng

- `cargo test` (máy sandbox không link được GTK/`eframe`).
- Chuột thật: double-click prefab, Save, Exit, scene cũ còn đúng.
- Prefab có node id trùng, hoặc prefab rỗng.

## Việc kế

1. Phase 1.2 nested prefab, rồi 1.3 override từng property.
2. Không đổi `EDITOR_PROGRAM`.
3. Chưa tag release (Dashboard D0 đang chờ bản `v*` mới có gì để tải).

## Bẫy

- `egui` `dnd_release_payload` nuốt payload sai kiểu. Mọi drop dùng `presentation/dnd.rs` `released::<T>()`.
- Popup đóng khi click bên trong: `PopupCloseBehavior::CloseOnClickOutside`.
- Glyph emoji thành ô vuông; icon vẽ bằng `cocos_shared::theme`.
- `.cargo/config.toml` trỏ `dlltool` tuyệt đối máy cũ. Không đổi toolchain sang LLVM dlltool.
- UUID suy từ url. Folder `editor` hoặc `.editor-only` không được build.
- `open_scene` / `new_scene` từ chối khi đang ở prefab edit mode, để khỏi mất scene đang cất.
- Sửa `engine-features/` ở repo engine sẽ bị sync đè. Sửa bản trong `cocos-shared`.

## Log

- 2026-12-03 — Prefab edit mode (1.1) và README source-of-truth cho engine-features.
- 2026-12-03 — Plan: user chỉ tải Dashboard; editor được lấy theo D0.
- 2026-12-03 — Thêm development plan + cập nhật handoff.
- 2026-12-02 — Ba repo trên GitHub. `cocos-shared` trong repo editor.
- Trước đó — xem `PLAN.md` mục *Done*.
