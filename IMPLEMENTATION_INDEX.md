# Chỉ mục triển khai Live Quiz Studio

Tài liệu này là điểm bắt đầu cho toàn bộ quá trình code. Kiến trúc tổng nằm tại [LIVE_QUIZ_STUDIO_IMPLEMENTATION_PLAN.md](./LIVE_QUIZ_STUDIO_IMPLEMENTATION_PLAN.md).

## Quy tắc thực hiện

1. Thực hiện theo thứ tự dependency bên dưới.
2. Không bắt đầu plan kế tiếp khi tiêu chí nghiệm thu của plan hiện tại chưa đạt.
3. Mỗi commit chỉ nên hoàn thành một work package.
4. Mọi thay đổi contract phải cập nhật schema, fixture và consumer tests trước.
5. Mỗi module phải có unit test; tích hợp liên module nằm trong `tests/`.
6. Không đưa TikTok hoặc Facebook connector vào production nếu chưa có phương thức truy cập hợp lệ.

## Trạng thái

- `[ ]` Chưa bắt đầu
- `[~]` Đang thực hiện
- `[x]` Hoàn thành và đã nghiệm thu
- `[!]` Bị chặn, phải ghi lý do trong plan tương ứng

## Thứ tự triển khai bắt buộc

| Thứ tự | Module | Plan | Phụ thuộc |
|---:|---|---|---|
| 00 `[x]` | Contracts (00.05 audio/ACK và 00.06 voice mute control hoàn tất) | [contracts/PLAN.md](./contracts/PLAN.md) | Không |
| 01 `[x]` | Rust Domain | [crates/domain/PLAN.md](./crates/domain/PLAN.md) | Contracts |
| 02 `[x]` | SQLite Persistence (02.01–02.04 hoàn tất) | [crates/persistence-sqlite/PLAN.md](./crates/persistence-sqlite/PLAN.md) | Domain |
| 03 `[x]` | Game Engine (03.01–03.08 hoàn tất; durable cancel/replay, nhiều voice job mỗi round và nhiều nền tảng trong một phiên) | [crates/game-engine/PLAN.md](./crates/game-engine/PLAN.md) | Domain, Persistence, Connector Core |
| 04 `[x]` | Connector Core | [crates/connector-core/PLAN.md](./crates/connector-core/PLAN.md) | Contracts, Domain |
| 05 `[x]` | Local API (05.01–05.05, ingress, durable replay/cancel và emergency voice mute hoàn tất) | [crates/local-api/PLAN.md](./crates/local-api/PLAN.md) | Game Engine, Contracts |
| 06 `[x]` | Event Simulator (06.01–06.03 hoàn tất) | [tools/event-simulator/PLAN.md](./tools/event-simulator/PLAN.md) | Contracts, Local API |
| 07 `[x]` | OBS Overlay (Chromium E2E, OBS Browser Source ở hai độ phân giải và soak 4 giờ đạt; giao diện, font đóng gói và cỡ chữ theo chỗ trống 07.06) | [apps/overlay/PLAN.md](./apps/overlay/PLAN.md) | Contracts, Local API |
| 08 `[~]` | Studio Desktop (08.01 đạt, 08.02a–d preflight và kích hoạt thiết bị, 08.02e–p gói Cloud và offline, 08.02q–t kiểm OBS, 08.02u–x hồ sơ Simulator, kiểm CLI, điều khiển phiên và chạy vòng từ Studio, 08.03a–d xem trước Overlay, điều khiển vòng, bảng xếp hạng, điều khiển giọng đọc và xác nhận hành động phá hủy; 08.04a kho secret và quản lý khóa OpenAI; 08.04a–d settings và secrets hoàn tất; giao diện bốn màn hình, tình trạng chung và bố cục theo cửa sổ 08.07; còn kết nối platform chờ 09) | [apps/studio/PLAN.md](./apps/studio/PLAN.md) | Local API, Overlay |
| 09 `[~]` | YouTube Connector (09.01a giao thức OAuth PKCE, 09.01b Studio kết nối và ngắt kết nối kênh, 09.02 liệt kê và chọn buổi live, 09.03 transport polling, vòng chạy, backoff và quota, 09.05 đọc chat vào Engine và nút Bắt đầu, Dừng trong Studio, 09.04a mapping, resume và reconnect kiểm bằng fixture; chưa thử với Google và YouTube thật) | [crates/connector-youtube/PLAN.md](./crates/connector-youtube/PLAN.md) | Connector Core |
| 10 `[~]` | Voice Runtime (10.01–10.02, 10.04 gồm replay, 10.05 Windows TTS hoàn tất; 10.03 bị chặn chờ OpenAI key) | [crates/voice-runtime/PLAN.md](./crates/voice-runtime/PLAN.md) | Game Engine, Overlay |
| 11 `[~]` | OBS Integration (11.02 client WebSocket loopback, 11.03 ducking có journal và 11.05 nối vào Studio đạt, kiểm bằng OBS giả lập và bằng test tự động với OBS thật; còn thử từ cửa sổ Studio có người nghe) | [crates/obs-integration/PLAN.md](./crates/obs-integration/PLAN.md) | Studio, Voice Runtime |
| 12 `[x]` | Cloud Core API | [services/core-api/PLAN.md](./services/core-api/PLAN.md) | Contracts |
| 13 `[~]` | Shared UI/SDK | [packages/PLAN.md](./packages/PLAN.md) | Contracts, Overlay, Studio |
| 14 | TikTok Connector | [crates/connector-tiktok/PLAN.md](./crates/connector-tiktok/PLAN.md) | Quyền nền tảng, Connector Core |
| 15 `[~]` | Kiểm thử hệ thống (15.01 contract tests, 15.02a–b audio E2E trên Chromium/OBS và 15.02c Simulator → Overlay hoàn tất) | [tests/PLAN.md](./tests/PLAN.md) | Tất cả module cần kiểm thử |
| 16 `[~]` | Hạ tầng và phát hành (16.01 CI đã có secret scanning và dependency audit) | [infrastructure/PLAN.md](./infrastructure/PLAN.md) | Build ổn định |
| 17 `[!]` | Facebook Connector (chờ 17.01 xác nhận quyền truy cập; live đồng thời nhiều nền tảng cần [03.08](./crates/game-engine/plans/08-multi-source-ingress.md)) | [crates/connector-facebook/PLAN.md](./crates/connector-facebook/PLAN.md) | Quyền nền tảng, Connector Core, [ADR 0055](./docs/decisions/0055-multi-platform-sessions.md) |

## Mốc sản phẩm

### Milestone A — Game chạy hoàn toàn bằng dữ liệu giả

- [x] Contracts v1 ổn định.
- [x] Domain chấm exact-word đúng.
- [x] Game Engine chạy state machine và recovery core; command, comment ingress và state stream đã chạy end-to-end qua Local API 05.03–05.04.
- [x] Simulator phát comment giả (06; burst 1.000 comment vào Engine thật qua Local API).
- [x] Overlay hiển thị câu hỏi, timer và kết quả trên Chromium với Local API thật. [15.02a](./tests/plans/02-browser-voice.md)

### Milestone B — Live thật trên YouTube

- [ ] OAuth và YouTube streaming chat hoạt động.
- [ ] Live đồng thời YouTube, Facebook và TikTok trong một phiên ([ADR 0055](./docs/decisions/0055-multi-platform-sessions.md)). Engine và Local API đã nhận nhiều nền tảng trong một phiên ([03.08](./crates/game-engine/plans/08-multi-source-ingress.md)); còn connector Facebook và TikTok (chờ quyền truy cập chính thức) và Studio 08.05 đã xong (cờ sẵn sàng theo nền tảng, health từng nguồn trên state stream, panel "Nguồn live"; còn metrics theo nguồn và safe area hợp nhất). Bản đầu có thể phát hành với các nền tảng đã có quyền.
- [ ] Dedup/reconnect không chấm trùng.
- [x] OBS Browser Source nhận Overlay và audio clip offline trên mixer. [15.02b](./tests/plans/03-obs-browser-source.md)
- [ ] Voice đọc người thắng và có fallback. Pipeline và clip fallback đã kiểm qua mixer OBS. Studio đã dò và dùng giọng Windows `vi-VN` đã cài để đọc người thắng, không có thì rơi về clip. Còn nghiệm thu chất lượng giọng với installed voice tiếng Việt thật và nghe qua OBS. OpenAI 10.03 vẫn bị chặn.

### Milestone C — Kho nội dung cloud

- [x] Laravel quản lý category/game pack/question.
- [x] Publish version và signed package.
- [x] Studio đồng bộ, pin version và chạy offline. Đã kiểm với Cloud loopback và Local API thật. [08.02p](./apps/studio/plans/02p-cloud-pack-offline.md)

### Milestone D — Production

- [ ] Signed Windows installer.
- [ ] Auto-update có xác minh chữ ký.
- [ ] Security, load và endurance tests đạt yêu cầu.
- [ ] Support bundle và runbook hoàn chỉnh. [Gói hỗ trợ](./apps/studio/plans/05-support-bundle.md) đã xong; [runbook](./docs/operations/RUNBOOKS.md) còn phần OpenAI, chờ 10.03.

## Definition of Ready cho một work package

- Input/output đã rõ.
- Contract liên quan đã tồn tại.
- Không còn quyết định kiến trúc chưa chốt.
- Có test cases và tiêu chí nghiệm thu.
- Không phụ thuộc một API chưa được cấp quyền.

## Definition of Done cho một work package

- Code, test và tài liệu hoàn tất.
- Không còn cảnh báo lint/type-check.
- Test tự động chạy trong CI.
- Không log secret hoặc PII ngoài quy định.
- Đã cập nhật trạng thái trong plan.

## Tài liệu liên quan

- [Chỉ mục tài liệu](./docs/README.md)
- [Quy tắc code chung](./docs/standards/CODING_STANDARDS.md)
- [Quan hệ module](./docs/architecture/MODULE_DEPENDENCIES.md)
- [Kế hoạch kiến trúc tổng](./LIVE_QUIZ_STUDIO_IMPLEMENTATION_PLAN.md)
