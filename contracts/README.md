# Contracts

Nguồn thật cho dữ liệu trao đổi giữa Rust, TypeScript và PHP. Schema là nguồn thật; generated types không sửa tay.

## Cấu trúc

```text
contracts/
├── json-schema/<name>.v<major>.schema.json   # JSON Schema draft 2020-12
├── fixtures/<name>/valid/*.json              # message phải được chấp nhận
├── fixtures/<name>/invalid/*.json            # message phải bị từ chối
├── fixtures/scenarios/<flow>/*.json          # chuỗi message + hành động kỳ vọng (conformance)
├── openapi/<api>.v<major>.openapi.json       # OpenAPI 3.1; body $ref tới json-schema/
├── tools/                                    # script sinh fixture (golden, review diff khi chạy lại)
├── tests/                                    # contract tests (Node, TypeScript)
└── validators/{php,rust}/                     # đối chiếu cùng schema/fixture đa ngôn ngữ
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
- [cloud-vocabulary.v1](./json-schema/shared/cloud-vocabulary.v1.schema.json): `sha256_hex`, `package_file_path`, `package_file_size_bytes`, `package_signature`, `device_id`, `bearer_token`.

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
- Chữ lấy từ bộ câu hỏi hoặc nền tảng có giới hạn độ dài không nhỏ hơn schema nguồn; nới nguồn thì nới cả `game-view`.
- Danh sách có giới hạn: leaderboard ≤ 50, recent_comments ≤ 50, connectors ≤ 8.
- Định danh người chơi là (`platform`, `platform_user_id`); mọi `display_name`/`text` là untrusted và chỉ render dạng text.

## Cloud Sync v1

OpenAPI: [cloud-core.v1.openapi.json](./openapi/cloud-core.v1.openapi.json) (phần API mà Studio gọi). Schema: [content-package-manifest](./json-schema/content-package-manifest.v1.schema.json), [game-pack-content](./json-schema/game-pack-content.v1.schema.json), [sync-changes](./json-schema/sync-changes.v1.schema.json), [session-summary](./json-schema/session-summary.v1.schema.json), [session-summary-receipt](./json-schema/session-summary-receipt.v1.schema.json), [device-activation-request](./json-schema/device-activation-request.v1.schema.json), [token-refresh-request](./json-schema/token-refresh-request.v1.schema.json), [device-token-response](./json-schema/device-token-response.v1.schema.json), [cloud-api-error](./json-schema/cloud-api-error.v1.schema.json); định nghĩa dùng chung [cloud-vocabulary.v1](./json-schema/shared/cloud-vocabulary.v1.schema.json).

| Endpoint | Body/response | Ghi chú |
|---|---|---|
| `POST /v1/devices/activate` | DeviceActivationRequest → DeviceTokenResponse | Không cần token; activation code dùng một lần, Studio không nhận mật khẩu |
| `POST /v1/auth/token/refresh` | TokenRefreshRequest → DeviceTokenResponse | Refresh token xoay vòng; dùng lại token cũ → `invalid_token` |
| `POST /v1/auth/token/revoke` | — → 204 | Disconnect, idempotent |
| `GET /v1/sync/changes?cursor=&limit=` | SyncChanges | Bỏ cursor = full sync; cursor hết hạn → 410 `sync_cursor_expired` |
| `GET /v1/packages/{package_id}/manifest` | ContentPackageManifest | Byte phải khớp `manifest_sha256` từ sync |
| `GET /v1/packages/{package_id}/files/{sha256}` | byte | Range/If-Range để resume; 416 → tải lại từ đầu |
| `POST /v1/session-summaries` | SessionSummary → SessionSummaryReceipt | 201 accepted, 200 duplicate, 409 `summary_conflict` |

API tài khoản/quản trị nằm ở [cloud-admin.v1.openapi.json](./openapi/cloud-admin.v1.openapi.json) (bearer `userBearer`):

| Endpoint | Body/response | Ghi chú |
|---|---|---|
| `POST /v1/auth/login` | UserLoginRequest → UserTokenResponse | Sai email hay sai mật khẩu đều `invalid_credentials`; scope suy ra từ role |
| `POST /v1/auth/user-token/refresh` | UserTokenRefreshRequest → UserTokenResponse | Xoay vòng; dùng lại token cũ → thu hồi cả chuỗi |
| `POST /v1/auth/user-token/revoke` | — → 204 | Đăng xuất |
| `POST /v1/me/activation-codes` | — → ActivationCodeResponse | Scope `devices.manage`; code dùng một lần |
| `GET /v1/me/devices` | — → DeviceListResponse | Không chứa token |
| `POST /v1/me/devices/{device_id}/revoke` | — → 204 | Thiết bị của người khác → `device_not_found` |

Mọi lỗi 4xx/5xx dùng `cloud-api-error`; mỗi response khai `x-error-codes`, và test kiểm tra code ↔ category ↔ HTTP status trên cả hai file OpenAPI:

| Category | Status | Codes | Retry |
|---|---|---|---|
| validation | 400, 422 | `invalid_request`, `unsupported_schema_version`, `summary_inconsistent` | Không |
| unauthorized | 401, 403 | `invalid_token`, `token_expired`, `device_revoked`, `activation_code_invalid`, `invalid_credentials`, `insufficient_scope`, `entitlement_required` | Không (`token_expired` → refresh một lần) |
| not_found | 404 | `package_not_found`, `package_file_not_found`, `device_not_found` | Không |
| conflict | 409, 410, 416 | `summary_conflict`, `sync_cursor_expired`, `studio_version_unsupported`, `range_not_satisfiable` | Không |
| unavailable | 429, 503 | `rate_limited`, `service_unavailable` (bắt buộc `retry_after_s`) | Có |
| timeout | 504 | `upstream_timeout` | Có |
| internal | 500 | `internal_error` | Có |

### Đồng bộ catalog

Reference implementation: [catalog-sync-rules.ts](./tests/catalog-sync-rules.ts); kịch bản: `fixtures/scenarios/catalog-sync/`.

1. Studio gọi `GET /v1/sync/changes` với cursor đã commit gần nhất (không có → full sync).
2. Áp dụng cả trang và lưu `next_cursor` trong **cùng một transaction**. Bị ngắt trước commit → cursor cũ còn nguyên, tải lại đúng trang đó.
3. Lặp tới khi `has_more = false`.
4. Mỗi change nhắm đúng một `package_id`. Trạng thái chỉ tiến `available` → `deprecated` → `revoked`, nên áp dụng lại một change hay một trang là no-op và change cũ gửi lặp không hồi sinh package đã revoke.
5. Gỡ cả game pack = một `package_revoked` cho từng version. Không có change "xóa game pack" vì kết quả của nó phụ thuộc tập package client đang biết, nên không idempotent (property test đã bắt được lỗi này khi thiết kế).
6. `package_published` chỉ đánh dấu có thể tải; package chỉ được activate sau khi qua bước xác minh bên dưới. `revoked` không được chọn cho phiên mới; phiên đang chạy giữ version đã pin.

### Xác minh package trước khi activate

Reference implementation: [package-verification-rules.ts](./tests/package-verification-rules.ts); kịch bản: `fixtures/scenarios/package-verification/` (sinh bằng [tools/generate-package-verification-fixtures.ts](./tools/generate-package-verification-fixtures.ts) với khóa Ed25519 tạm, chỉ lưu public key).

Thứ tự kiểm tra cố định để mọi ngôn ngữ trả cùng reason. Lỗi đầu tiên dừng và package **không** được activate; version đang dùng giữ nguyên.

| # | Kiểm tra | Reason khi sai |
|---:|---|---|
| 1 | Kích thước byte manifest = `manifest_size_bytes` | `manifest_size_mismatch` |
| 2 | SHA-256 byte manifest = `manifest_sha256` | `manifest_checksum_mismatch` |
| 3 | Parse UTF-8 JSON + schema manifest | `manifest_invalid` |
| 4 | `signature.key_id` có trong public key đóng gói sẵn của Studio | `signature_key_unknown` |
| 5 | Ed25519 trên JCS (RFC 8785) của manifest bỏ `signature` | `signature_invalid` |
| 6 | `package_id`, `game_pack_id`, `game_pack_version`, `minimum_studio_version` khớp sync change | `package_identity_mismatch` |
| 7 | Studio version ≥ `minimum_studio_version` | `studio_version_too_old` |
| 8 | Path và `asset_id` không trùng, `total_size_bytes` = tổng `size_bytes` | `manifest_invalid` |
| 9 | Từng file: có, đúng `size_bytes`, đúng `sha256` | `file_missing`, `file_size_mismatch`, `file_checksum_mismatch` |
| 10 | File questions hợp lệ schema game-pack-content, cùng game pack/version, số câu = `question_count`, mọi `image_asset_id` trỏ tới file role=image | `content_invalid` |

Quyết định thiết kế:

- Manifest chỉ dùng số nguyên để JCS cho cùng byte ở Rust/TypeScript/PHP.
- File tải theo `sha256` (content-addressed) nên resume an toàn bằng `Range` + `If-Range`, và CDN cache được vĩnh viễn.
- `game-pack-content` chứa đáp án: chỉ Rust runtime đọc; Overlay chỉ nhận question view trong `game-view` (không có đáp án).
- Pattern trong schema không dùng lookahead để Rust `regex` và PHP dùng lại nguyên văn.
- Session summary mặc định chỉ có số liệu tổng hợp: không raw chat, display name hay `platform_user_id`.

## Entitlement v1

Schema: [entitlement-snapshot](./json-schema/entitlement-snapshot.v1.schema.json) (Studio, `GET /v1/entitlements/snapshot`), [account-entitlements-response](./json-schema/account-entitlements-response.v1.schema.json), [subscription-write-request](./json-schema/subscription-write-request.v1.schema.json), [entitlement-grant-request](./json-schema/entitlement-grant-request.v1.schema.json) (cloud-admin). Game pack và manifest có `access_tier` (`free` mặc định, `premium`).

Reference implementation: [entitlement-rules.ts](./tests/entitlement-rules.ts); kịch bản: `fixtures/scenarios/entitlements/` (sinh bằng `node tools/generate-entitlement-fixtures.ts`). Studio phải chạy cùng các kịch bản này.

| Capability | Free | Pro |
|---|---|---|
| `max_platforms` | 1 | 3 |
| `max_questions_per_session` | 30 | 500 |
| `ai_voice`, `custom_themes`, `all_premium_packs` | false | true |

Quy tắc Studio, theo thứ tự:

1. Không có snapshot / sai schema / khóa lạ / sai chữ ký / khác `device_id` / `issued_at` sau đồng hồ máy hơn 5 phút → Free đóng gói sẵn (`BUILT_IN_FREE`).
2. Từ `valid_until` trở đi → `fallback_capabilities` của snapshot (Free), không có grant.
3. Còn hạn → `capabilities` của snapshot và các grant chưa hết `expires_at`.
4. Game pack `premium` cần `all_premium_packs` hoặc grant `game_pack` cùng ID.
5. Capability của phiên được chốt lúc start và giữ tới khi phiên kết thúc: mất cloud hay snapshot hết hạn giữa phiên không cắt phiên.

Cloud không nhận entitlement do client khai: snapshot ký Ed25519 trên JCS (như manifest), `valid_until` = min(`issued_at` + grace, `plan_expires_at`). Cloud tự kiểm entitlement khi phục vụ package premium (403 `entitlement_required`). Thu hồi có hiệu lực ngay trên Cloud, trên Studio chậm nhất tới `valid_until`.

## Trạng thái validator đa ngôn ngữ

| Ngôn ngữ | Công cụ | Chạy | Trạng thái |
|---|---|---|---|
| TypeScript | Ajv 2020 strict | `npm run check` | Có, mọi schema và fixture |
| PHP | `opis/json-schema` 2.6 | `cd validators/php && composer install && composer check` | Có, 368 fixture của 44 schema khớp `expected_valid` |
| Rust | `jsonschema` 0.61.2, Draft 2020-12 + format validation | Từ repository root: `cargo run -p live-quiz-contract-validator --locked` | Có, cùng 368 fixture của 44 schema khớp `expected_valid` |

Ba validator đều so mỗi fixture với `expected_valid`, nên khớp `expected_valid` nghĩa là các ngôn ngữ cho cùng kết quả. Rust không tải `$ref` bên ngoài registry local. Xem [cách chạy Rust trên Windows GNU](./validators/rust/README.md#windows-gnu) nếu thiếu assembler/linker.

## Phát hành và breaking change

- [compat/released-schemas.json](./compat/released-schemas.json) liệt kê schema đã phát hành (hiện là toàn bộ schema v1, cả `shared/`). Không được xóa mục khỏi danh sách.
- `npm run check:compat -- --base <git-ref>` so mọi schema đã phát hành với bản ở `<git-ref>`. Lệnh fail khi có breaking change:
    - xóa property hoặc `$defs`,
    - thêm `required`,
    - bỏ giá trị enum,
    - đổi/thu hẹp `type`,
    - tăng `min*` hoặc giảm `max*`,
    - đổi `const`/`pattern`/`format`/`$ref`,
    - thêm/bớt nhánh `allOf`/`anyOf`/`oneOf`.
- Thay đổi tương thích: thêm property optional, thêm giá trị enum, nới giới hạn, sửa description.
- CI chạy gate này với base branch (pull request) hoặc commit trước (push). Thay đổi breaking phải tạo file `<name>.v<major+1>.schema.json` mới và giữ bản cũ trong migration period.

## Voice audio và playback v1

[Manifest](./json-schema/voice-audio-manifest.v1.schema.json), [ACK](./json-schema/voice-playback-ack.v1.schema.json), [OpenAPI](./openapi/local-voice.v1.openapi.json) và [normative framing/ownership](./events/voice-playback.v1.md) mở dependency consumer 05.01c/10.04/07.05. V1 dùng immutable complete WAV PCM16 mono 24 kHz, tối đa 30 giây; SHA-256/bytes/samples/header được binary consumer kiểm ngoài JSON Schema. ACK không chấm điểm/extend deadline, stale/duplicate không kết thúc job mới. Auth không ở query; frontend consumer sẽ dùng authenticated fetch và local Blob lifecycle.

35 fixture mới và silence WAV golden; TypeScript 944 tests, SDK 89 tests và Rust validator 5 tests đạt. Ba JSON validators khớp 340 fixture/41 schemas, generated-code drift và compatibility gate đạt. Đây là contract-only: route audio vẫn 503, queue/provider/Overlay audio consumer chưa triển khai. Xem [00.05](./plans/05-voice-playback.md), [ADR 0020](../docs/decisions/0020-voice-playback-contract.md).

## Tài liệu liên quan

- [Contracts plan](./PLAN.md)
- [Contract rules](../docs/architecture/CONTRACT_RULES.md)
- [Testing standards](../docs/standards/TESTING.md)
- [Chỉ mục triển khai](../IMPLEMENTATION_INDEX.md)
