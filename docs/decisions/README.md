# Architecture Decision Records

Mỗi quyết định lớn tạo file `NNNN-title.md` gồm Context, Decision, Alternatives, Consequences và Status.

ADR cần tạo trước khi code:

- [ ] 0001 — Local-first runtime.
- [ ] 0002 — Rust domain/game engine.
- [x] [0003 — Tauri desktop shell](./0003-tauri-desktop-shell.md).
- [ ] 0004 — OBS Browser Source overlay.
- [x] [0005 — SQLite event log và snapshot](./0005-sqlite-event-log-snapshot.md).
- [ ] 0006 — Platform connector boundary.
- [ ] 0007 — OpenAI voice adapter và fallback.
- [ ] 0008 — Laravel cloud control plane.

ADR đã chấp nhận:

- [0003 — Tauri desktop shell](./0003-tauri-desktop-shell.md)
- [0005 — SQLite event log và snapshot](./0005-sqlite-event-log-snapshot.md)
- [0009 — Entitlement snapshot đã ký và offline grace](./0009-entitlement-snapshot.md)
- [0010 — Atomic round settlement repository](./0010-atomic-round-settlement.md)
- [0011 — Snapshot và replay của settled session](./0011-settled-session-recovery.md)
- [0012 — Local retention, export và deletion](./0012-local-retention-privacy.md)
- [0013 — Session lifecycle Engine và durable audit](./0013-session-lifecycle-engine.md)
- [0014 — Round runtime, monotonic deadline và atomic settlement](./0014-round-runtime-monotonic.md)
- [0015 — Bounded PlatformEvent ingestion và receive-time ordering](./0015-bounded-event-ingestion.md)
- [0016 — Durable event identity và command receipt registry](./0016-durable-event-idempotency.md)
- [0017 — Runtime snapshot, causal replay và explicit safe recovery](./0017-runtime-snapshot-recovery.md)
- [0018 — Loopback HTTP bootstrap và readable instance discovery](./0018-loopback-bootstrap.md)
- [0019 — HTTPS avatar fetch, DNS pinning và raster normalization](./0019-bounded-avatar-proxy.md)
- [0020 — Bounded WAV artifact và playback ACK contract v1](./0020-voice-playback-contract.md)
- [0021 — Voice artifact serving qua port, fail closed](./0021-voice-artifact-serving.md)
- [0022 — Ephemeral local session token theo role](./0022-local-session-auth.md)
- [0023 — Command API qua một Engine worker thread](./0023-command-api-worker.md)
- [0024 — WebSocket state stream do Engine worker publish](./0024-websocket-state-stream.md)
- [0025 — Simulator gửi PlatformEvent qua Local API ingress opt-in](./0025-simulator-event-ingress.md)
- [0026 — Offline Windows TTS qua tiến trình có deadline](./0026-offline-windows-tts.md)
- [0027 — Durable voice cancellation trong round journal](./0027-durable-voice-cancel-command.md)
- [0028 — Durable voice replay với job identity do Engine cấp](./0028-durable-voice-replay.md)
- [0029 — Runtime voice mute qua control endpoint độc lập](./0029-runtime-voice-mute-control.md)
- [0030 — SQLite bundled có bản vá và Rust tối thiểu 1.89](./0030-patched-bundled-sqlite.md)
- [0031 — Studio sở hữu vòng đời local runtime](./0031-studio-runtime-ownership.md)
- [0032 — Readiness cho lệnh bắt đầu phiên Studio](./0032-studio-start-readiness.md)
- [0033 — Credential thiết bị do Studio native sở hữu](./0033-studio-device-credential-vault.md)
- [0034 — Xác minh content package trong Studio runtime](./0034-studio-package-verification.md)
- [0035 — Cache nguyên tử cho content package](./0035-verified-package-cache.md)
- [0036 — Tải tài nguyên theo manifest đã ký](./0036-resumable-package-download.md)
- [0037 — Cursor và trạng thái catalog commit cùng nhau](./0037-durable-catalog-checkpoint.md)
- [0038 — Studio lưu lựa chọn theo package ID](./0038-studio-local-pack-selection.md)
- [0039 — Studio dùng đĩa làm bộ đệm tải gói Cloud](./0039-studio-package-staging.md)
- [0040 — Studio xử lý refresh token như thao tác dùng một lần](./0040-studio-device-token-refresh.md)
- [0041 — Studio lưu dấu xoay vòng token trong Credential Manager](./0041-studio-durable-device-token-rotation.md)
- [0042 — Cửa sổ Studio đọc catalog Cloud từ cache SQLite](./0042-studio-cached-cloud-catalog.md)
- [0043 — Studio cài gói Cloud với khóa công khai của bản build](./0043-studio-cloud-pack-install.md)
- [0044 — Studio cấp URL OBS Browser Source theo lượt chạy](./0044-studio-obs-browser-source-url.md)
- [0045 — Studio kiểm kết nối Browser Source qua state sync](./0045-studio-obs-browser-source-connection.md)
- [0046 — Studio thử hình và âm trên một Browser Source tạm](./0046-studio-obs-diagnostics-page.md)
- [0047 — Studio gắn xác nhận playback với đợt kết nối OBS](./0047-studio-obs-playback-confirmation.md)
- [0048 — Studio dành một hồ sơ dữ liệu riêng cho Simulator](./0048-studio-simulator-profile.md)
- [0049 — Studio điều khiển phiên Simulator qua Engine worker](./0049-studio-simulator-session-control.md)
- [0050 — Studio chạy vòng Simulator qua Engine worker](./0050-studio-simulator-round-scenario.md)
- [0051 — Credential chỉ đọc cho cửa sổ xem trước Overlay](./0051-studio-overlay-preview.md)
- [0052 — Kiểm vị trí vòng trong Engine worker](./0052-studio-round-controls.md)
- [0053 — Secret chỉ ghi một chiều từ UI](./0053-studio-write-only-secrets.md)
- [0054 — OAuth YouTube cho ứng dụng desktop](./0054-youtube-desktop-oauth.md)
- [0056 — Transport chat YouTube: polling `liveChatMessages.list` trước, `streamList` sau](./0056-youtube-chat-polling-transport.md)
- [0057 — Connector trong tiến trình đưa event vào Engine qua ingress native](./0057-native-platform-ingress.md)
- [0058 — OBS WebSocket chỉ loopback và ducking có journal khôi phục](./0058-obs-websocket-and-ducking.md)
- [0059 — Bản release của Studio đóng sẵn Cloud local](./0059-studio-built-in-local-cloud.md)
- [0060 — Overlay và Studio mang theo font Baloo 2](./0060-bundled-font.md)
- [0061 — Studio dùng font Windows và hộp xác nhận trong trang](./0061-studio-flat-look.md)
- [0062 — Studio đọc được cả giọng OneCore của Windows](./0062-onecore-voices.md)

ADR đang triển khai, một phần chưa được chủ sản phẩm xác nhận riêng:

- [0055 — Một phiên live nhận event từ nhiều nền tảng](./0055-multi-platform-sessions.md)

## Tài liệu liên quan

- [Documentation standards](../standards/DOCUMENTATION.md)
- [Module dependencies](../architecture/MODULE_DEPENDENCIES.md)
- [Kế hoạch kiến trúc tổng](../../LIVE_QUIZ_STUDIO_IMPLEMENTATION_PLAN.md)
- [Chỉ mục tài liệu](../README.md)
