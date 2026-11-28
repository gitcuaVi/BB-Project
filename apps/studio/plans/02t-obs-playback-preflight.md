# 08.02t — Xác nhận hình và âm OBS trong preflight

- [x] Cho phép xác nhận và bỏ xác nhận sau khi người vận hành kiểm hình và mixer OBS.
- [x] Gắn xác nhận với nhóm kết nối Browser Source hiện tại và hủy hiệu lực sau khi ngắt hoàn toàn hoặc restart.
- [x] Kiểm báo cáo preflight, thao tác lặp và kết nối lại.

Studio chỉ chấp nhận xác nhận khi Browser Source của phiên chạy hiện tại đã bắt tay. Kiểm đo tự động qua OBS WebSocket thuộc tích hợp OBS.

Sau khi kiểm trên OBS, bấm **Xác nhận đã kiểm hình và âm** trong Studio. Mục OBS và phát âm thanh trong hộp thoại preflight báo **Đạt** trong thời gian nguồn duy trì kết nối. Bấm **Bỏ xác nhận hình và âm** để đưa mục này về cảnh báo. Sau reconnect, Studio yêu cầu xác nhận mới.

## Tài liệu liên quan

- [08.02 — Onboarding và preflight](./02-onboarding.md)
- [08.02r — Kiểm kết nối OBS Browser Source](./02r-obs-browser-source-connection.md)
- [08.02s — Mẫu hình và âm thử](./02s-obs-overlay-audio-test.md)
- [ADR 0047 — Xác nhận playback theo đợt kết nối OBS](../../../docs/decisions/0047-studio-obs-playback-confirmation.md)
