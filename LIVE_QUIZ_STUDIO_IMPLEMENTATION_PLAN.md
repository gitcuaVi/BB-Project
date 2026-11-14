# Kế hoạch triển khai Live Quiz Studio

> Phiên bản tài liệu: 1.0  
> Ngày lập: 2026-11-14  
> Trạng thái: Kiến trúc mục tiêu để triển khai production  
> Mô hình: Ứng dụng local điều khiển game và OBS, kết hợp kho nội dung cloud

## 1. Tóm tắt sản phẩm

Live Quiz Studio là ứng dụng Windows chạy trên máy của người livestream. Ứng dụng nhận bình luận từ nền tảng livestream, hiển thị câu hỏi dạng overlay trong OBS, chấm đáp án chính xác, tìm người trả lời đúng nhanh nhất, cập nhật bảng xếp hạng và phát giọng đọc công bố kết quả.

Người xem không phải cài ứng dụng và không phải truy cập website riêng. Họ xem, trả lời và tặng quà trực tiếp trong TikTok LIVE, YouTube Live hoặc nền tảng được hỗ trợ.

Luồng tổng quát:

```text
Người xem bình luận trên nền tảng
               │
               ▼
       Platform Connector
               │
               ▼
   Rust Local Game Engine
   ├── ghi nhận thời gian
   ├── chấm đáp án
   ├── tìm người nhanh nhất
   ├── tính bảng xếp hạng
   └── tạo kết quả vòng chơi
               │
       ┌───────┴────────┐
       ▼                ▼
 React OBS Overlay   Voice Runtime
       │                │
       └───────┬────────┘
               ▼
          OBS Studio
               │
               ▼
      TikTok/YouTube LIVE
```

## 2. Mục tiêu sản phẩm

### 2.1. Mục tiêu bắt buộc

- Người điều khiển chọn bộ trò chơi có sẵn từ kho nội dung.
- OBS hiển thị câu hỏi theo tỷ lệ dọc 9:16.
- Ứng dụng nhận bình luận theo thời gian thực từ connector của nền tảng.
- Đáp án dạng ô chữ phải khớp chính xác 100% sau chuẩn hóa tối thiểu.
- Hệ thống xác định người trả lời đúng nhanh nhất bằng thời gian máy local nhận sự kiện.
- Hệ thống hiển thị số người trả lời đúng và tổng số người tham gia.
- Hệ thống công bố đáp án, người nhanh nhất và số người đúng bằng giọng nói.
- Có bảng xếp hạng theo phiên live.
- Có thể chạy game liên tục ngay cả khi cloud tạm thời mất kết nối.
- Có cơ chế chống xử lý trùng bình luận và trùng sự kiện.
- Có nhật ký để kiểm tra lại kết quả khi có tranh chấp.

### 2.2. Mục tiêu kinh doanh

- Tăng thời gian người xem ở lại buổi live.
- Khuyến khích bình luận, thả tim và tặng quà.
- Cho phép tạo nhiều chủ đề: tiếng Anh, đố vui, âm nhạc, địa lý, lịch sử và kiến thức tổng hợp.
- Bán gói nội dung, giao diện, giọng đọc hoặc thuê bao Pro.
- Cho phép nhiều streamer sử dụng cùng một kho nội dung trung tâm.

### 2.3. Ngoài phạm vi

- Không tự xây hạ tầng phân phối video tới hàng nghìn người xem.
- Không thay thế OBS hoặc TikTok LIVE Studio.
- Không dùng AI để quyết định đáp án đúng hay người nhanh nhất.
- Không tự động quy đổi quà tặng thành tiền thưởng cho người chơi trong phiên bản đầu.
- Không phụ thuộc vào scraping giao diện hoặc OCR màn hình để lấy bình luận.

## 3. Nguyên tắc kiến trúc

1. **Local-first:** Vòng chơi, timer, đáp án và bảng điểm hoạt động trên máy livestream.
2. **Server-authoritative:** Game Engine là nguồn quyết định duy nhất về thời gian và kết quả.
3. **Deterministic scoring:** Cùng một đầu vào luôn tạo cùng một kết quả.
4. **Cloud không nằm trên đường chấm:** Mất cloud không làm dừng vòng đang chơi.
5. **Connector có thể thay thế:** Mỗi nền tảng được đóng gói sau một interface chung.
6. **Không hard-code model AI:** Model, voice và tham số audio nằm trong cấu hình có version.
7. **Secrets không vào frontend:** API key và token nền tảng chỉ tồn tại trong vùng tin cậy.
8. **OBS là đầu ra media:** Overlay và giọng đọc được đưa vào OBS, không phát riêng tới từng người xem.
9. **Có fallback:** Lỗi giọng AI không được làm treo game.
10. **Hợp đồng dữ liệu có version:** Mọi message và snapshot đều có `schema_version`.

## 4. Công nghệ được chọn

| Thành phần | Công nghệ | Trách nhiệm |
|---|---|---|
| Desktop shell | Tauri | Đóng gói ứng dụng Windows, quản lý vòng đời process và quyền local |
| Control UI | React + TypeScript | Màn hình điều khiển cho streamer |
| OBS Overlay | React + TypeScript | Render câu hỏi, timer, chat, leaderboard và hiệu ứng |
| Local Game Engine | Rust | Nhận sự kiện, quản lý state machine, chấm điểm và WebSocket local |
| Local HTTP server | Rust/Axum | Phục vụ overlay và API nội bộ tại `127.0.0.1` |
| Local database | SQLite | Cache nội dung, cấu hình, lịch sử phiên và snapshot |
| Cloud Core API | Laravel/PHP | Tài khoản, kho nội dung, bản quyền, đồng bộ và quản trị |
| Cloud database | PostgreSQL | Nguồn dữ liệu dài hạn của cloud |
| Voice integration | TypeScript runtime hoặc Rust adapter | Kết nối OpenAI Realtime và stream audio |
| Live output | OBS Studio | Trộn overlay, camera, micro và âm thanh AI |
| Object storage | S3-compatible | Ảnh bìa, hình câu hỏi, âm thanh và tài nguyên giao diện |
| Contracts | OpenAPI + JSON Schema | Đồng bộ kiểu dữ liệu giữa local, overlay và cloud |

Không đưa Redis, NATS, Kafka hoặc Kubernetes vào máy người dùng. Những thành phần này chỉ được cân nhắc cho cloud khi tải thực tế yêu cầu, không phải dependency của local runtime.

## 5. Kiến trúc hệ thống

### 5.1. Local Runtime

```text
┌─────────────────────────────────────────────────────────────┐
│ Live Quiz Studio                                            │
│                                                             │
│  ┌──────────────────┐        ┌───────────────────────────┐   │
│  │ Tauri Control UI │◄──────►│ Rust Game Engine          │   │
│  │ React/TypeScript │        │ - State machine           │   │
│  └──────────────────┘        │ - Scoring                │   │
│                              │ - Leaderboard            │   │
│  ┌──────────────────┐        │ - Connector manager      │   │
│  │ OBS Overlay      │◄──────►│ - Voice coordinator      │   │
│  │ localhost        │  WS    │ - Local API              │   │
│  └──────────────────┘        └────────────┬──────────────┘   │
│                                           │                  │
│                                      ┌────▼────┐             │
│                                      │ SQLite  │             │
│                                      └─────────┘             │
└─────────────────────────────────────────────────────────────┘
                  │                          │
                  ▼                          ▼
            Platform API                OpenAI API
```

### 5.2. Cloud Control Plane

```text
Live Quiz Studio
      │ HTTPS + JWT
      ▼
Laravel Core API
├── tài khoản và thiết bị
├── giấy phép sử dụng
├── catalog chủ đề
├── bộ trò chơi và câu hỏi
├── phiên bản nội dung
├── thống kê phiên live
└── quản trị
      │
      ├── PostgreSQL
      └── S3-compatible storage
```

### 5.3. Ranh giới trách nhiệm

| Dữ liệu/quyết định | Nguồn chịu trách nhiệm |
|---|---|
| Nội dung bộ câu hỏi | Cloud Core API |
| Bản sao nội dung dùng khi live | SQLite local |
| Trạng thái vòng hiện tại | Rust Game Engine |
| Thời điểm nhận đáp án | Rust Game Engine |
| Đúng/sai và người nhanh nhất | Rust Game Engine |
| Hình ảnh hiển thị | React Overlay |
| Audio công bố | Voice Runtime |
| Truyền video ra công chúng | OBS + nền tảng livestream |
| Báo cáo dài hạn | Cloud Core API |

## 6. Các module local

### 6.1. Desktop Shell

Trách nhiệm:

- Khởi động và dừng Rust runtime.
- Kiểm tra cổng local trước khi bind.
- Mở màn hình điều khiển.
- Lưu cấu hình không nhạy cảm.
- Truy cập credential vault của Windows cho secrets.
- Kiểm tra phiên bản ứng dụng và cập nhật có chữ ký.
- Hiển thị trạng thái OBS, connector, cloud và OpenAI.

Yêu cầu:

- Chỉ bind local API vào `127.0.0.1` theo mặc định.
- Không cho website bên ngoài gọi API điều khiển.
- Mỗi lần chạy tạo một local session token ngẫu nhiên.
- Overlay URL chứa token ngắn hạn hoặc thực hiện handshake với OBS Browser Source.

### 6.2. Game Engine

Trách nhiệm:

- Tải bộ câu hỏi đã đồng bộ.
- Quản lý phiên live và vòng chơi.
- Nhận `PlatformEvent` từ connector.
- Lọc comment theo cửa sổ thời gian.
- Chuẩn hóa và chấm đáp án.
- Loại sự kiện trùng.
- Tính bảng xếp hạng.
- Phát snapshot và delta tới overlay.
- Yêu cầu Voice Runtime đọc kết quả.
- Ghi event log và snapshot vào SQLite.

Không được:

- Gọi AI để chấm đúng/sai.
- Tin timestamp từ trình duyệt người xem.
- Tin dữ liệu điểm gửi từ overlay.
- Cho UI tự chuyển trạng thái vòng chơi mà không qua command hợp lệ.

### 6.3. Platform Connector

Interface logic:

```text
connect(credentials, live_reference)
disconnect()
health()
subscribe(handler)
normalize(raw_event) -> PlatformEvent
resume(cursor)
```

`PlatformEvent` chuẩn:

```json
{
  "schema_version": 1,
  "event_id": "platform-message-id",
  "platform": "youtube",
  "room_id": "live-room-id",
  "event_type": "comment",
  "user": {
    "platform_user_id": "channel-id",
    "display_name": "Kyn",
    "avatar_url": "https://..."
  },
  "content": {
    "text": "lighter"
  },
  "platform_created_at": "2026-11-14T12:00:05.000Z",
  "local_received_at_monotonic_ms": 123456789
}
```

Các event type dự kiến:

- `comment`
- `gift`
- `like_batch`
- `follow`
- `share`
- `join`
- `subscription`
- `connector_status`

Mỗi connector phải có feature flags. Không giả định mọi nền tảng đều cung cấp quà tặng, avatar hoặc timestamp giống nhau.

### 6.4. Local HTTP/WebSocket Server

Endpoint đề xuất:

```text
GET  /health
GET  /overlay
GET  /assets/*
POST /api/session/start
POST /api/session/stop
POST /api/round/prepare
POST /api/round/start
POST /api/round/close
POST /api/round/skip
POST /api/voice/replay
GET  /api/session/snapshot
WS   /ws/control
WS   /ws/overlay
```

Phân quyền:

- Control UI có quyền gửi command.
- Overlay chỉ được nhận state và gửi acknowledgement.
- Connector chỉ đẩy platform event qua interface nội bộ.
- Không chấp nhận command điều khiển từ mạng LAN nếu chưa bật chế độ riêng và xác thực.

### 6.5. OBS Overlay

Canvas mục tiêu:

- Thiết kế chính: 1080 × 1920.
- Safe area: không đặt nội dung quan trọng sát vùng UI TikTok phía trên và dưới.
- Tự co giãn cho 720 × 1280.
- 60 FPS cho animation nhẹ; không yêu cầu animation nặng liên tục.

Các vùng:

```text
┌─────────────────────────────┐
│ Safe area / thương hiệu     │
├─────────────────────────────┤
│ Chủ đề              10 giây │
│ Câu hỏi                     │
│ L  _  G  _  _  _  _        │
│ Thanh thời gian             │
├─────────────────────────────┤
│ Người trả lời / chat chọn lọc│
├─────────────────────────────┤
│ Top người chơi              │
├─────────────────────────────┤
│ Quà tặng và hành động       │
└─────────────────────────────┘
```

Overlay nhận hai loại message:

- `snapshot`: toàn bộ trạng thái, dùng khi mới kết nối hoặc reconnect.
- `delta`: thay đổi nhỏ như timer, comment mới, điểm mới hoặc hiệu ứng.

Nếu overlay reconnect, nó phải hiển thị đúng trạng thái hiện tại mà không cần khởi động lại vòng.

## 7. Mô hình game và dữ liệu câu hỏi

### 7.1. Cấu trúc catalog

```text
Category
└── Game Pack
    ├── metadata
    ├── theme
    └── Questions
```

Ví dụ:

```text
Học tiếng Anh
├── Đồ vật trong nhà
├── Động vật
├── Trường học
├── Nghề nghiệp
└── Động từ thông dụng
```

### 7.2. Schema câu hỏi

```json
{
  "id": "question_uuid",
  "schema_version": 1,
  "type": "exact_word",
  "prompt": "Cái bật lửa tiếng Anh là gì?",
  "answer": "LIGHTER",
  "display_pattern": "L_G____",
  "duration_ms": 10000,
  "base_score": 100,
  "difficulty": "normal",
  "explanation": "Lighter có nghĩa là cái bật lửa.",
  "image_asset_id": null,
  "enabled": true
}
```

Question type ban đầu:

- `exact_word`: một từ/cụm từ phải khớp chính xác.
- `multiple_choice`: A/B/C/D.
- `exact_number`: số phải khớp chính xác theo quy tắc đã cấu hình.
- `image_word`: hình ảnh và đáp án dạng từ chính xác.

Không triển khai câu trả lời ngữ nghĩa tự do trong game cạnh tranh tốc độ.

## 8. Quy tắc chấm đáp án

### 8.1. Chuẩn hóa được phép

Đối với `exact_word`, mặc định chỉ:

1. Loại khoảng trắng đầu và cuối.
2. Chuyển chữ thường thành chữ hoa theo Unicode an toàn (không phụ thuộc locale).
3. Hợp nhất dạng mã hóa Unicode tương đương chuẩn (NFC), để chữ có dấu gõ dạng tổ hợp và dựng sẵn khớp nhau. Không bỏ dấu tiếng Việt.
4. Không xóa khoảng trắng ở giữa (kể cả không gộp hai khoảng trắng liên tiếp).
5. Không bỏ dấu câu, emoji hay ký tự vô hình.
6. Không sửa chính tả.
7. Không bỏ từ thừa.
8. Không dịch nghĩa.
9. Không chấp nhận từ gần nghĩa.

Ví dụ đáp án `LIGHTER`:

| Bình luận | Kết quả | Lý do |
|---|---:|---|
| `lighter` | Đúng | Không phân biệt hoa/thường |
| ` LIGHTER ` | Đúng | Bỏ khoảng trắng hai đầu |
| `a lighter` | Sai | Có từ thừa |
| `lightr` | Sai | Thiếu ký tự |
| `light er` | Sai | Có khoảng trắng ở giữa |
| `bật lửa` | Sai | Không khớp đáp án |
| `đáp án lighter` | Sai | Có nội dung thừa |

Hàm chấm phải có unit test cố định cho Unicode, dấu câu, emoji và chuỗi rỗng.

### 8.2. Cửa sổ nhận đáp án

Mỗi vòng có:

```text
accept_from_monotonic_ms
accept_until_monotonic_ms
```

Một đáp án hợp lệ khi:

```text
accept_from <= local_received_at <= accept_until
```

Không dùng đồng hồ hệ thống có thể nhảy lùi để xếp hạng. Rust runtime sử dụng monotonic clock cho thời gian trong một phiên.

### 8.3. Chính sách nhiều bình luận

Mặc định:

- Mỗi người chỉ được ghi nhận đáp án hợp lệ đầu tiên trong một vòng, xét theo `local_received_at_monotonic_ms` rồi `(platform, event_id)` (không theo thứ tự comment tới).
- Nếu đáp án đầu tiên sai, các bình luận sau không thay đổi kết quả.
- Comment không chuẩn hóa được thành đáp án không tính là một lần trả lời và không mất lượt (ví dụ "haha" ở câu multiple choice, "tám" ở câu exact number). Với exact word, mọi comment không rỗng đều là một lần trả lời.
- Comment ngoài cửa sổ hoặc của vòng khác không tính là lần trả lời.
- Chính sách này được hiển thị rõ cho người xem.
- Có thể tạo rule khác theo từng game pack, nhưng rule phải được khóa trước khi bắt đầu phiên.

Mục đích là ngăn spam toàn bộ từ điển cho tới khi trúng.

### 8.4. Xác định người nhanh nhất

```text
Lấy đáp án đúng duy nhất theo user
→ sắp xếp local_received_at_monotonic_ms tăng dần
→ nếu bằng nhau, sắp xếp event_id ổn định
→ phần tử đầu tiên là người nhanh nhất
```

Kết quả vòng:

```json
{
  "round_id": "round_uuid",
  "answer": "LIGHTER",
  "winner": {
    "platform_user_id": "user_id",
    "display_name": "Kyn",
    "response_time_ms": 2841
  },
  "correct_users_count": 147,
  "unique_participants_count": 395,
  "accepted_comment_count": 421
}
```

### 8.5. Giới hạn công bằng

Khi lấy bình luận từ nền tảng bên thứ ba, kết quả phản ánh **thứ tự sự kiện tới connector**, không thể chứng minh tuyệt đối thứ tự người dùng bấm gửi do độ trễ nền tảng và mạng. Nội dung UI nên dùng cụm “được hệ thống ghi nhận nhanh nhất”.

## 9. State machine vòng chơi

```text
IDLE
  │ prepare
  ▼
PREPARING
  │ assets_ready
  ▼
COUNTDOWN
  │ countdown_finished
  ▼
ACCEPTING_ANSWERS
  │ deadline/manual_close
  ▼
SCORING
  │ result_committed
  ▼
ANNOUNCING
  │ voice_done/voice_timeout
  ▼
SHOWING_RESULT
  │ next
  ├────────────► PREPARING
  └────────────► SESSION_COMPLETED
```

Quy tắc:

- Chỉ Game Engine chuyển state.
- Mỗi command có `command_id` để chống bấm lặp.
- State transition được ghi vào event log trước khi phát tới overlay.
- Voice timeout không được chặn game vô thời hạn.
- Khi ứng dụng khởi động lại, đọc snapshot gần nhất và yêu cầu người điều khiển xác nhận tiếp tục hoặc kết thúc phiên.

## 10. Điểm và bảng xếp hạng

Công thức ban đầu:

```text
correct_score = base_score
speed_bonus = floor(max_bonus × remaining_time / duration)
round_score = correct_score + speed_bonus
```

Ví dụ:

```text
base_score = 100
max_bonus = 50
duration = 10 giây
trả lời sau 2 giây
remaining_time = 8 giây
round_score = 100 + floor(50 × 8/10) = 140
```

Người sai nhận 0 điểm. Mọi phép tính sử dụng integer để tránh sai khác số thực.

Tie-break leaderboard:

1. Tổng điểm cao hơn.
2. Số câu đúng nhiều hơn.
3. Tổng thời gian trả lời đúng thấp hơn.
4. Thời điểm tham gia phiên sớm hơn, lưu bằng thứ tự tham gia (số tăng dần theo thứ tự Engine nhận comment đầu tiên của người đó), không dùng monotonic timestamp, để còn đúng sau khi restore snapshot.
5. Platform user ID để bảo đảm thứ tự ổn định.

Chỉ người đã có ít nhất một câu đúng mới được xếp hạng. Cộng điểm idempotent theo `round_id`, nên replay event log không cộng điểm hai lần.

## 11. Voice Runtime và OpenAI

### 11.1. Vai trò

OpenAI chỉ dùng để tạo giọng nói tự nhiên. Nội dung câu đọc được tạo bằng template deterministic:

```text
Hết giờ! Đáp án chính xác là {answer}.
Xin chúc mừng {winner_name}, người được hệ thống ghi nhận trả lời đúng nhanh nhất trong {seconds} giây.
Có {correct_count} người trả lời đúng!
```

Không gửi toàn bộ danh sách bình luận cho OpenAI.

### 11.2. Luồng audio

```text
RoundResult committed
→ làm sạch tên người thắng
→ dựng announcement text
→ yêu cầu OpenAI tạo audio
→ nhận audio chunks
→ đẩy chunks tới overlay/audio player
→ OBS thu audio Browser Source
→ phát voice_done
```

Theo OpenAI Docs, kết nối Realtime server-to-server qua WebSocket nhận audio trong các event `response.output_audio.delta`; `response.done` không chứa toàn bộ audio bytes. Thiết kế Voice Runtime phải buffer/queue đúng các delta và không chờ lấy audio từ event kết thúc.

Tài liệu tham khảo: <https://developers.openai.com/api/docs/guides/realtime-conversations>

### 11.3. Xử lý tên người dùng

Pipeline:

1. Loại ký tự điều khiển và markup.
2. Giới hạn độ dài tên được đọc.
3. Loại URL, số điện thoại và nội dung quảng cáo.
4. Kiểm tra từ cấm.
5. Chuyển `_` và dấu phân cách thành khoảng nghỉ hợp lý.
6. Nếu tên không an toàn, dùng “người chơi có mã {short_id}”.

### 11.4. Fallback

Thứ tự fallback:

1. OpenAI Realtime streaming.
2. Text-to-speech cục bộ của hệ điều hành.
3. Các audio clip dựng sẵn cộng với hiển thị tên trên màn hình.
4. Bỏ voice sau timeout nhưng vẫn hiển thị kết quả và chuyển vòng.

Timeout và fallback là yêu cầu production, không phải giải pháp tạm thời.

### 11.5. Bảo mật API key

- Không đặt OpenAI API key trong React bundle.
- Lưu bằng Windows Credential Manager hoặc secret vault tương đương.
- Chỉ Rust/Voice Runtime đọc secret.
- Log không ghi Authorization header hoặc nội dung secret.
- Có hạn mức chi tiêu theo ngày và circuit breaker khi lỗi liên tục.
- Hiển thị rõ cho người xem rằng giọng nói được tạo bởi AI.

## 12. Tích hợp OBS

### 12.1. Browser Source

URL mặc định:

```text
http://127.0.0.1:17860/overlay?token={ephemeral_token}
```

Cấu hình khuyến nghị:

```text
Width: 1080
Height: 1920
FPS: 60
Control audio via OBS: Enabled
Refresh browser when scene becomes active: Disabled
Shutdown source when not visible: Disabled
```

Không shutdown Browser Source khi ẩn vì sẽ làm mất WebSocket và audio queue.

### 12.2. Scene đề xuất

```text
Scene: Live Quiz
├── Background/video loop
├── Camera MC (optional)
├── Browser Source: Live Quiz Overlay
├── Branding overlay
├── Microphone
└── Music bed
```

Voice AI phải duck nhạc nền hoặc gửi tín hiệu để OBS giảm âm lượng nhạc trong lúc công bố.

### 12.3. OBS WebSocket

Tích hợp OBS WebSocket là tùy chọn chính thức của sản phẩm để:

- Kiểm tra OBS đang chạy.
- Chuyển scene.
- Bật/tắt nguồn overlay.
- Điều chỉnh ducking.
- Bắt đầu/dừng recording nếu người dùng cho phép.

Không tự động bắt đầu livestream nếu chưa có xác nhận rõ ràng của người điều khiển.

## 13. Tích hợp nền tảng

### 13.1. YouTube Live

YouTube cung cấp `liveChatMessages.streamList` để nhận live chat bằng server-streaming với độ trễ thấp. Connector phải hỗ trợ OAuth, resume token, reconnect và quota handling.

Tài liệu: <https://developers.google.com/youtube/data/live/reference/rest/v3/liveChatMessages/streamList>

Tiêu chí connector:

- Nhận được text message và author ID.
- Deduplicate bằng message ID.
- Reconnect không làm xử lý lại message cũ.
- Hiển thị trạng thái quota/authentication.
- Không dùng tên hiển thị làm định danh người chơi.

### 13.2. TikTok LIVE

Tại thời điểm lập tài liệu, chưa khóa được một API công khai phổ thông trong tài liệu TikTok để ứng dụng thương mại bên ngoài nhận bình luận LIVE realtime. Vì vậy TikTok connector là một hạng mục phụ thuộc quyền truy cập nền tảng.

Quy tắc triển khai:

- Ưu tiên API/SDK chính thức hoặc chương trình đối tác.
- Không gắn chặt Game Engine với một thư viện không chính thức.
- Đặt toàn bộ logic TikTok trong connector riêng có feature flag.
- Connector không được phép lấy cookie hoặc credential người dùng theo cách không an toàn.
- Trước khi phát hành thương mại phải hoàn thành kiểm tra điều khoản và quy trình app review.
- Nếu chưa có quyền phù hợp, UI phải ghi rõ connector thử nghiệm và không bật mặc định.

Tài liệu quy trình review: <https://developers.tiktok.com/docs/en/our-guidelines-developer-guidelines>

### 13.3. Connector certification checklist

- Có tài liệu nguồn API và điều khoản sử dụng.
- Token được lưu an toàn.
- Có reconnect/backoff.
- Có rate-limit handling.
- Có deduplication.
- Có fixture test với event đã ghi lại.
- Có health state: `connected`, `degraded`, `reconnecting`, `unauthorized`, `unsupported`.
- Có kill switch từ cấu hình nếu nền tảng thay đổi.

## 14. Dữ liệu local

Các bảng SQLite đề xuất:

```text
app_settings
cloud_accounts
devices
content_packages
game_packs
questions
live_sessions
rounds
platform_events
answers
round_results
leaderboard_entries
voice_jobs
event_log
snapshots
sync_checkpoints
```

Nguyên tắc:

- `platform_events` có unique index theo `(platform, event_id)`.
- `answers` có index theo `(round_id, platform_user_id)`.
- Event log append-only trong thời gian phiên chạy.
- Dữ liệu nhạy cảm không lưu plaintext trong SQLite.
- Có retention policy để xóa raw chat sau thời gian cấu hình.
- Báo cáo cloud chỉ chứa dữ liệu cần thiết và có sự đồng ý phù hợp.

## 15. Cloud Core API

### 15.1. Module Laravel

- Identity và device activation.
- Role/permission.
- Content catalog.
- Game pack authoring.
- Versioning và publishing.
- Asset management.
- Subscription và entitlement.
- Studio sync.
- Session summary ingestion.
- Admin audit.

### 15.2. Content versioning

Mỗi game pack có:

```text
draft_version
published_version
checksum
published_at
minimum_studio_version
```

Ứng dụng local chỉ dùng version đã publish. Khi bắt đầu phiên, version được pin cho toàn bộ phiên; không cập nhật bộ câu hỏi giữa phiên.

### 15.3. Đồng bộ

```text
Studio gửi last_sync_cursor
→ Cloud trả manifest thay đổi
→ Studio tải asset/question package
→ kiểm tra checksum và chữ ký
→ ghi transaction vào SQLite
→ đánh dấu package ready
```

Nếu sync lỗi, version cũ vẫn nguyên vẹn và dùng được.

## 16. Bảo mật

- Ký binary và update package.
- Chỉ tải update qua HTTPS.
- Kiểm tra checksum và signature của content package.
- Mã hóa token nền tảng bằng credential vault.
- Local server chỉ bind loopback.
- CORS deny-by-default.
- WebSocket yêu cầu session token.
- Validate toàn bộ message theo schema.
- Giới hạn kích thước comment và tần suất event.
- Escape mọi text trước khi render overlay.
- Không cho tên người dùng chèn HTML/CSS/JS.
- Redact secrets và PII trong log.
- Có nút xóa dữ liệu local và thu hồi token.
- Có audit log cho thao tác sửa/xuất bản câu hỏi.

## 17. Quan sát và chẩn đoán

Local diagnostics:

- FPS overlay.
- Số WebSocket client.
- Connector latency.
- Số event nhận/giây.
- Số event bị trùng.
- Queue voice hiện tại.
- Thời gian tạo audio.
- Số lần fallback TTS.
- SQLite write latency.
- CPU/RAM của runtime.

Mỗi phiên có correlation ID. Người dùng có thể xuất một support bundle đã loại secrets gồm:

```text
app version
OS version
connector health
OBS status
sanitized logs
session state transitions
error codes
```

Không tự động upload raw comment nếu chưa được người dùng đồng ý.

## 18. Kiểm thử

### 18.1. Unit test

- Chuẩn hóa đáp án.
- Exact matching.
- Cửa sổ thời gian.
- Deduplication.
- Một user gửi nhiều câu.
- Tie-break.
- Công thức điểm.
- State transitions.
- Username sanitization.
- Voice announcement template.

### 18.2. Property-based test cho Rust

- Scoring không panic với mọi Unicode input.
- Cùng event log luôn cho cùng kết quả.
- Điểm không âm và không overflow.
- Replaying event log không tạo thêm người chiến thắng.
- Deduplication luôn idempotent.

### 18.3. Integration test

- Connector fixture → Game Engine → Overlay.
- Game Engine → Voice Runtime → audio player.
- Restart giữa vòng và khôi phục snapshot.
- Cloud sync bị ngắt giữa chừng.
- OBS Browser Source reconnect.
- OpenAI timeout và fallback.
- Token hết hạn trong khi live.

### 18.4. Load test

Kịch bản tối thiểu:

- 100 event/giây trong 60 giây.
- Burst 1.000 comment trong 2 giây cuối.
- 10.000 người chơi duy nhất trong một phiên mô phỏng.
- Connector reconnect và replay 5.000 event.
- Overlay chạy liên tục 4 giờ không tăng RAM bất thường.

Mục tiêu ban đầu:

- P95 xử lý comment nội bộ dưới 50 ms trên máy mục tiêu.
- Không mất event sau khi connector đã xác nhận nhận.
- Kết quả vòng được commit dưới 250 ms sau deadline, không tính voice.
- Overlay nhận kết quả dưới 100 ms sau khi commit trên cùng máy.

Các con số phải được xác minh bằng benchmark trên máy Windows thực tế.

## 19. Trải nghiệm người điều khiển

### 19.1. Onboarding

1. Cài Live Quiz Studio.
2. Đăng nhập tài khoản.
3. Kết nối nền tảng được hỗ trợ.
4. Kiểm tra OpenAI key hoặc gói voice.
5. Cài/kiểm tra OBS.
6. Tự động tạo Browser Source hoặc cung cấp URL.
7. Chạy test overlay.
8. Chạy test âm thanh.
9. Chọn bộ trò chơi.
10. Bắt đầu phiên.

### 19.2. Preflight checklist

- Connector đã kết nối.
- Đúng phòng LIVE.
- OBS đang chạy.
- Overlay đang hiển thị.
- Audio AI nghe được trong OBS monitor.
- Bộ câu hỏi đã tải đầy đủ.
- Đồng hồ hệ thống hợp lệ.
- Có phương án voice fallback.
- Không có vòng cũ đang dang dở.

Không cho bấm “Bắt đầu” nếu thiếu thành phần bắt buộc; thành phần không bắt buộc phải có cảnh báo rõ ràng.

### 19.3. Màn hình điều khiển

- Preview overlay.
- Câu hiện tại và câu tiếp theo.
- Start/pause/close/skip.
- Connector status.
- Voice status.
- Số người tham gia.
- Tỷ lệ đúng.
- Top leaderboard.
- Event log rút gọn.
- Nút emergency stop audio/effects.

## 20. Cấu trúc monorepo

```text
BB-Project/
├── apps/
│   ├── studio/
│   │   ├── src/                  # React control UI
│   │   └── src-tauri/            # Tauri desktop shell
│   └── overlay/
│       └── src/                  # OBS browser overlay
├── crates/
│   ├── domain/                   # Entity, rules, scoring
│   ├── game-engine/              # State machine
│   ├── local-api/                # Axum HTTP/WebSocket
│   ├── persistence-sqlite/       # Repository implementations
│   ├── connector-core/           # Platform connector traits
│   ├── connector-youtube/
│   ├── connector-tiktok/         # Chỉ bật khi có phương thức hợp lệ
│   ├── voice-runtime/
│   └── obs-integration/
├── services/
│   └── core-api/                 # Laravel cloud
├── packages/
│   ├── ui/
│   ├── contracts-ts/
│   └── theme-sdk/
├── contracts/
│   ├── openapi/
│   ├── json-schema/
│   └── events/
├── infrastructure/
│   ├── docker/
│   ├── cloud/
│   └── observability/
├── tests/
│   ├── fixtures/
│   ├── integration/
│   └── load/
└── docs/
```

## 21. Lộ trình triển khai

Các giai đoạn dưới đây dùng đúng stack production từ đầu. Giai đoạn sau mở rộng tính năng, không thay Game Engine hoặc viết lại kiến trúc.

### Giai đoạn 0 — Khóa hợp đồng và nền tảng dự án

Kết quả:

- Monorepo và CI.
- Coding standards cho Rust, TypeScript và PHP.
- OpenAPI/JSON Schema version 1.
- Domain model và state machine được review.
- Threat model ban đầu.
- Fixture platform event chuẩn.

Tiêu chí hoàn thành:

- CI chạy lint, unit test và schema validation.
- TypeScript và Rust cùng đọc được fixture message.
- Có Architecture Decision Records cho các quyết định chính.

### Giai đoạn 1 — Rust Game Engine

Kết quả:

- Session/round state machine.
- Exact answer matching.
- Deduplication.
- Leaderboard.
- Event log và snapshot.
- Replay engine.
- Simulator phát comment giả.

Tiêu chí hoàn thành:

- Unit/property tests đạt toàn bộ rule chấm.
- Restart và replay tạo đúng cùng kết quả.
- Load test đạt mục tiêu nội bộ đã định.

### Giai đoạn 2 — Tauri Control UI và OBS Overlay

Kết quả:

- Desktop app Windows.
- Local HTTP/WebSocket server.
- Control panel.
- Overlay 1080 × 1920.
- Timer và leaderboard.
- OBS setup wizard.

Tiêu chí hoàn thành:

- OBS mở overlay ổn định ít nhất 4 giờ.
- Reconnect overlay không mất state.
- Control UI không thể gửi transition không hợp lệ.

### Giai đoạn 3 — YouTube Connector

Kết quả:

- OAuth.
- Chọn live room.
- Streaming chat.
- Resume/reconnect.
- Deduplication và fixture tests.

Tiêu chí hoàn thành:

- Một buổi live thử nghiệm nhận comment liên tục.
- Mất mạng ngắn và reconnect không chấm trùng.
- Token hết hạn có hướng dẫn phục hồi rõ ràng.

### Giai đoạn 4 — Voice Runtime

Kết quả:

- Announcement templates.
- OpenAI Realtime connection.
- Audio chunk queue.
- Phát audio qua overlay/OBS.
- Username sanitization.
- Local TTS fallback.

Tiêu chí hoàn thành:

- Voice không chặn state machine khi lỗi.
- Không đọc URL/từ cấm từ username.
- OBS nhận audio ổn định và không phát trùng.
- Có disclosure giọng AI trong overlay/cấu hình buổi live.

### Giai đoạn 5 — Cloud Core và kho nội dung

Kết quả:

- Laravel authentication và device activation.
- Category/game pack/question CRUD.
- Draft/publish/versioning.
- Signed content packages.
- Local sync và offline cache.
- Session summary upload.

Tiêu chí hoàn thành:

- Pack đã publish tải xuống và xác minh checksum.
- Sync lỗi không phá version đang dùng.
- Phiên live pin đúng content version.

### Giai đoạn 6 — TikTok feasibility và connector

Điều kiện bắt đầu:

- Có phương thức truy cập dữ liệu LIVE hợp lệ cho mục đích thương mại.
- Hoàn thành review điều khoản và bảo mật credential.

Kết quả nếu đủ điều kiện:

- Connector cô lập theo interface chung.
- Comment/gift/follow mapping.
- Feature flags theo quyền thực tế.
- Certification checklist.

Nếu chưa đủ điều kiện, không đưa connector không chính thức vào bản production mặc định.

### Giai đoạn 7 — Production hardening

Kết quả:

- Signed installer và auto-update.
- Crash recovery.
- Support bundle.
- Privacy controls và retention.
- Rate limiting.
- Load/endurance tests.
- Monitoring cloud.
- Backup/restore.

Tiêu chí hoàn thành:

- Không có lỗi bảo mật mức nghiêm trọng còn mở.
- Hoàn thành buổi soak test nhiều giờ.
- Có runbook cho connector outage, OpenAI outage và cloud outage.

## 22. Rủi ro và biện pháp

| Rủi ro | Ảnh hưởng | Biện pháp |
|---|---|---|
| Không có quyền TikTok LIVE comment phù hợp | Không thể phát hành connector chính thức | Tách connector, ưu tiên YouTube, làm việc với TikTok/đối tác |
| Nền tảng gửi comment trễ | Tranh cãi người nhanh nhất | Công bố “được hệ thống ghi nhận nhanh nhất”, lưu timestamp và event ID |
| OpenAI lỗi hoặc chậm | Không có giọng công bố | Local TTS fallback và timeout |
| OBS reload Browser Source | Mất overlay/audio tạm thời | Snapshot reconnect và audio job idempotency |
| Spam bình luận | CPU/UI quá tải | Rate limit, first-answer policy, bounded queues |
| Username độc hại | Voice đọc nội dung xấu | Sanitization, moderation rule và fallback short ID |
| Mất điện/crash | Mất phiên đang chạy | Event log, snapshot và recovery workflow |
| Cloud mất kết nối | Không tải nội dung mới | Cache package đã ký trong SQLite |
| Lộ API key | Chi phí và bảo mật | Credential vault, redaction, spend limit và revoke flow |
| Update làm hỏng nội dung | Không thể live | Signed version, transaction update và rollback package |

## 23. Chỉ số thành công

Kỹ thuật:

- Tỷ lệ phiên không crash.
- P95 comment processing latency.
- Connector reconnect success rate.
- Voice generation success/fallback rate.
- Overlay uptime.
- Số event trùng đã loại.

Sản phẩm:

- Người xem duy nhất tham gia mỗi phiên.
- Bình luận/người xem/phút.
- Tỷ lệ người trả lời ít nhất một câu.
- Tỷ lệ người quay lại trong cùng phiên.
- Thời gian xem trung bình.
- Số vòng hoàn thành mỗi phiên.
- Tỷ lệ chuyển đổi sang gói Pro.

## 24. Definition of Done cho phiên bản phát hành đầu tiên

Phiên bản đầu tiên chỉ được xem là hoàn thành khi:

- Cài được bằng signed Windows installer.
- Điều khiển được toàn bộ phiên từ desktop app.
- OBS hiển thị overlay ổn định.
- YouTube connector chính thức hoạt động.
- Exact matching đúng theo test matrix.
- Xác định và đọc tên người nhanh nhất.
- Hiển thị số người đúng và leaderboard.
- OpenAI voice có fallback local.
- Restart có thể khôi phục hoặc kết thúc phiên an toàn.
- Kho nội dung cloud có versioning và offline cache.
- Có log, support bundle và tài liệu vận hành.
- Hoàn thành security review và load test.

## 25. Công việc cần thực hiện ngay

1. Tạo monorepo theo cấu trúc ở mục 20.
2. Viết ADR cho local-first, Rust Game Engine, Tauri và OBS Browser Source.
3. Định nghĩa JSON Schema cho `PlatformEvent`, `GameCommand`, `GameSnapshot` và `OverlayDelta`.
4. Viết Rust domain crate với state machine và exact matching.
5. Tạo platform event simulator để phát triển không phụ thuộc livestream thật.
6. Tạo overlay khung 1080 × 1920 và WebSocket snapshot protocol.
7. Tạo SQLite schema và migration đầu tiên.
8. Làm YouTube connector bằng API chính thức.
9. Làm Voice Runtime với audio queue và fallback.
10. Sau khi local loop hoàn chỉnh mới kết nối Laravel cloud catalog, nhưng không thay đổi domain contracts.

## 26. Quyết định đã khóa

- Sản phẩm chính là ứng dụng local, không phải website tự truyền livestream.
- OBS chịu trách nhiệm trộn và phát video.
- Rust chịu trách nhiệm chấm và realtime game.
- React/TypeScript chịu trách nhiệm control UI và overlay.
- Laravel chịu trách nhiệm cloud control plane và kho nội dung.
- SQLite là local persistence; PostgreSQL là cloud persistence.
- AI không chấm đáp án.
- Exact-word chỉ chấp nhận khớp chính xác sau trim và case normalization.
- Giọng đọc được tạo một lần trên máy livestream và phát vào OBS.
- Mọi platform integration nằm sau connector interface.
- Không phát hành TikTok connector thương mại nếu chưa xác nhận quyền truy cập hợp lệ.

## Tài liệu liên quan

- [Chỉ mục triển khai](./IMPLEMENTATION_INDEX.md)
- [Chỉ mục tài liệu](./docs/README.md)
- [Quan hệ module](./docs/architecture/MODULE_DEPENDENCIES.md)
- [Luồng chức năng](./docs/architecture/FUNCTIONAL_FLOWS.md)
