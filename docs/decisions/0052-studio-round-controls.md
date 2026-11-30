# 0052 — Kiểm vị trí vòng trong Engine worker

## Bối cảnh

Thao tác có thể đến sau khi một vòng đã chuyển phase hoặc phiên đã chuẩn bị vòng khác.

## Quyết định

Engine worker cung cấp trạng thái và các thao tác khả dụng qua native IPC. Lệnh mang ID phiên, revision phiên và sequence vòng; worker kiểm cả ba trong cùng lượt xử lý lệnh. Nếu vẫn khớp, lệnh dùng chung đường thực thi và receipt với Game Command. Panel cập nhật trạng thái định kỳ khi cửa sổ hiển thị. Native runtime giới hạn thao tác đồng thời giữa panel và kịch bản Simulator.

## Hệ quả

Lặp yêu cầu với vị trí cũ không tác động đến vòng hiện tại, kể cả khi phase trùng. Sau restart, panel dùng cờ phục hồi của Engine để hiển thị các thao tác khả dụng. Hành vi đồng hồ, chấm điểm và settlement tiếp tục do Engine quyết định.

## Tài liệu liên quan

- [08.03b — Điều khiển vòng từ Studio](../../apps/studio/plans/03b-round-controls.md)
- [05.03 — Command API](../../crates/local-api/plans/03-command-api.md)
- [03.02 — Round state](../../crates/game-engine/plans/02-round-state.md)
