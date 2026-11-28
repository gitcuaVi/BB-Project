# Module plan: OBS Integration

## Mục tiêu

Thiết lập Browser Source, kiểm tra OBS, điều khiển scene/audio có sự đồng ý và giữ overlay ổn định.

## Work packages

### 11.01 — Browser Source setup

- [x] Sinh local overlay URL/token với client ID dùng cho voice ACK. [Studio 08.02q](../../apps/studio/plans/02q-obs-browser-source-setup.md)
- [x] Hướng dẫn thiết lập Browser Source 1080 × 1920 trong Studio.
- [ ] Bật control audio via OBS.

### 11.02 — OBS WebSocket client

- [ ] Pair/authenticate.
- [ ] Health và current scene.
- [ ] Source visibility và scene switch commands.

### 11.03 — Audio ducking

- [ ] Giảm nhạc khi voice bắt đầu.
- [ ] Khôi phục volume khi voice done/timeout.
- [ ] Idempotent restore khi crash.

### 11.04 — Diagnostics

- [ ] Detect Browser Source offline/reload.
  - [x] Studio kiểm kết nối hiện tại của Browser Source qua nút chẩn đoán. [08.02r](../../apps/studio/plans/02r-obs-browser-source-connection.md)
- [x] Test pattern và test tone. [08.02s](../../apps/studio/plans/02s-obs-overlay-audio-test.md)
- [x] Studio preflight hiển thị xác nhận playback của người vận hành. [08.02t](../../apps/studio/plans/02t-obs-playback-preflight.md)

## Nghiệm thu

- Không tự start/stop stream nếu người dùng chưa xác nhận.
- Crash giữa ducking không để nhạc bị giảm vĩnh viễn.

## Tài liệu liên quan

- [Studio plan](../../apps/studio/PLAN.md)
- [Overlay plan](../../apps/overlay/PLAN.md)
- [Voice Runtime plan](../voice-runtime/PLAN.md)
- [Troubleshooting map](../../docs/operations/TROUBLESHOOTING_MAP.md)
