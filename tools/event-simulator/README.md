# Event Simulator

Dev tool phát PlatformEvent v1 giả vào Local API (`POST /control/events`) để phát triển và kiểm thử không cần livestream thật. Simulator chỉ sinh và gửi event; dedup, cửa sổ đáp án và chấm điểm do Engine/Domain quyết định.

## Dùng

Local API phải chạy với `RuntimeServices.events` đã bật. Đây là opt-in, do embedding app (Studio dev mode) cấu hình; CLI bootstrap của Local API không bật.

```sh
# Xem timeline mà kịch bản sinh ra (JSONL, đọc lại được bằng send)
cargo run -p live-quiz-event-simulator -- generate tools/event-simulator/scenarios/burst-1000.json > burst.jsonl

# Gửi theo thời gian gốc (1000 = 1x), hoặc "fast" để gửi liên tiếp
LQS_CONTROL_TOKEN=<control-token> cargo run -p live-quiz-event-simulator -- \
  send http://127.0.0.1:<port> tools/event-simulator/scenarios/burst-1000.json 2000
```

- Lấy port từ discovery file của Local API.
- Token control do app cấp. Simulator chỉ đọc token từ `LQS_CONTROL_TOKEN`, không nhận qua argv và không in token ra.
- Lệnh trong lúc phát (gõ vào stdin):

  | Lệnh | Tác dụng |
  |---|---|
  | `p` | Pause |
  | `r` | Resume |
  | `s <ms>` | Seek tới offset |
  | `x <permille>` | Đổi tốc độ, 100–100000 |
  | `q` | Dừng |

- Khi kết thúc, CLI in số event theo status và code (`accepted/answer_buffered`, `duplicate/duplicate_event`, `rejected/outside_answer_window`, ...).
- HTTP 503 hoặc `backpressure` được retry tối đa 5 lần với cùng event; cùng `event_id` nên không bị chấm trùng.

## Fixture JSONL

Mỗi dòng là một PlatformEvent. Offset phát lại lấy từ `local_received_at_monotonic_ms` gốc, tương đối với dòng đầu, và không được giảm. Giới hạn 16 KiB mỗi dòng, 100.000 event. Engine thay `occurred_at`/`local_received_at_monotonic_ms` bằng clock của worker khi nhận.

## Kịch bản có seed

File JSON (`deny_unknown_fields`):

| Field | Ý nghĩa |
|---|---|
| `seed` | Cùng seed sinh cùng event sequence (SplitMix64 tự chứa) |
| `users` | 1–10.000 user `sim-user-NNNNN` |
| `comments` | Số comment rải đều trong `duration_ms` |
| `correct_answers` | Đáp án đúng; được gửi kèm biến thể hoa/thường và khoảng trắng |
| `wrong_answers` | Đáp án sai |
| `correct_permille`, `spam_permille` | Tỷ lệ (phần nghìn) comment đúng và spam |
| `duplicate_permille` | Tỷ lệ gửi lại nguyên vẹn một event trước đó, như connector reconnect |
| `burst` | `{comments, window_ms}`: comment dồn vào cuối kịch bản |
| `platform`, `room_id` | Mặc định `simulator`, `sim-room-1` |

Mỗi session của Local API nhận một nguồn (platform, room) cho mỗi nền tảng; Simulator dùng một phòng.

## Kiểm thử

- 11 unit test:
  - PRNG: giá trị tham chiếu của SplitMix64.
  - Fixture: offset, round-trip, lỗi có số dòng.
  - Player: tốc độ, pause/resume/seek.
  - Generator: cùng seed thì giống nhau, khác seed thì khác; burst nằm cuối; đủ loại comment; có duplicate; validation.
  - Summary và parse lệnh điều khiển.
- 1 test end-to-end với Local API + Engine + SQLite thật: kịch bản 1.200 event (burst 1.000), mọi event được ingest, `duplicate` đúng bằng số event trùng, không có reject hay backpressure, sau complete chỉ người đúng có điểm.

Dữ liệu đo: debug build trong Docker gửi tuần tự khoảng 100 event/giây qua HTTP. Load test có mục tiêu thuộc 15.03.

## Tài liệu liên quan

- [Module plan](./PLAN.md)
- [Local API event ingress](../../crates/local-api/README.md)
- [Platform Event contract](../../contracts/plans/01-platform-event.md)
