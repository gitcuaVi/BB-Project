# 0025 — Simulator gửi PlatformEvent qua Local API ingress opt-in

## Context

Milestone A cần comment giả đi qua đúng đường mà Engine dùng cho connector thật: dedup durable, cửa sổ đáp án theo monotonic clock và chấm điểm của Domain. Có hai ràng buộc:

- Engine đã có `EventIngestion` bounded nhưng chưa có đường vào từ ngoài process.
- Simulator phụ thuộc Contracts và Local API theo thứ tự triển khai.

## Decision

### Ingress trong Local API

- Engine worker 05.03 nhận `PlatformEvent` JSON qua `EngineHandle::ingest`.
- Mỗi session có một `EventIngestion` cho một nguồn (platform, room); nguồn khác trả `source_conflict`.
- Event được `drain_and_poll` ngay, nên kết quả trả về là quyết định thật của Engine.
- Worker clock thay timestamp của client.

### Route HTTP

- `POST /control/events` chỉ dành cho role control và chỉ bật khi app truyền `RuntimeServices.events`.
- Response `{status, code}` chỉ dùng cho dev, không phải contract.
- Connector production (09) sẽ gọi `EngineHandle` in-process, không mở HTTP ingress.

### Simulator

- `tools/event-simulator` là crate độc lập. Runtime chỉ dùng HTTP (reqwest) và serde; Local API/Engine/SQLite chỉ là dev-dependency cho test.
- PRNG SplitMix64 tự viết, để cùng seed luôn sinh cùng sequence không phụ thuộc version `rand`.
- Token control chỉ đọc từ env `LQS_CONTROL_TOKEN`.

## Alternatives

- **Simulator implement `PlatformConnector` chạy in-process**: phải nhúng Engine vào tool; không test được đường Local API mà Studio dev mode dùng. Không chọn.
- **Ingress luôn bật**: mở thêm bề mặt ghi state cho mọi lần chạy; production không cần. Không chọn.
- **Nhiều nguồn mỗi session ngay bây giờ**: nhiều `EventIngestion` cùng poll một vòng cần thứ tự giữa các nguồn; để connector 09/14 quyết định khi có nhu cầu thật. Không chọn.
- **Dùng crate `rand` với seed**: thuật toán của `StdRng` có thể đổi giữa các version, phá đảm bảo "cùng seed cùng sequence". Không chọn.

## Consequences

- Milestone A có comment giả end-to-end: Simulator → Local API → Engine → state stream WebSocket.
- Mỗi session chỉ có một nguồn event; multi-platform phải mở rộng worker. (Đã mở rộng ở 03.08: một nguồn cho mỗi nền tảng, xem [ADR 0055](./0055-multi-platform-sessions.md).)
- Chưa có dev runtime tự mở SQLite và seed content. Chạy tay cần composition của Studio 08 hoặc content đã sync.
- Throughput tuần tự qua HTTP khoảng 100 event/giây trên debug build; mục tiêu load thuộc 15.03.

## Status

Accepted (2026-11-21, work package 06).

## Tài liệu liên quan

- [Simulator plan](../../tools/event-simulator/PLAN.md)
- [Local API plan](../../crates/local-api/PLAN.md)
- [ADR 0015](./0015-bounded-event-ingestion.md)
- [ADR 0023](./0023-command-api-worker.md)
