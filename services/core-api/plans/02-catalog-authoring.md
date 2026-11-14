# 12.02 — Catalog và authoring

- [x] CRUD category/game pack/question.
- [x] Question type validation.
- [x] Asset upload và metadata.
- [x] Draft workflow.
- [x] Preview và duplicate detection cơ bản.

## Nghiệm thu

- Exact-word answer không rỗng và display pattern hợp lệ.
- Asset không hợp lệ không được publish.

## Kết quả

- **Contract** (thêm trước khi code), endpoint `/v1/catalog/*` trong [cloud-admin.v1](../../../contracts/openapi/cloud-admin.v1.openapi.json):
    - 11 schema `catalog-*` kèm fixture.
    - Mã lỗi `question_invalid`, `asset_invalid` (422), `catalog_item_not_found` (404), `game_pack_archived` (409).
    - Request ghi câu hỏi dẫn xuất từ `game-pack-content` `$defs/question` (bỏ `question_id`). Contract test `catalog.contract.test.ts` fail nếu hai định nghĩa lệch nhau. Response dùng thẳng định nghĩa trong package.
    - Test registry giờ nạp cả schema top-level để `$ref` URN giữa các schema hoạt động.
- **Quyền:** đọc cần `catalog.read`, ghi cần `catalog.write` (editor, admin). Streamer bị `insufficient_scope`. Mọi thay đổi ghi audit `catalog_*`.
- **Draft workflow:** game pack `draft` thì sửa được. `archive` là idempotent, sau đó mọi sửa đổi bị `game_pack_archived`. Bản đã publish là immutable và thuộc 12.03.
- **Câu hỏi:**
    - Lưu đúng field của `game-pack-content` question, đã qua validator.
    - `position` luôn liên tục 1..n khi thêm (chèn), di chuyển và xoá. Mỗi game pack tối đa 500 câu.
- **Quy tắc ngoài schema** (`App\Catalog\QuestionRules`, `DisplayPattern`):
    - Đáp án exact-word không rỗng và đã trim: kiểm ở schema, trả `invalid_request`.
    - Display pattern khớp đáp án theo từng grapheme (NFC): cùng số ô, dấu cách đúng chỗ, ô lộ ra đúng ký tự, có ít nhất một `_`. Chỉ cho `exact_word`/`image_word`.
    - Multiple choice: đáp án nằm trong choices, `choice_key` không trùng.
    - `image_asset_id` phải là ảnh của cùng game pack.
- **Asset** (`App\Catalog\AssetInspector`):
    - Định dạng xác định từ magic bytes + `getimagesizefromstring`, không tin tên file/Content-Type.
    - Chỉ nhận PNG/JPEG/WebP, ≤ 5 MiB, 1–8192 px. Không nhận SVG vì có thể chứa script.
    - File sai/hỏng/quá lớn bị `asset_invalid` và không được lưu. Upload lại cùng file trả asset cũ (idempotent theo SHA-256).
    - Lưu trên disk `local` (S3 ở 16.03).
- **Preview** (`App\Catalog\PreviewBuilder`):
    - Blocking: `no_enabled_questions`, `image_asset_missing`.
    - Warning: `duplicate_prompt`, `duplicate_answer` (so sau khi NFC, trim, gộp khoảng trắng, chữ thường).
    - `is_publishable` = không có blocking. 12.03 sẽ dùng kết quả này làm điều kiện publish.
- **Nghiệm thu:** 45 feature/unit test (19 test mới cho catalog), response kiểm bằng schema contract. Pint và PHPStan level 8 sạch.
    - "Exact-word answer không rỗng và display pattern hợp lệ": test rỗng, chưa trim, sai số ô, lộ sai ký tự, không có `_`, dấu cách lệch, tiếng Việt NFD.
    - "Asset không hợp lệ không được publish": file hỏng hoặc sai định dạng không vào DB/storage; câu hỏi chỉ tham chiếu được ảnh hợp lệ cùng game pack; ảnh biến mất thì preview chặn publish.
- **Phát sinh:** `CloudApiException` giờ đưa message giải thích (chuỗi cố định) vào body lỗi. Unit test `CloudErrorCodeTest` bảo đảm mọi code PHP khớp category/status của contract.

## Tài liệu liên quan

- [Cloud Core API plan](../PLAN.md)
- [Publishing plan](./03-publishing.md)
- [Domain entities](../../../crates/domain/plans/01-entities.md)
