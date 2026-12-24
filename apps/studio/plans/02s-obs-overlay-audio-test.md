# 08.02s — Mẫu hình và âm thử trong OBS

- [x] Studio sao chép URL trang kiểm thử cho một Browser Source tạm trong scene thử.
- [x] Trang hiển thị khung 9:16 và phát một âm ngắn khi mở. Người dùng có thể phát lại qua Interact.
- [x] Kiểm bundle production qua Browser Source và mixer OBS khi Engine chưa có phiên chơi.

Trang kiểm thử dùng asset route loopback và tự phát đoạn PCM 0,8 giây. Đặt Browser Source ở 1080 × 1920 và bật `Control audio via OBS` để quan sát bốn góc vàng, dải màu và tín hiệu mixer; thiếu góc nào là khung hình đang bị cắt phía đó. Nếu trình duyệt chặn autoplay, mở `Interact` và bấm **Phát lại âm thử**.

Đã kiểm trên Windows với OBS 31.1.2 portable, bundle production và scene tạm. Test chụp ảnh nguồn ở kích thước gốc, đo peak trên mixer, chờ tín hiệu về im lặng rồi xác nhận Engine chưa có phiên. Tiêu chí xác nhận preflight cho nguồn của người dùng thuộc phần kiểm riêng.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [08.02q — Thiết lập OBS Browser Source](./02q-obs-browser-source-setup.md)
- [07.05 — Overlay audio](../../overlay/plans/05-audio-effects.md)
- [15.02b — Nghiệm thu audio trên mixer OBS](../../../tests/plans/03-obs-browser-source.md)
- [ADR 0046 — Trang kiểm thử OBS độc lập với phiên](../../../docs/decisions/0046-studio-obs-diagnostics-page.md)
