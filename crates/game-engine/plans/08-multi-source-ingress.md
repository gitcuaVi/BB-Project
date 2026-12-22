# 03.08 — Ingress nhiều nguồn cho một phiên

## Trạng thái

Hoàn tất phần Engine và Local API (2026-12-21). Phần Studio cho nhiều nền tảng (danh sách nguồn, cờ sẵn sàng theo nền tảng) thuộc 08.05, làm khi có connector thứ hai.

## Mục tiêu

Một session nhận event từ nhiều nền tảng cùng lúc (YouTube, Facebook, TikTok) mà vẫn có một vòng, một người thắng và thứ tự theo thời điểm Engine nhận ([ADR 0055](../../../docs/decisions/0055-multi-platform-sessions.md)).

## Đã làm

- [x] `Worker` giữ danh sách nguồn thay cho một nguồn. Mỗi nguồn có `EventIngestion` riêng, nên queue, quarantine và metrics riêng; một nền tảng burst không làm rơi event của nền tảng khác.
- [x] Quy tắc nguồn: **một phòng cho mỗi nền tảng trong mỗi phiên**. Nền tảng chưa có nguồn thì tạo nguồn mới; phòng khác trên cùng nền tảng trả `source_conflict`. Phiên mới bắt đầu với danh sách trống.
- [x] Thứ tự người nhanh nhất theo thứ tự Engine nhận, qua mọi nền tảng, bất kể độ trễ chat của từng nền tảng.
- [x] Người chơi tách theo nền tảng: cùng `user_id` trên hai nền tảng là hai người; cùng `event_id` trên hai nền tảng là hai event; lặp lại trên cùng nền tảng là `duplicate_event`.
- [x] Phiên một nguồn (Simulator, YouTube) giữ nguyên hành vi, kể cả `source_conflict` cho phòng thứ hai.

## Khác với bản kế hoạch ban đầu

- **Không cần "drain nhiều queue theo `local_received_at`".** Worker xử lý mỗi event ngay khi nhận và drain queue của nguồn đó đến hết trước event kế tiếp, nên thứ tự xử lý đã là thứ tự nhận. Không có chỗ nào hai queue đang chờ cùng lúc.
- **Không cần đăng ký nguồn trước và không cần giới hạn số nguồn.** Ingress đã gắn cứng một nền tảng cho mỗi caller và Studio là caller duy nhất; đăng ký thêm không chặn được thêm gì. Quy tắc một nguồn mỗi nền tảng tự giới hạn số nguồn bằng số nền tảng.
- **Health và metrics theo nguồn trên state stream chưa làm.** Việc này đổi contract `state stream` (schema, fixture, generated types, contract tests). Studio hiện đã có trạng thái riêng của từng reader (09.05). Đưa lên state stream thuộc 08.05.
- **Recovery:** danh sách nguồn là trạng thái tạm của worker, không persist. Sau khi khởi động lại, nguồn được gắn lại khi event đầu tiên tới; dedup bền của Engine loại event đã nhận. Không đổi snapshot hay replay.

## Kiểm thử

Test tích hợp `crates/local-api/tests/multi_source.rs` chạy Engine và SQLite thật:

- Ba nền tảng trong một vòng: YouTube đến trước, TikTok đến sau 400 ms, Simulator trả lời sai. Người thắng là người của YouTube; cả hai người trả lời đúng được tính riêng với cùng `user_id`; cùng `event_id` trên hai nền tảng được nhận; gửi lại trên TikTok là trùng.
- Phòng thứ hai trên cùng nền tảng bị từ chối (`source_conflict`) với cả YouTube và TikTok; các phòng gốc vẫn chạy sau đó.
- 300 event liên tiếp của TikTok không chặn YouTube.
- Bộ test cũ của Local API (`events`, `commands`, `state_sync`) và Studio runtime không đổi và vẫn đạt.

## Chưa làm

- Gắn connector thứ hai: Facebook (17) và TikTok (14) đang chờ quyền truy cập chính thức.
- 08.05 Studio, **phần còn lại**: danh sách nguồn mỗi phiên và health từng nguồn trên state stream (đổi contract: schema, fixture, generated types, contract tests) và panel nguồn trong cửa sổ Studio. Làm khi có connector thứ hai để có dữ liệu thật; hiện chỉ YouTube có connector ([ADR 0057](../../../docs/decisions/0057-native-platform-ingress.md)).

## 08.05 đã làm (2026-12-22)

- [x] Cờ "connector sẵn sàng" theo từng nền tảng: `PlatformReadiness` (`apps/studio/runtime/src/platform_readiness.rs`) thay cho cờ chung. `StudioRuntime::set_platform_ready(platform, bool)` thay `set_connector_ready`.
- [x] Preflight đạt phần connector khi **ít nhất một** nền tảng sẵn sàng; một nền tảng đang kết nối hoặc vừa mất không chặn hay kéo theo nền tảng khác.
- [x] Hộp thoại "Kiểm tra trước buổi live" liệt kê từng nền tảng (hiện chỉ YouTube). Nền tảng chưa có connector không được liệt kê nên không bị báo nhầm là "thiếu".
- [x] Test: `platform_readiness` (4 unit test) và `the_connector_check_follows_whether_any_platform_is_ready` (Engine thật).
- Safe area hợp nhất cho Overlay khi live nhiều nền tảng.

## Tài liệu liên quan

- [ADR 0055](../../../docs/decisions/0055-multi-platform-sessions.md)
- [ADR 0015](../../../docs/decisions/0015-bounded-event-ingestion.md)
- [Game Engine plan](../PLAN.md)
