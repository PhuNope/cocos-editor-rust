# Handoff

Phiên mới đọc file này trước, rồi `docs/DEVELOPMENT_PLAN.md`, `docs/ARCHITECTURE.md`, `AGENTS.md`.
Cuối mỗi phiên đẩy code: sửa file này (entry mới trên cùng trong *Log*).

## State (2026-12-03)

- Ba repo: editor + `cocos-shared/` = [cocos-editor-rust](https://github.com/PhuNope/cocos-editor-rust), Dashboard = cocos-dashboard-rust, engine = cc-engine-custom. Layout dev: `docs/REPOS.md`.
- Người dùng cuối chỉ tải Dashboard. Dashboard (phase D0) lấy editor từ Release `v*`, git `main`, hoặc folder custom. Tên binary giữ `EDITOR_PROGRAM` (`cocos_editor_rs`). Repo này không làm installer.
- Plan đi tiếp: `docs/DEVELOPMENT_PLAN.md`. `PLAN.md` vẫn là log đã làm.
- Workflow chủ repo: push `main` liên tục. Chỉ tag và build release khi chủ repo chốt. Chưa có release nên Dashboard chưa có bản nào để tải.
- Editor: clean architecture đủ layer. Prefab + variant đã có. Chưa có prefab edit mode, nested hoàn chỉnh, override từng property, export `.scene` Cocos, preview chạy script.
- Test lần chốt trước (2026-12-02, máy Windows GNU): editor 23 unit + 8 `editor_flow` + 4 `ui_drag`, cocos-shared 3. Phiên này chỉ thêm docs, không chạy lại test.

## Phiên này đã làm

- Ghi hợp đồng phân phối vào `docs/DEVELOPMENT_PLAN.md`. Cài editor thuộc Dashboard D0, không thêm phase mới trong repo này.
- Cập nhật handoff. Không sửa Rust.

## Chưa kiểm chứng

- Mọi tương tác chuột thật (Add Component popup, drag highlight, dialog Original/Variant, Dashboard).
- WebStorm sau "Update API for IDE".
- Preview chưa chạy script game.
- Màu, zoom, phím tắt đánh dấu estimate trong `MECHANICS.md`.

## Việc kế (đúng plan)

1. Phase 1.1 Prefab edit mode (`domain/prefab.rs`, `application/context.rs`, `commands.rs`, Hierarchy + Inspector).
2. 1.2 nested, 1.3 per-property override, 1.4 variant list.
3. Không đổi tên `EDITOR_PROGRAM` trừ khi sửa Dashboard trong cùng đợt.
4. Chưa tag release.

## Bẫy

- `egui` `dnd_release_payload` nuốt payload sai kiểu. Mọi drop dùng `presentation/dnd.rs` `released::<T>()`.
- Popup đóng khi click bên trong: `PopupCloseBehavior::CloseOnClickOutside`.
- Glyph emoji thành ô vuông; icon vẽ bằng `cocos_shared::theme`.
- `.cargo/config.toml` trỏ `dlltool` tuyệt đối máy cũ. Không đổi toolchain sang LLVM dlltool.
- UUID suy từ url. Folder `editor` hoặc `.editor-only` không được build.
- `sample-project/assets/editor/Enemy.prefab` nằm folder editor-only.

## Log

- 2026-12-03 — Plan: user chỉ tải Dashboard; editor được lấy theo D0. Không đổi code.
- 2026-12-03 — Thêm development plan + cập nhật handoff. Không đổi code.
- 2026-12-02 — Ba repo trên GitHub. `cocos-shared` trong repo editor. Dashboard và engine là repo riêng.
- 2026-12-02 — Dashboard double-click / trash, fix drag-and-drop, sample prefab, `tests/ui_drag.rs`.
- 2026-12-01 — Prefab variant, dirty flag, ObjectField, Add Component popup, script drop, Dashboard, editor-only folder, TS editor API.
- Trước đó — xem `PLAN.md` mục *Done*.
