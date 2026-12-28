# Quan hệ và dependency module

## Dependency direction

```text
contracts
   │
   ▼
domain ◄──────── connector-core
   │                    ▲
   ├────► game-engine   ├── connector-youtube
   │          │         ├── connector-facebook
   │          │         └── connector-tiktok
   │          ├──► persistence-sqlite
   │          ├──► local-api
   │          └──► voice-runtime
   │                    │
   ▼                    ▼
overlay ◄──────── local-api/audio stream
studio  ◄──────── local-api
obs-integration ◄─ studio/voice lifecycle

cloud core-api ◄── contracts
studio sync ─────► cloud core-api
```

Mũi tên thể hiện module bên trái/đầu mũi tên được module kia sử dụng. Core không được phụ thuộc ngược ra adapter.

## Ownership matrix

| Chức năng | Owner | Không được sở hữu bởi |
|---|---|---|
| Chuẩn hóa/chấm đáp án | `crates/domain` | Overlay, connector, Laravel, AI |
| State phiên/vòng | `crates/game-engine` | Studio, Overlay |
| Lưu local | `persistence-sqlite` | Domain |
| HTTP/WebSocket local | `local-api` | Domain |
| Chuyển raw platform event | Connector tương ứng | Game Engine |
| Hiển thị 9:16 | `apps/overlay` | Game Engine |
| Điều khiển người dùng | `apps/studio` | Overlay |
| Tạo/phát giọng | `voice-runtime` | Domain |
| OBS scene/audio | `obs-integration` | Connector |
| Kho nội dung cloud | `services/core-api` | SQLite local |
| Data contracts | `contracts` | Module tự định nghĩa bản riêng |

## Import rules

### Được phép

- Adapter import core trait/type.
- `persistence-sqlite` implement `SessionStore` và `RoundStore` do `game-engine` sở hữu; Engine không import SQLite. Lifecycle audit/final snapshot theo [ADR 0013](../decisions/0013-session-lifecycle-engine.md); round projection/settlement/voice/audit nguyên tử theo [ADR 0014](../decisions/0014-round-runtime-monotonic.md).
- `persistence-sqlite` implement `EventDedupStore` do Engine sở hữu; metadata-only identity claim theo [ADR 0016](../decisions/0016-durable-event-idempotency.md), không nhận raw chat/extension/token và không chuyển game state.
- `persistence-sqlite` implement `RuntimeRecoveryStore` do Engine sở hữu; snapshot/journal validation và causal replay theo [ADR 0017](../decisions/0017-runtime-snapshot-recovery.md). Engine quyết định explicit continue/terminate; adapter không resume timer/audio hoặc chấm lại.
- Game Engine gọi domain service.
- Game Engine dùng trait `PlatformConnector` và type `PlatformEvent` của `connector-core` (không import connector nền tảng cụ thể). 03.03 đã thêm dependency vào Connector Core để validate common event và bounded routing; serde_json dùng decode contract ở Engine boundary, theo [ADR 0015](../decisions/0015-bounded-event-ingestion.md).
- Local API gọi application command của Game Engine.
- Studio 08.01a kết hợp SQLite, Engine worker, Voice Runtime và Local API trong crate vòng đời native. Studio giữ lease thư mục dữ liệu và yêu cầu checkpoint khi thoát. [ADR 0031](../decisions/0031-studio-runtime-ownership.md)
- Studio 08.01b dùng Tauri, Wry và plugin cửa sổ native trong workspace riêng. Host phụ thuộc vào crate vòng đời của Studio. [ADR 0003](../decisions/0003-tauri-desktop-shell.md)
- Studio 08.02e xác minh content package trong runtime: dùng `Question` của Domain, SHA-256 và `ring` Ed25519 (đã có trong lock qua rustls). Không đưa `jsonschema` vào runtime. [ADR 0034](../decisions/0034-studio-package-verification.md)
- Studio 08.02c–d gọi Cloud bằng Reqwest và lưu token thiết bị trong Windows Credential Manager từ host. WebView chỉ gọi lệnh activation được cấp quyền cho cửa sổ chính. [ADR 0033](../decisions/0033-studio-device-credential-vault.md)
- Local API 05.05 sở hữu runtime mute setting/receipt trên Engine worker; HTTP chỉ auth/validate rồi gửi bounded request. Queue bị cancel trước callback Cancelled vào Engine, Overlay dừng qua terminal status v1. Setting không chuyển game state hoặc chấm điểm; không thêm dependency/migration. Xem [ADR 0029](../decisions/0029-runtime-voice-mute-control.md).
- Local API 03.06 dùng `RoundCommand::CancelVoice` qua durable round journal; chỉ dừng queue sau commit mới. ACK vẫn dùng callback `finish_round_voice`; không thêm dependency/schema/migration. Xem [ADR 0027](../decisions/0027-durable-voice-cancel-command.md).
- 03.07: Engine cấp job ID/deadline cho ReplayVoice và giữ result/score. SQLite ghi nhiều voice job cùng round và kiểm toàn bộ projection theo audit; Local API dựng `VoiceJobRequest` từ committed result, queue/provider không tự chuyển game state. Không thêm dependency/public contract/migration; xem [ADR 0028](../decisions/0028-durable-voice-replay.md).
- Local API 05.01a import Axum/Tokio/fs2 cho HTTP loopback và OS lease; các dependency này không vào Domain/Engine. Bootstrap read-only chưa gọi Engine; auth/command/WebSocket integration theo 05.02–05.04. Xem [ADR 0018](../decisions/0018-loopback-bootstrap.md).
- Local API 05.01b import Reqwest/Rustls và image cho HTTPS avatar streaming/DNS pinning/raster validation. Codec chỉ PNG/JPEG/WebP; không network/codec dependency vào core. Xem [ADR 0019](../decisions/0019-bounded-avatar-proxy.md).
- Local API 05.01c import `live-quiz-domain`/`live-quiz-connector-core` cho ID và timestamp types, cùng `sha2`/`base64` cho WAV hash và canonical job key.
    - Local API sở hữu các port `OverlayAuthenticator`, `VoiceArtifactSource` và `PlaybackAckSink`. 05.02 và Voice Runtime 10.04 implement các port này; Local API không import Voice Runtime.
    - Xem [ADR 0021](../decisions/0021-voice-artifact-serving.md).
- Local API 10.04b import `live-quiz-voice-runtime`.
    - Engine worker sở hữu `VoiceQueue` (chia sẻ với HTTP lookup qua mutex ngắn) và gọi `finish_round_voice` khi ACK kết thúc job.
    - Provider (`SpeechSynthesizer`) chạy trên thread riêng.
    - Channel gửi job sang provider bounded tối đa 8; queue đầy báo failed cho Engine, không chặn worker. Request đã cancel/timeout được bỏ trước khi gọi provider (10.04b, 2026-11-25).
    - Voice Runtime không import Engine hay Local API.
- Voice Runtime 10.01–10.02 chỉ dùng Domain (`RoundResult`, `Participant`) và crate thuần tính toán `unicode-normalization`/`unicode-segmentation`. Không có network hay OpenAI ở hai work package này; Domain không phụ thuộc ngược.
- Voice Runtime 10.05 có adapter `WindowsTts` gọi System.Speech hoặc giọng OneCore ([ADR 0062](../decisions/0062-onecore-voices.md)) trong child process hidden, có deadline và PCM bounded; không thêm crate dependency, không đưa OS/network vào Domain hoặc Engine. Xem [ADR 0026](../decisions/0026-offline-windows-tts.md).
- Event Simulator 06 chỉ gọi Local API qua HTTP (`POST /control/events`, opt-in); runtime chỉ dùng reqwest/serde/tokio. Local API, Engine và SQLite chỉ là dev-dependency cho test end-to-end. Local API ingress giữ một nguồn (platform, room) cho mỗi nền tảng trong mỗi session trên Engine worker ([ADR 0055](../decisions/0055-multi-platform-sessions.md), 03.08). Xem [ADR 0025](../decisions/0025-simulator-event-ingress.md).
- Event Simulator thêm Studio runtime ở dev-dependencies để integration test gọi CLI vào runtime chế độ thử. Test dùng Tokio process để đặt thời hạn cho CLI và dừng process nếu timeout. [08.02v](../../apps/studio/plans/02v-studio-simulator-cli-round.md)
- Local API 05.04 bật feature `ws` của Axum. Engine worker publish view vào `StateStream`; WebSocket handler chỉ đọc stream, không import Engine state. Xem [ADR 0024](../decisions/0024-websocket-state-stream.md).
- Local API 05.03 import `live-quiz-game-engine` và chạy `SessionEngine` trên một worker thread do `CommandRuntime` sở hữu.
    - Lỗi store được phân loại qua `StoreFailure` do embedding app truyền vào, nên Local API không import `persistence-sqlite` ở runtime; crate này chỉ là dev-dependency cho integration test.
    - Xem [ADR 0023](../decisions/0023-command-api-worker.md).
- Local API 05.02 import `getrandom` (OS CSPRNG) cho ephemeral session token. `LocalAuth` implement `OverlayAuthenticator` ngay trong Local API; không có auth dependency nào vào Domain/Engine. Xem [ADR 0022](../decisions/0022-local-session-auth.md).
- Local API chỉ dùng `sysinfo` ở dev-dependencies trên Windows để test OBS đọc RAM của OBS và các tiến trình `obs-browser-page.exe`, rồi tắt các tiến trình đó khi chạy xong. Workspace cấm `unsafe` nên test không gọi thẳng Windows API. Soak OBS dùng thêm `wmi`, cũng chỉ là dev-dependency trên Windows, để đọc bộ đếm GPU của Windows theo từng tiến trình; `sysinfo` không có số đo này. Studio runtime cũng dùng `sysinfo` ở dev-dependencies trên Windows, vì test OBS thật 11.05 dùng chung phần mở và dọn bản sao OBS. Hai crate này không vào runtime. [15.03a](../../tests/plans/04-obs-soak.md)
- YouTube Connector 09.01a import Reqwest, `sha2`, `base64` và `getrandom` (đã có trong workspace) cho OAuth desktop với PKCE. Token chỉ ở native; Studio lưu refresh token trong credential vault. Không có network dependency vào Connector Core. [ADR 0054](../decisions/0054-youtube-desktop-oauth.md)
- Studio runtime 09.01b phụ thuộc `connector-youtube` để dùng OAuth client. Luồng đăng nhập, loopback listener và credential vault nằm trong Studio; connector không biết trình duyệt hay vault. [09.01b](../../crates/connector-youtube/plans/01b-studio-oauth-flow.md)
- YouTube Connector 09.02 gọi `liveBroadcasts.list` qua Reqwest (đã có trong workspace) bằng access token do Studio cấp. Studio giữ lựa chọn buổi live và `liveChatId` ở phía native; connector không biết vault hay giao diện. [09.02](../../crates/connector-youtube/plans/02-live-discovery.md)
- Studio runtime 09.05 dùng `NativeEventIngress` của Local API để đưa event của connector YouTube vào Engine worker (cùng hàng đợi và dedup với Simulator); không thêm route HTTP, không thêm dependency ngoài workspace. Connector không import Local API hay Engine; Studio nối hai bên. [ADR 0057](../decisions/0057-native-platform-ingress.md)
- OBS Integration 11.02–11.03 là crate độc lập, chỉ import `tokio-tungstenite`, `futures-util`, `sha2`, `base64` (đã có trong workspace); không import Domain, Engine hay Local API. Chỉ nhận endpoint loopback và không có lệnh start/stop stream. Studio runtime phụ thuộc crate này (11.05): `ObsLink` theo `StateStream::announcing()` của Local API, không import Voice Runtime hay Engine. [ADR 0058](../decisions/0058-obs-websocket-and-ducking.md)
- Overlay mang theo tệp font Baloo 2 (OFL-1.1), không thêm dependency npm hay crate và không gọi mạng. [ADR 0060](../decisions/0060-bundled-font.md) Studio dùng font của Windows. [ADR 0061](../decisions/0061-studio-flat-look.md)
- UI import generated contract types.
- Voice playback contract [00.05](../../contracts/plans/05-voice-playback.md) là prerequisite dùng chung cho Local API 05.01c, Voice 10.04 và Overlay 07.05. Schema/OpenAPI/fixture/SDK hoàn tất trước consumer; không đảo dependency bằng cách đưa HTTP/audio provider vào Domain/Engine.
- Cloud và local cùng implement contract đã version.

### Không được phép

- Domain import Axum, SQLx, OpenAI SDK hoặc platform SDK.
- Overlay import scoring rule.
- Connector gọi thẳng SQLite leaderboard.
- Laravel điều khiển timer/vòng đang live.
- Voice Runtime sửa RoundResult.
- Studio gửi PlatformEvent giả ngoài simulator/dev mode.

## Quy trình thêm dependency

1. Xác định owner của behavior.
2. Kiểm tra dependency direction.
3. Nếu core cần capability bên ngoài, định nghĩa port/trait trong core-side module.
4. Adapter implement trait.
5. Thêm contract/integration test.
6. Nếu đổi ranh giới, tạo ADR.

## Tài liệu liên quan

- [Quy tắc code chung](../standards/CODING_STANDARDS.md)
- [Functional flows](./FUNCTIONAL_FLOWS.md)
- [Contract rules](./CONTRACT_RULES.md)
- [Chỉ mục triển khai](../../IMPLEMENTATION_INDEX.md)

