# 0050 — Studio chạy vòng Simulator qua Engine worker

## Bối cảnh

Cửa sổ Studio cần kiểm được vòng chơi với gói đã cài và dữ liệu giả lập trong hồ sơ thử.

## Quyết định

Native runtime điều phối ba command chuẩn bị, bắt đầu và đóng vòng. Runtime chờ worker báo cửa sổ nhận câu trả lời mở rồi gửi event Simulator qua cùng ingress với CLI. Worker kiểm phiên và vòng trước khi nhận event. Kịch bản gửi lại event với cùng ID để kiểm dedup. Kết quả trả qua IPC lấy từ vòng đã chấm của Engine.

## Hệ quả

Cửa sổ chính nhận số liệu tổng hợp và chỉ chạy được trong hồ sơ Simulator. Runtime giới hạn một kịch bản đang chạy và đặt thời gian chờ cho các bước đợi state. Nếu một vòng bị gián đoạn, người vận hành có thể kết thúc phiên thử bằng điều khiển phiên hiện có.

## Tài liệu liên quan

- [08.02x — Chạy vòng thử từ cửa sổ Simulator](../../apps/studio/plans/02x-simulator-round-scenario.md)
- [ADR 0049 — Điều khiển phiên Simulator](./0049-studio-simulator-session-control.md)
- [05.03 — Command API](../../crates/local-api/plans/03-command-api.md)
