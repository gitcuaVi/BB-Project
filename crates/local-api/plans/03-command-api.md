# 05.03 — Command API

## Phạm vi

`POST /control/commands` nhận [game-command v1](../../../contracts/json-schema/game-command.v1.schema.json) và trả [game-command-result v1](../../../contracts/json-schema/game-command-result.v1.schema.json). Command được thực thi qua Game Engine thật.

Gói này không gồm:

- WebSocket/delta (05.04).
- Ingestion từ connector/simulator vào worker (06/09).
- Studio UI (08).
- Voice Runtime (10).

## Công việc

- [x] Start/stop session: `start_session`, `pause_session`, `resume_session`, `complete_session`, `abort_session`.
- [x] Prepare/start/close/skip round, kèm `expected_state` và kiểm `round_id`.
- [x] Cancel voice (10.04b/03.06): Engine `RoundCommand::CancelVoice` chuyển announcing → showing_result, receipt ghi nguyên tử cùng voice status/checkpoint. Retry sau restart trả duplicate, kể cả không provider; không ảnh hưởng vòng kế tiếp. Xem [ADR 0027](../../../docs/decisions/0027-durable-voice-cancel-command.md).
- [x] Replay voice (03.07): showing_result → announcing, job ID bằng command ID và deadline mới; giữ result/score. Cần provider cho command mới (`voice_unavailable` nếu thiếu); receipt sau restart vẫn trả duplicate khi không provider và không tự enqueue audio. ACK/cancel chỉ ảnh hưởng current job. Xem [ADR 0028](../../../docs/decisions/0028-durable-voice-replay.md).
- [x] Mapping domain error sang stable error code của contract, category suy ra từ code.

## Hành vi

### Auth và transport

| Điều kiện | HTTP |
|---|---|
| Chưa cấu hình `CommandApi` | 503 |
| `start_session` mới khi ứng dụng bật preflight và chưa sẵn sàng | 503 |
| Token sai | 401 |
| Không phải role control | 403 |
| Không phải `application/json` | 415 |
| Body > 16 KiB | 413 |
| Không đọc được JSON hoặc `command_id` | 400 |

Mọi business outcome trả HTTP 200 với `GameCommandResult`, gồm `invalid_command`, `unsupported_schema_version` và các rejection của Engine.

### Parse

Parse đúng các ràng buộc if/then của schema:

- `start_session` không có `session_id`/`expected_state`; các command khác bắt buộc `session_id`.
- Mỗi loại command có payload riêng (`deny_unknown_fields`). Field tồn tại với giá trị `null` bị từ chối.
- `actor.role` chỉ nhận `control`; `issued_at` phải là UTC `Z`. `issued_at` và `actor` chỉ dùng cho audit, không nằm trong fingerprint.

### Worker

- `CommandRuntime::spawn` chuyển `SessionEngine` sang một thread riêng. Đây là owner duy nhất, đảm bảo blocking SQLite không chạy trên async executor.
- Command đi qua `sync_channel` bounded (mặc định 64 command). Queue đầy trả 503.
- HTTP chờ tối đa 5 giây, quá hạn trả `command_timeout`. Retry cùng `command_id` nhận `duplicate`, vì kết quả đã nằm trong cache/journal.
- Worker poll `poll_round` mỗi 50 ms (tối đa 8 transition mỗi lần), dùng `RuntimeClock` inject: monotonic cho timer, UTC cho `processed_at`. Clock epoch sinh ngẫu nhiên mỗi lần spawn.
- Vòng cần recovery thì không poll. Lỗi poll hoặc `internal_error` được ghi vào `EngineHandle::last_runtime_error()`, không bị nuốt.

### Idempotency

- Cache kết quả gồm tối đa 4096 entry, evict FIFO, giữ cả accepted lẫn rejected theo `command_id`:
  - Cùng nội dung → `duplicate` + `original_outcome`, với `processed_at` gốc.
  - Khác nội dung → `command_id_conflict`.
- Không cache `internal_error`, `command_timeout`, lỗi validation và chính `command_id_conflict`, để retry được xử lý lại.
- Command đã commit nhưng không còn trong cache (ví dụ sau restart) được Engine replay từ journal. Session command giữ `occurred_at` gốc. Round command dùng thời điểm tra cứu, vì `RoundEvent` không lưu UTC (ADR 0023).
- Khi ứng dụng bật preflight, worker kiểm cờ sau khi đọc cache và receipt. HTTP 503 do preflight chưa nhận command để thực thi. Cùng ID có thể gửi lại khi sẵn sàng. [08.02b](../../../apps/studio/plans/02b-start-session-preflight.md)
- `expected_state`:
  - Local API pre-check cả cặp session/round khi command chưa có receipt.
  - Engine nhận nửa liên quan (session_state hoặc round_state) để fingerprint vào journal.
  - Retry của command đã commit bỏ qua pre-check, Engine trả receipt gốc.

### Error mapping

- `actual_state` chỉ có với `invalid_transition` và `expected_state_mismatch`. Không có session nào → `session_not_found`.
- Store được phân loại qua `StoreFailure` do embedding app truyền vào (SQLite: `GamePackUnavailable` → `ContentUnavailable`). Ngữ cảnh command quyết định code:

  | Command | Code |
  |---|---|
  | `start_session` | `game_pack_unavailable` |
  | `prepare_round` có `question_id` | `question_not_found` |
  | `prepare_round` không có `question_id` | `no_remaining_questions` |

## Validation

8 test mới:

- 5 unit test:
  - Toàn bộ 12 fixture command valid parse được; 13 invalid trả đúng code (hoặc 400 khi thiếu `command_id`).
  - Optional field `null`, offset UTC, body không phải object.
  - Result serialize đúng 3 fixture (accepted prepare, expected-state mismatch, duplicate of rejected).
  - Bảng code → category.
  - Format UTC: epoch, ngày nhuận, fixture, năm 9999.
- 3 HTTP test với Engine + SQLite thật và clock điều khiển tay:
  - Session/round lifecycle đầy đủ: countdown → accepting qua poll → close → voice timeout → complete. Kèm duplicate accepted/rejected, conflict, `session_already_active`, `question_not_found`, `invalid_transition` + `actual_state`, `expected_state_mismatch`, `round_mismatch`, `session_not_found`, `voice_unavailable`.
  - 401/403/415/413/400, `unsupported_schema_version`, actor overlay, `game_pack_unavailable`, skip → idle, `no_remaining_questions`.
  - Fail closed 503.

Kết quả: Local API 45 test, Rust workspace 360 test đạt; fmt/Clippy `-D warnings` sạch.

### Dependency

- Thêm `live-quiz-game-engine`, đúng chiều dependency (Local API gọi application command của Engine).
- Dev-dependency `live-quiz-persistence-sqlite`/`rusqlite` chỉ dùng cho integration test.

Xem [ADR 0023](../../../docs/decisions/0023-command-api-worker.md).

## Tài liệu liên quan

- [Local API plan](../PLAN.md)
- [Local auth 05.02](./02-local-auth.md)
- [Game Command contract 00.02](../../../contracts/plans/02-game-command.md)
- [Engine command idempotency 03.04](../../game-engine/plans/04-command-idempotency.md)
