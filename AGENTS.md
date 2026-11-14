# Repository instructions

## Bắt đầu công việc

1. Đọc `IMPLEMENTATION_INDEX.md` để xác định module và thứ tự dependency.
2. Đọc `PLAN.md` của module sẽ thay đổi.
3. Đọc sub-plan tương ứng; không code ngoài phạm vi work package đang làm.
4. Đọc `docs/standards/CODING_STANDARDS.md` và chuẩn ngôn ngữ liên quan.
5. Đọc `docs/architecture/MODULE_DEPENDENCIES.md` trước khi thêm dependency mới.

## Quy tắc kiến trúc bắt buộc

- `crates/domain` không phụ thuộc database, HTTP, UI, nền tảng hoặc OpenAI.
- `crates/game-engine` điều khiển state; UI và connector không tự chuyển state.
- Connector chỉ chuyển raw platform event thành contract chung.
- AI không chấm đúng/sai và không xác định người nhanh nhất.
- PostgreSQL là dữ liệu cloud dài hạn; SQLite là cache/event log local.
- React Overlay chỉ render state, không tính điểm hoặc tự quản lý timer nghiệp vụ.
- Secrets không được đưa vào frontend bundle, log, fixture hoặc SQLite plaintext.
- Không thêm TikTok production integration khi chưa có quyền truy cập hợp lệ.

## Quy tắc thay đổi

- Thay đổi contract: cập nhật schema, fixture, generated types và contract tests cùng commit.
- Thay đổi rule game: cập nhật domain tests và tài liệu functional flow.
- Thay đổi state machine: cập nhật transition table, recovery tests và overlay behavior.
- Thay đổi database: tạo migration; không sửa migration đã phát hành.
- Thêm dependency: ghi lý do trong PR/commit và không vi phạm dependency direction.
- Không để TODO không có issue/work-package reference.

## Chất lượng code

- Tên phải diễn tả nghiệp vụ; tránh `data`, `item`, `manager`, `helper` nếu có tên cụ thể hơn.
- Hàm nhỏ, một trách nhiệm, trả lỗi có kiểu thay vì chuỗi tự do.
- Không swallow error; lỗi phải được xử lý, chuyển đổi hoặc propagate có context.
- Dùng monotonic clock cho thời gian trong vòng chơi.
- Mọi handler nhận event/command phải idempotent hoặc ghi rõ lý do không thể idempotent.
- Không log raw token, API key, Authorization header hoặc raw chat ngoài debug opt-in.

## Kiểm thử bắt buộc

- Domain rule: unit test và property test khi phù hợp.
- Adapter/network: fixture và integration test.
- Bug fix: phải có regression test tái hiện lỗi.
- State/recovery: test replay và restart.
- UI: test state rendering quan trọng; không test implementation detail.

## Tài liệu

- Mỗi module có `PLAN.md`.
- Mỗi work package lớn có file trong `plans/`.
- Mỗi tài liệu kết thúc bằng `## Tài liệu liên quan`.
- Khi hoàn tất work package, cập nhật checkbox và ghi quyết định mới vào ADR nếu có.

## Tài liệu liên quan

- [Chỉ mục tài liệu](./docs/README.md)
- [Chỉ mục triển khai](./IMPLEMENTATION_INDEX.md)
- [Coding standards](./docs/standards/CODING_STANDARDS.md)
- [Module dependencies](./docs/architecture/MODULE_DEPENDENCIES.md)

