# 0046 — Studio thử hình và âm trên một Browser Source tạm

## Bối cảnh

Người vận hành cần nhìn thấy khung hình và tín hiệu mixer trước khi chạy phiên live.

## Quyết định

Bundle Overlay có entry riêng `obs-diagnostics.html` với mẫu dải màu và âm PCM 0,8 giây được tạo trong trình duyệt. Host Windows sao chép URL loopback của entry này. Người vận hành mở URL bằng Browser Source tạm trong scene thử, rồi kiểm hình và mixer. Trang phát một lần lúc mở và hỗ trợ phát lại qua `Interact`.

## Hệ quả

Luồng thử dùng asset route và bộ phát audio của trình duyệt. Kết quả kỹ thuật có thể đo trên mixer OBS với Engine ở trạng thái chưa có phiên. Người vận hành kiểm riêng đường audio của scene live và xác nhận trong preflight.

## Tài liệu liên quan

- [08.02s — Mẫu hình và âm thử trong OBS](../../apps/studio/plans/02s-obs-overlay-audio-test.md)
- [15.02b — Nghiệm thu audio qua OBS Browser Source](../../tests/plans/03-obs-browser-source.md)
- [ADR 0044 — URL Browser Source theo lượt chạy](./0044-studio-obs-browser-source-url.md)
