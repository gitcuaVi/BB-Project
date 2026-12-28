# Module plan: OBS Integration

## Mục tiêu

Thiết lập Browser Source, kiểm tra OBS, điều khiển scene/audio có sự đồng ý và giữ overlay ổn định.

## Work packages

### 11.01 — Browser Source setup

- [x] Sinh local overlay URL/token với client ID dùng cho voice ACK. [Studio 08.02q](../../apps/studio/plans/02q-obs-browser-source-setup.md)
- [x] Hướng dẫn thiết lập Browser Source 1080 × 1920 trong Studio.
- [ ] Bật control audio via OBS.

### 11.02 — OBS WebSocket client

- [x] Pair/authenticate (mật khẩu challenge-response, chỉ loopback).
- [x] Health (version) và current scene.
- [x] Source visibility và scene switch commands. Không có lệnh start/stop stream hay recording.

### 11.03 — Audio ducking

- [x] Giảm nhạc khi kết quả vòng được công bố (Studio bám tín hiệu `announcing`, [11.05](./plans/05-studio-wiring.md)).
- [x] Khôi phục volume khi voice xong, lỗi, quá hạn, hủy, mute hoặc đóng phiên (cùng tín hiệu).
- [x] Idempotent restore khi crash qua journal (test kill giữa chừng).

### 11.04 — Diagnostics

- [x] Detect Browser Source offline/reload (2026-12-22).
  - [x] Studio kiểm kết nối hiện tại của Browser Source qua nút chẩn đoán. [08.02r](../../apps/studio/plans/02r-obs-browser-source-connection.md)
  - [x] Theo dõi liên tục: `OverlayConnectionMonitor::report()` (Local API) ghi số lần Browser Source bắt đầu kết nối và thời điểm mất kết nối theo monotonic clock. `StudioRuntime::browser_source_health()` phân biệt chưa có URL, OBS chưa từng mở, đang kết nối và **mất kết nối** (kèm thời gian), và đếm số lần tải lại hoặc nối lại. Cửa sổ Studio đọc mỗi 2 giây (lệnh chỉ đọc `obs_browser_source_health`) và cảnh báo ngay dưới nút "Kiểm tra kết nối". Đóng một trong hai socket của cùng Browser Source không bị tính là mất kết nối.
  - Giới hạn: một lần tải lại rất nhanh (đóng rồi mở trong cùng khoảng giữa hai lần đọc) chỉ hiện qua bộ đếm "tải lại", không hiện cảnh báo mất kết nối.
- [x] Test pattern và test tone. [08.02s](../../apps/studio/plans/02s-obs-overlay-audio-test.md)
- [x] Studio preflight hiển thị xác nhận playback của người vận hành. [08.02t](../../apps/studio/plans/02t-obs-playback-preflight.md)

## Trạng thái (2026-12-21)

11.02 và lõi 11.03 hoàn tất trong crate `live-quiz-obs-integration`, kiểm bằng OBS giả lập giao thức (3 test đơn vị, 8 test client, 10 test ducking). Quyết định ở [ADR 0058](../../docs/decisions/0058-obs-websocket-and-ducking.md). 11.05 đã nối vào Studio: mật khẩu trong Credential Manager, panel kết nối, ducking theo tín hiệu công bố, sửa âm lượng sau crash khi khởi động và khi thoát ([11.05](./plans/05-studio-wiring.md)). Studio tự nối lại khi OBS mất kết nối. Từ 2026-12-28 `ObsLink` đã chạy đạt với OBS 31.1.2 thật bằng test tự động.

## Nghiệm thu

- Không tự start/stop stream nếu người dùng chưa xác nhận.
- Crash giữa ducking không để nhạc bị giảm vĩnh viễn.
- Thử từ cửa sổ Studio với OBS thật, có người nghe (còn mở, xem 11.05).

## Tài liệu liên quan

- [11.05 — Nối vào Studio](./plans/05-studio-wiring.md)
- [ADR 0058](../../docs/decisions/0058-obs-websocket-and-ducking.md)
- [Studio plan](../../apps/studio/PLAN.md)
- [Overlay plan](../../apps/overlay/PLAN.md)
- [Voice Runtime plan](../voice-runtime/PLAN.md)
- [Troubleshooting map](../../docs/operations/TROUBLESHOOTING_MAP.md)
