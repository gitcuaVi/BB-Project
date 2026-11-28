# 0044 — Studio cấp URL OBS Browser Source theo lượt chạy

## Bối cảnh

Người vận hành nhập URL của ứng dụng vào OBS. URL cần client ID cho voice ACK và token giới hạn quyền overlay. Cổng và credential Local API có thể thay đổi mỗi lượt chạy.

## Quyết định

Studio runtime cấp URL loopback cho `obs-main` khi bấm sao chép lần đầu và giữ URL trong bộ nhớ đến khi dừng runtime. Host Windows dùng `clipboard-win` để gọi clipboard qua API Rust an toàn. Host ghi dấu loại khỏi lịch sử và đồng bộ clipboard của Windows trước khi ghi URL. IPC chỉ trả kết quả thao tác.

## Hệ quả

Sao chép lại không làm gián đoạn Browser Source đã kết nối trong cùng lượt chạy. Sau khi khởi động lại Studio, người vận hành cập nhật URL trong OBS. Thiết lập nguồn và audio do người vận hành thực hiện trong OBS.

## Tài liệu liên quan

- [08.02q — Thiết lập OBS Browser Source](../../apps/studio/plans/02q-obs-browser-source-setup.md)
- [ADR 0022 — Local session auth](./0022-local-session-auth.md)
- [Định dạng clipboard Windows](https://learn.microsoft.com/en-gb/windows/win32/dataxchg/clipboard-formats)
