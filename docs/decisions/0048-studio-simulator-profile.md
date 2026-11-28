# 0048 — Studio dành một hồ sơ dữ liệu riêng cho Simulator

## Bối cảnh

Studio cần chạy thử với PlatformEvent giả khi chưa có livestream. Phiên thử cần thao tác như phiên thật qua Engine và có vòng đời lưu trữ riêng.

## Quyết định

Tham số `--simulator` chọn thư mục con `simulator` cho SQLite, package cache, discovery và nhật ký của Studio. Runtime cấp bộ credential Local API theo lượt chạy. Chế độ thử có một nguồn Simulator trong preflight, đồng thời kiểm gói đã chọn. Endpoint event yêu cầu control credential và Engine worker chỉ nhận PlatformEvent có `platform=simulator` trong chế độ này.

## Hệ quả

Phiên thử có thể phục hồi từ SQLite của hồ sơ thử. Mỗi chế độ giữ lựa chọn gói riêng. Tiêu đề và preflight hiển thị nguồn thử để người vận hành nhận biết. Kết nối nền tảng live sử dụng connector theo kế hoạch riêng.

## Tài liệu liên quan

- [08.02u — Runtime Simulator](../../apps/studio/plans/02u-isolated-simulator-mode.md)
- [ADR 0025 — Simulator event ingress](./0025-simulator-event-ingress.md)
- [YouTube Connector](../../crates/connector-youtube/PLAN.md)
