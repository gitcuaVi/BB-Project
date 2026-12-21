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

- [x] Giảm nhạc (`Ducker::duck`); [ ] chưa được gọi khi voice bắt đầu, xem [11.05](./plans/05-studio-wiring.md).
- [x] Khôi phục volume (`Ducker::restore`); [ ] chưa được gọi khi voice done/timeout, xem 11.05.
- [x] Idempotent restore khi crash qua journal (test kill giữa chừng).

### 11.04 — Diagnostics

- [ ] Detect Browser Source offline/reload.
  - [x] Studio kiểm kết nối hiện tại của Browser Source qua nút chẩn đoán. [08.02r](../../apps/studio/plans/02r-obs-browser-source-connection.md)
- [x] Test pattern và test tone. [08.02s](../../apps/studio/plans/02s-obs-overlay-audio-test.md)
- [x] Studio preflight hiển thị xác nhận playback của người vận hành. [08.02t](../../apps/studio/plans/02t-obs-playback-preflight.md)

## Trạng thái (2026-12-21)

11.02 và lõi 11.03 hoàn tất trong crate `live-quiz-obs-integration`, kiểm bằng OBS giả lập giao thức (3 test đơn vị, 8 test client, 10 test ducking). Quyết định ở [ADR 0058](../../docs/decisions/0058-obs-websocket-and-ducking.md). Chưa nối vào Studio (secret, màn kết nối, gọi theo vòng đời voice) và chưa thử với OBS thật: [11.05](./plans/05-studio-wiring.md).

## Nghiệm thu

- Không tự start/stop stream nếu người dùng chưa xác nhận.
- Crash giữa ducking không để nhạc bị giảm vĩnh viễn.

## Tài liệu liên quan

- [11.05 — Nối vào Studio](./plans/05-studio-wiring.md)
- [ADR 0058](../../docs/decisions/0058-obs-websocket-and-ducking.md)
- [Studio plan](../../apps/studio/PLAN.md)
- [Overlay plan](../../apps/overlay/PLAN.md)
- [Voice Runtime plan](../voice-runtime/PLAN.md)
- [Troubleshooting map](../../docs/operations/TROUBLESHOOTING_MAP.md)
