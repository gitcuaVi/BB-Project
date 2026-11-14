# Contracts

Nguồn thật cho dữ liệu trao đổi giữa Rust, TypeScript và PHP. Schema là nguồn thật; generated types không sửa tay.

## Cấu trúc

```text
contracts/
├── json-schema/<name>.v<major>.schema.json   # JSON Schema draft 2020-12
├── fixtures/<name>/valid/*.json              # message phải được chấp nhận
├── fixtures/<name>/invalid/*.json            # message phải bị từ chối
├── fixtures/scenarios/<flow>/*.json          # chuỗi message + hành động kỳ vọng (conformance)
└── tests/                                    # contract tests (Node, TypeScript)
```

Mỗi fixture có wrapper dùng chung cho mọi ngôn ngữ:

```json
{
  "fixture_version": 1,
  "description": "Ý nghĩa của fixture",
  "expected_valid": true,
  "message": { "schema_version": 1, "...": "..." }
}
```

Fixture `invalid` chỉ nên sai đúng một điểm so với một message hợp lệ để lỗi bị cô lập.

## Chạy kiểm thử

```powershell
cd contracts
npm ci
npm run check   # tsc --noEmit + node --test
```

Test tự phát hiện mọi schema trong `json-schema/` và chạy toàn bộ fixture tương ứng, nên thêm schema mới chỉ cần thêm schema + fixture.

## PlatformEvent v1

Schema: [platform-event.v1.schema.json](./json-schema/platform-event.v1.schema.json).

| Field | Bắt buộc | Ghi chú |
|---|---|---|
| `schema_version` | Có | Luôn là `1` |
| `event_id` | Có | Opaque, 1–256 ký tự; `(platform, event_id)` là khóa dedup |
| `platform` | Có | `youtube`, `tiktok`, `simulator` |
| `room_id` | Có | Opaque, 1–256 ký tự |
| `event_type` | Có | `comment`, `gift`, `like_batch`, `follow`, `share`, `join`, `subscription`, `connector_status` |
| `user` | Trừ `connector_status` | `platform_user_id` là định danh; `display_name` (≤128) chỉ để hiển thị |
| `content` | Có | Payload theo `event_type` |
| `occurred_at` | Có | UTC (`Z`) lúc connector nhận; chỉ audit |
| `platform_created_at` | Không | UTC do nền tảng cấp; chỉ audit |
| `local_received_at_monotonic_ms` | Có | Monotonic ms; nguồn duy nhất cho cửa sổ đáp án và người nhanh nhất |
| `extensions` | Không | Field riêng connector (≤32 key); Game Engine không dùng để chấm |

Giới hạn: comment text 1–500 ký tự (đếm theo code point), URL avatar chỉ `https://` và ≤2048 ký tự, `error_code` dạng `snake_case`.

Quyết định thiết kế:

- Top-level `additionalProperties: false`. Field mới của connector đi vào `extensions`; field mới của contract đi qua thay đổi schema có review.
- Connector **không** trim/chuẩn hóa comment text; chuẩn hóa đáp án thuộc `crates/domain`.
- Event type lạ bị từ chối tại boundary thay vì đi vào Game Engine.

## Schema dùng chung

`json-schema/shared/` chứa định nghĩa không phải message top-level (không có fixture riêng), được `$ref` bằng `$id` dạng `urn:live-quiz-studio:contracts:shared:...`. Validator mọi ngôn ngữ phải nạp các file này trước khi compile schema message.

- [game-vocabulary.v1](./json-schema/shared/game-vocabulary.v1.schema.json): `opaque_id`, `utc_timestamp`, `semantic_version`, `platform`, `connector_health`, `https_url`, `display_name`, `session_state`, `round_state`, `game_state`.
- [game-view.v1](./json-schema/shared/game-view.v1.schema.json): entity hiển thị (session, round, question, timer, result, leaderboard, comment, voice, connector, effect) dùng chung cho snapshot và delta.

## GameCommand v1 và GameCommandResult v1

Schema: [game-command.v1](./json-schema/game-command.v1.schema.json), [game-command-result.v1](./json-schema/game-command-result.v1.schema.json).

- `command_id` do client sinh; retry phải dùng lại cùng `command_id` **và** cùng nội dung. Cùng ID khác nội dung → `command_id_conflict`.
- `session_id` bắt buộc với mọi command trừ `start_session` (Engine cấp ID trong `effect.session_id`).
- `expected_state` là optimistic check tùy chọn; không khớp → `expected_state_mismatch` kèm `actual_state`.
- Command nhắm vào vòng mang `payload.round_id`; không phải vòng hiện tại → `round_mismatch`.
- `actor.role` chỉ có `control`: Overlay không bao giờ gửi command.
- Result `duplicate` không tạo transition mới; trả lại `original_outcome`, `processed_at` và `effect`/`error` của lần đầu.
- Logic chỉ dựa vào `error.code`; `message` chỉ để hiển thị. Schema ràng buộc mỗi code thuộc đúng một `category`:

| Category | Codes |
|---|---|
| validation | `invalid_command`, `unsupported_schema_version` |
| conflict | `invalid_transition`, `expected_state_mismatch`, `session_already_active`, `session_not_found`, `round_mismatch`, `question_not_found`, `no_remaining_questions`, `command_id_conflict` |
| unauthorized | `actor_not_authorized` |
| unavailable | `game_pack_unavailable`, `voice_unavailable` |
| timeout | `command_timeout` |
| internal | `internal_error` |

### Transition kỳ vọng

Owner là `crates/game-engine` (03.01, 03.02); bảng này là hợp đồng mà Engine phải tuân theo. State ngoài cột "Hợp lệ từ" → `invalid_transition`.

| Command | Hợp lệ từ (session / round) | Kết quả |
|---|---|---|
| `start_session` | không có session đang chạy | `active` / `idle` (đang có → `session_already_active`) |
| `pause_session` | `active` / `idle`, `showing_result` | `paused` / giữ nguyên |
| `resume_session` | `paused` / bất kỳ | `active` / giữ nguyên |
| `complete_session` | `active` / `idle`, `showing_result` | `completed` |
| `abort_session` | `active` hoặc `paused` / bất kỳ | `aborted` (luôn tạo final snapshot) |
| `prepare_round` | `active` / `idle`, `showing_result` | `active` / `preparing`, trả `round_id` |
| `start_round` | `active` / `preparing` | `active` / `countdown` |
| `close_round` | `active` / `accepting_answers` | `active` / `scoring` |
| `skip_round` | `active` / `preparing`, `countdown`, `accepting_answers` | `active` / `idle`, không cộng điểm |
| `replay_voice` | `active` / `showing_result` | `active` / `announcing` |
| `cancel_voice` | `active` / `announcing` | `active` / `showing_result` |

Không cho pause giữa vòng để timer và cửa sổ đáp án không bị ảnh hưởng. Transition tự động (`countdown` → `accepting_answers`, deadline → `scoring`, voice done/timeout → `showing_result`) do Engine tự thực hiện, không phải command.

## GameSnapshot, OverlayDelta và StateSyncClientMessage v1

Schema: [game-snapshot.v1](./json-schema/game-snapshot.v1.schema.json), [overlay-delta.v1](./json-schema/overlay-delta.v1.schema.json), [state-sync-client-message.v1](./json-schema/state-sync-client-message.v1.schema.json).

Mọi message server → client có `message_type` (`snapshot` | `delta`), `stream_id`, `sequence_number` và `server_monotonic_ms`.

### Quy tắc đồng bộ

Reference implementation: [state-sync-rules.ts](./tests/state-sync-rules.ts); kịch bản: `fixtures/scenarios/state-sync/`. Overlay và Control UI phải chạy cùng các kịch bản này.

1. Kết nối/reconnect: client gửi `hello` (kèm `last_stream_id` + `last_applied_sequence_number` nếu có). Server replay delta nếu còn trong buffer, ngược lại gửi snapshot.
2. Snapshot: thay toàn bộ state cục bộ (atomically); cursor = (`stream_id`, `sequence_number`).
3. Delta khi chưa có snapshot hoặc đang chờ resync → bỏ qua (`await_snapshot`).
4. Delta khác `stream_id` → gửi `resync_request` với `stream_changed` (runtime đã restart).
5. `sequence_number` ≤ last applied → bỏ qua (`ignore_duplicate`).
6. `sequence_number` > last applied + 1 → gửi `resync_request` với `sequence_gap`; không đoán state.
7. Đúng last applied + 1 → apply. Entity trong delta thay thế nguyên khối, không merge field.

`snapshot_version` tăng mỗi lần Engine dựng snapshot; chỉ dùng cho chẩn đoán/recovery, không tham gia quy tắc apply.

### Bất biến được schema ràng buộc

- Không lộ đáp án: `question` không có field đáp án; `round.result` chỉ có ở `announcing`/`showing_result`; comment đúng có thể `masked` (khi đó không có `text`).
- `round` là `null` khi idle, khi chưa có session, hoặc session đã `completed`/`aborted`.
- `timer` là object ở `countdown`/`accepting_answers`, `null` ở state khác. Client tính thời gian còn lại bằng `ends_at_monotonic_ms - server_monotonic_ms` rồi neo vào đồng hồ local.
- Effect chỉ có trong delta, có `effect_id`; snapshot không chứa effect nên reconnect không phát lại.
- Danh sách có giới hạn: leaderboard ≤ 50, recent_comments ≤ 50, connectors ≤ 8.
- Định danh người chơi là (`platform`, `platform_user_id`); mọi `display_name`/`text` là untrusted và chỉ render dạng text.

## Trạng thái validator đa ngôn ngữ

- TypeScript (Ajv strict): có.
- Rust, PHP: chưa có; sẽ dùng chung `fixtures/` khi các module tương ứng được dựng.

## Tài liệu liên quan

- [Contracts plan](./PLAN.md)
- [Contract rules](../docs/architecture/CONTRACT_RULES.md)
- [Testing standards](../docs/standards/TESTING.md)
- [Chỉ mục triển khai](../IMPLEMENTATION_INDEX.md)
