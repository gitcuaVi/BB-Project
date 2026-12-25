# 00.03 — Game Snapshot và Overlay Delta

## Phạm vi

Hợp đồng đồng bộ trạng thái giữa Game Engine, Control UI và OBS Overlay.

## Công việc

- [x] Định nghĩa snapshot đầy đủ của session/round/timer/result/leaderboard.
- [x] Định nghĩa delta cho timer, comment, score, effect và voice state.
- [x] Thêm `sequence_number` và `snapshot_version`.
- [x] Quy định client yêu cầu snapshot lại khi mất sequence.
- [x] Tạo fixture reconnect giữa các state.

## Nghiệm thu

- Overlay dựng đúng state chỉ từ một snapshot.
- Delta gửi lặp không làm nhân đôi comment/effect.

Ở cấp contract: snapshot chứa đủ state để render mọi round state (fixture cho từng state), và kịch bản `duplicate-delta-ignored` chứng minh quy tắc sequence bỏ qua delta lặp. Overlay nghiệm thu hành vi render tại [07.02](../../apps/overlay/plans/02-state-sync.md) bằng cùng scenario fixtures.

## Kết quả

- Schema: [game-snapshot.v1](../json-schema/game-snapshot.v1.schema.json), [overlay-delta.v1](../json-schema/overlay-delta.v1.schema.json), [state-sync-client-message.v1](../json-schema/state-sync-client-message.v1.schema.json), entity dùng chung [game-view.v1](../json-schema/shared/game-view.v1.schema.json).
- Fixtures: `game-snapshot` 14 valid / 18 invalid, `overlay-delta` 11 valid / 7 invalid, `state-sync-client-message` 4 valid / 4 invalid; 4 scenario trong `fixtures/scenarios/state-sync/`.
- Quy tắc đồng bộ và bất biến: [contracts README](../README.md#gamesnapshot-overlaydelta-và-statesyncclientmessage-v1).
- Quyết định:
  - Thêm `stream_id` để phát hiện runtime restart (sequence bắt đầu lại).
  - Delta thay entity nguyên khối thay vì JSON patch, để client không phải merge.
  - Schema chặn lộ đáp án (result chỉ ở announcing/showing_result, comment đúng có thể masked).
  - Chuyển `platform`, `connector_health`, `display_name`, `https_url` vào `game-vocabulary.v1`; PlatformEvent tham chiếu lại, không đổi ngữ nghĩa.
  - Chữ người xem thấy có giới hạn độ dài không nhỏ hơn nguồn của nó, vì Overlay bỏ cả message sai schema. `display_pattern` được nới từ 64 lên 100 ký tự cho bằng `game-pack-content`, tên bộ câu hỏi từ 120 lên 200 cho bằng `content-package-manifest` (Engine cũng theo mức này; trước đó bộ có tên 121–200 ký tự cài được nhưng không chọn chơi được); [game-view.contract.test.ts](../tests/game-view.contract.test.ts) giữ quy tắc này.
  - Voice playback acknowledgement từ Overlay chưa có trong contract; sẽ thêm ở Voice Runtime/Overlay audio (10, 07.05).

## Tài liệu liên quan

- [Contracts plan](../PLAN.md)
- [Overlay state sync](../../apps/overlay/plans/02-state-sync.md)
- [Local API plan](../../crates/local-api/PLAN.md)
