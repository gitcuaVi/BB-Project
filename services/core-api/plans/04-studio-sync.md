# 12.04 — Studio sync

- [x] Manifest endpoint theo cursor.
- [x] Download signed package/assets.
- [x] Resume download.
- [x] Deleted/deprecated package handling.
- [x] Idempotent sync acknowledgement.

## Nghiệm thu

- Sync lỗi giữa chừng không activate package thiếu.
- Version cũ tiếp tục chạy được.

## Kết quả

- **Contract:**
    - Phía Studio đã có từ 00.04 trong [cloud-core.v1](../../../contracts/openapi/cloud-core.v1.openapi.json): `GET /v1/sync/changes`, `GET /v1/packages/{id}/manifest`, `GET /v1/packages/{id}/files/{sha256}`.
    - 12.04 thêm phía admin trong [cloud-admin.v1](../../../contracts/openapi/cloud-admin.v1.openapi.json): `POST .../versions/{version}/deprecate` và `.../revoke`.
- **Change feed** (`App\Sync\ChangeFeed`, bảng `catalog_changes`):
    - Append-only, thứ tự theo `sequence`. Publish/republish ghi `package_published`, deprecate/revoke ghi change tương ứng trong cùng transaction.
    - Mỗi version nhận mỗi loại change tối đa một lần (unique).
    - Ghi feed khóa một dòng `catalog_feed_locks` tới khi commit, nên thứ tự commit trùng thứ tự sequence. Studio đọc theo cursor không bỏ sót change của transaction commit muộn.
- **Cursor** (`App\Sync\SyncCursor`):
    - Opaque, mã hóa sequence cuối của trang. Không có cursor = full sync từ đầu feed.
    - Cùng cursor luôn ra cùng trang (trừ `server_time`), nên trang bị ngắt trước khi commit được tải lại an toàn.
    - Cursor hỏng thì `invalid_request`. Cursor vượt feed hiện có (feed dựng lại) thì `sync_cursor_expired` (410), Studio full sync lại.
    - Kiểm `limit` 1–200 và header `Studio-Version`.
- **Ack idempotent** (`device_sync_states`): gửi cursor nghĩa là device đã commit tới đó. Server ghi `max(acknowledged, sequence)`, nên gửi lặp hoặc gửi cursor cũ không làm lùi. Ghi kèm `studio_version` và `last_synced_at`.
- **Download** (`PackageController`, scope `studio.package.download`):
    - Manifest trả đúng byte đã ký (khớp `manifest_sha256` của sync), `ETag`, cache `immutable`.
    - File tải theo sha256 của đúng version đó: file của version khác hoặc sha lạ thì `package_file_not_found`.
    - Kiểm quyền tải package premium đã hoàn thành ở 12.06; change feed vẫn chứa metadata catalog chung.
- **Resume** (`App\Sync\ByteRange`):
    - Hỗ trợ `Range: bytes=N-` và `bytes=N-M` trả 206 + `Content-Range`.
    - `If-Range` khác ETag thì trả cả file. Range nhiều khoảng hoặc sai cú pháp bị bỏ qua (200).
    - Bắt đầu ≥ size thì 416 `range_not_satisfiable` + `Content-Range: bytes */size`.
- **Deprecated/revoked** (`App\Sync\VersionLifecycle`, scope `catalog.publish`):
    - Chỉ tiến available → deprecated → revoked. Gọi lặp hoặc yêu cầu lùi là no-op 200, không ghi change/audit thêm.
    - Deprecated vẫn tải và chạy được. Revoked không còn được phục vụ tải (`package_not_found`); phiên đang chạy giữ bản đã pin. Admin vẫn đọc được manifest để audit.
    - Gỡ cả game pack = revoke từng version (không có change "xóa game pack", theo contract).
- **Nghiệm thu:** 88 test (12 mới). Pint và PHPStan level 8 sạch.
    - "Sync lỗi giữa chừng không activate package thiếu":
        - Tải lại trang bị ngắt cho cùng change.
        - File thiếu byte bị bộ kiểm Studio (`tests/Support/StudioPackageVerifier`) từ chối với `file_size_mismatch`.
        - Resume bằng Range + If-Range ghép đúng file và activate.
    - "Version cũ tiếp tục chạy được": sau khi publish version mới và deprecate bản cũ, bản cũ vẫn tải qua HTTP với đúng byte như trước và activate. Revoke bản mới không ảnh hưởng bản cũ.
    - [15.02e](../../../tests/plans/09-cloud-interruption.md) kiểm bản cũ bằng đúng byte trong cùng kịch bản bản mới tải dở và resume qua Range.
    - Replay feed hai lần theo quy tắc chỉ tiến cho ra đúng trạng thái server.
- **Chưa làm (ghi để sau):**
    - Dọn feed cũ theo retention (khi đó cursor cũ hơn mốc dọn sẽ trả 410). Sẽ làm cùng retention ở 12.05.
    - Redirect 302 tới CDN (16.03).
    - Đọc file streaming thay vì nạp cả file vào bộ nhớ: ảnh ≤ 5 MiB nên chưa cần; cần khi có audio/theme lớn.

## Tài liệu liên quan

- [Cloud Core API plan](../PLAN.md)
- [Cloud Sync contract](../../../contracts/plans/04-cloud-sync.md)
- [Publishing plan](./03-publishing.md)
- [Entitlements](./06-entitlements.md)
