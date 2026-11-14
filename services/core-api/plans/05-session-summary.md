# 12.05 — Session summaries

- [x] Idempotent upload theo session ID.
- [x] Aggregate rounds/participants/correct rate.
- [x] Không upload raw chat mặc định.
- [x] Retry và conflict handling.
- [x] Admin report tối thiểu.

## Nghiệm thu

- Retry không nhân đôi báo cáo.
- Privacy retention được áp dụng.

## Kết quả

- **Contract:**
    - Upload đã có từ 00.04: `POST /v1/session-summaries` trong [cloud-core.v1](../../../contracts/openapi/cloud-core.v1.openapi.json).
    - 12.05 thêm `session-report-response` và `GET /v1/reports/sessions` (tag `reports`) trong [cloud-admin.v1](../../../contracts/openapi/cloud-admin.v1.openapi.json).
- **Upload idempotent** (`App\Summaries\SummaryIngest`, scope `studio.summary.write`):
    - Khóa là `session_id`. Nội dung so bằng SHA-256 của JCS body, nên khác thứ tự key hay khoảng trắng vẫn là cùng nội dung.
    - Lần đầu: 201 `accepted`. Gửi lại cùng nội dung: 200 `duplicate`, giữ `received_at` của lần đầu.
    - Khác nội dung: 409 `summary_conflict`, bản đầu giữ nguyên.
    - Hai upload đồng thời: unique key chặn, bản thua được so với bản thắng.
    - `device_id` phải là device đang xác thực.
- **Quy tắc nhất quán** (`App\Summaries\SummaryRules`, `summary_inconsistent` 422):
    - `ended_at` ≥ `started_at`.
    - `round_number` chạy 1..n. Mỗi vòng có số đáp án đúng ≤ số đáp án; vòng scored có `has_winner` ⇔ có đáp án đúng.
    - Tổng bằng tổng các vòng. Có đáp án thì phải có người chơi.
    - `package_id` là version đã publish của đúng `game_pack_id`/`game_pack_version` (phiên pin một version).
- **Aggregate:** lưu số phiên, vòng, vòng đã chấm, người chơi, đáp án, đáp án đúng. Báo cáo tính bằng SQL aggregate, tổng và theo game pack. `correct_rate_permille` là số nguyên làm tròn xuống (không có khi chưa có đáp án).
- **Không raw chat:** contract `additionalProperties: false` từ chối comment, tên hiển thị, `platform_user_id`. Server chỉ lưu field tổng hợp và không log body.
- **Báo cáo admin** (`App\Summaries\SessionReport`, scope `reports.read`, chỉ admin):
    - Mặc định 30 ngày gần nhất, lọc theo `game_pack_id`.
    - `from` < `to`, khoảng tối đa 366 ngày, RFC 3339. Kèm `retention_days` đang áp dụng.
- **Retention** (`core:prune-session-summaries`, chạy hằng ngày qua scheduler):
    - Xóa số liệu của phiên kết thúc trước `now - CORE_SUMMARY_RETENTION_DAYS` (mặc định 365).
    - Receipt (chỉ `session_id`, checksum, thời điểm nhận; không có số liệu hay dữ liệu cá nhân) được giữ, để Studio retry muộn vẫn nhận `duplicate` và không tạo lại số liệu đã xóa.
- **Nghiệm thu:** 100 test (12 mới). Pint và PHPStan level 8 sạch.
    - "Retry không nhân đôi báo cáo":
        - Retry khác thứ tự key và khoảng trắng → `duplicate` với `received_at` cũ.
        - Báo cáo vẫn đếm 1 phiên.
        - Nội dung khác → `summary_conflict`, giữ bản đầu.
    - "Privacy retention được áp dụng": lệnh dọn xóa phiên quá hạn, giữ phiên mới, chạy lặp an toàn. Upload lại phiên đã dọn là `duplicate`. Retention không hợp lệ (< 1) thì lệnh từ chối chạy.
- **Chưa làm:**
    - Báo cáo cho từng streamer (mới có `user_id` trong dữ liệu).
    - Dọn change feed theo retention: chưa cần vì feed không chứa dữ liệu cá nhân.

## Tài liệu liên quan

- [Cloud Core API plan](../PLAN.md)
- [Functional flows](../../../docs/architecture/FUNCTIONAL_FLOWS.md)
- [Coding standards](../../../docs/standards/CODING_STANDARDS.md)
- [Cloud Sync contract](../../../contracts/plans/04-cloud-sync.md)
