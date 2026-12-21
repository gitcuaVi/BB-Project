# 11.05 — Nối OBS Integration vào Studio

Trạng thái: chưa bắt đầu. Crate đã sẵn sàng ([ADR 0058](../../../docs/decisions/0058-obs-websocket-and-ducking.md)); còn phần Studio sở hữu.

## Phạm vi

- [ ] `SecretKind::ObsWebSocketPassword` (write-only, chỉ native đọc).
- [ ] Lệnh Studio: kết nối/ngắt OBS (cổng, mật khẩu), trạng thái và phiên bản; không có lệnh nào khởi động stream.
- [ ] Cấu hình tên input nhạc nền và mức giảm (dB) trong public settings.
- [ ] Gọi `Ducker::duck` khi voice job bắt đầu phát và `restore` khi job hoàn tất, hết hạn, bị hủy hoặc mute khẩn cấp. Cần một điểm quan sát vòng đời voice job từ Local API worker.
- [ ] Gọi `restore` khi Studio khởi động và khi thoát, đọc journal trong thư mục dữ liệu.
- [ ] Preflight: trạng thái kết nối OBS là cảnh báo, không chặn bắt đầu phiên.

## Nghiệm thu

- Kill Studio khi đang giảm nhạc: lần mở sau nhạc về mức gốc.
- OBS tắt giữa chừng: vòng chơi và voice vẫn chạy; nhạc được khôi phục khi kết nối lại.
- Không có đường nào gọi start/stop stream.
- Thử với OBS thật (WebSocket server bật, có mật khẩu).

## Tài liệu liên quan

- [Module OBS Integration](../PLAN.md)
- [ADR 0058](../../../docs/decisions/0058-obs-websocket-and-ducking.md)
- [Studio plan](../../../apps/studio/PLAN.md)
- [Voice Runtime plan](../../voice-runtime/PLAN.md)
