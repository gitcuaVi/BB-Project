# Hướng dẫn đọc code khi vận hành

## Bắt đầu từ triệu chứng, không bắt đầu từ framework

| Triệu chứng | Đọc trước | Sau đó |
|---|---|---|
| Chấm sai đáp án | `crates/domain` | `game-engine`, event fixture |
| Chọn sai người nhanh nhất | `game-engine` ingestion/time | connector timestamps, event log |
| Bình luận không vào | connector health | connector adapter, Local API metrics |
| Bình luận bị tính hai lần | dedup/idempotency | persistence unique index |
| Overlay sai state | Local API snapshot/delta | overlay state sync |
| Timer lệch | Game Engine deadline | overlay timer rendering |
| Không có giọng đọc | voice job state | OpenAI adapter, audio queue, OBS audio |
| Giọng đọc lặp | voice job dedup | overlay acknowledgement/reconnect |
| Mất dữ liệu sau crash | snapshot/event log | SQLite transaction/recovery |
| Không tải được bộ đề | cloud sync | package checksum/signature |

## Trình tự lần một request/event

1. Tìm correlation/session/round/event ID trong log.
2. Xác định message contract và version.
3. Tìm owner module trong dependency matrix.
4. Đọc application flow trước adapter detail.
5. Kiểm tra persistence/event log.
6. Dùng simulator/fixture tái hiện.
7. Viết regression test trước khi sửa.

## Các điểm vào code dự kiến

| Chức năng | Module |
|---|---|
| Domain entities/scoring | `crates/domain` |
| Session/round commands | `crates/game-engine` |
| SQLite repositories | `crates/persistence-sqlite` |
| HTTP/WebSocket | `crates/local-api` |
| YouTube event mapping | `crates/connector-youtube` |
| Voice jobs/audio | `crates/voice-runtime` |
| OBS commands | `crates/obs-integration` |
| Visual rendering | `apps/overlay` |
| Operator workflow | `apps/studio` |
| Content catalog/sync | `services/core-api` |

## Quy tắc đọc state

- Tin Game Engine snapshot, không tin state suy luận từ UI.
- Tin persisted RoundResult, không tính lại trong dashboard.
- Khi replay khác snapshot, coi là lỗi invariant nghiêm trọng.
- Phân biệt platform timestamp, local receive time và display time.

## Tài liệu liên quan

- [Bản đồ xử lý sự cố](./TROUBLESHOOTING_MAP.md)
- [Functional flows](../architecture/FUNCTIONAL_FLOWS.md)
- [Module dependencies](../architecture/MODULE_DEPENDENCIES.md)
- [Testing standards](../standards/TESTING.md)

