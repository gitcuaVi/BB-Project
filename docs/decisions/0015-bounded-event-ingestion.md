# 0015 — Bounded PlatformEvent ingestion và receive-time ordering

## Context

03.03 nối contract PlatformEvent của Connector Core vào round runtime 03.02. Burst, payload lỗi và worker chậm không được làm tăng bộ nhớ không giới hạn, lộ raw chat hoặc thay đổi người thắng. Durable event dedup và recovery ingestion là phạm vi 03.04–03.05.

## Decision

- Engine thêm dependency vào Connector Core dùng chung PlatformEvent validator; không import connector nền tảng/SDK/network. serde_json chuyển từ test sang runtime để decode contract JSON. Không thêm external crate/version hoặc thay schema công khai.
- EventIngestion là FIFO single-owner gắn session/platform/room/clock epoch. Worker đóng IngressStamp ngay khi nhận, trước parse/queue; thay wire receive time và UTC audit bằng stamp được inject. Platform/client time không quyết định deadline/ranking. Clock receipt không được chạy lùi.
- Mỗi JSON tối đa 16 KiB trước parse, queue 1–4096 event, quarantine 1–128 mã lỗi. Quá cỡ/invalid/wrong source bị reject; full queue drop newest, trả Backpressure và tăng dropped counter. Caller giảm intake/drain, chỉ retry với stamp gốc trước các receipt mới hơn; không tạo buffer retry vô hạn.
- Queue capture round ID khi nhận, kiểm lại session/round/state/epoch/window lúc dispatch. Comment thành Domain AnswerEvent; gift và engagement chỉ đăng ký participant, không cộng điểm; connector status chỉ trả health informational, không đổi session state. Extensions bị bỏ trước enqueue; quarantine/Debug không giữ payload, text, token hoặc identity.
- Worker dùng drain_and_poll với budget hữu hạn. Countdown mở theo receive time của đầu FIFO; còn backlog thì không poll đóng vòng. Khi FIFO hết mới poll close/score/voice theo clock hiện tại. Không dùng processing time thay receipt time, không reopen vòng đã đóng. Một owner điều phối queue và mọi command/poll của session; API này chưa cung cấp scheduler/multi-source fan-in.
- Metrics saturating, không label participant: queued, accepted (dispatch thành công), rejected (boundary/dispatch), dropped (overflow), duplicate answer, quarantine eviction và high watermark. RoutedEvent là kết quả xử lý/telemetry, không phải durable notification hoặc reward command.
- Comment retry cùng ID/payload/stamp trong vòng không tạo answer thứ hai; conflict bị quarantine. Participant registration là idempotent. Gift/status không có award/effect, không tuyên bố exactly-once delivery. Durable dedup toàn session/platform và expiration thuộc 03.04; không thêm migration/raw storage trong 03.03.
- Queue và answer buffer còn volatile. Restart vòng dở tiếp tục bị recovery-required, chỉ safe skip/abort. Lỗi store propagate; countdown commit lỗi giữ event chưa dispatch trong FIFO; scoring commit lỗi giữ answer buffer theo 03.02. Batch có thể đã dispatch một số event trước store error; caller đọc metrics/state, không replay side effects từ batch.

## Alternatives

- Queue không giới hạn hoặc giữ raw payload trong quarantine: tăng bộ nhớ theo burst và giữ dữ liệu nhạy cảm.
- Đóng vòng trước khi drain: loại answer đã nhận đúng hạn khi worker chậm.
- Normalize/chấm trong connector hoặc theo platform_created_at: phân tán rule và làm sai local ordering.
- Thêm durable ingress ngay: vượt phạm vi registry/dedup/recovery của 03.04–03.05.

## Consequences

Core không tạo background thread; application worker sở hữu clock, scheduling/backpressure và lifetime queue. Local API/connector network thực tích hợp sau. Burst có thể làm mất event đã báo dropped; không có cam kết resume nếu nền tảng không hỗ trợ. Không log raw payload để điều tra; dùng mã lỗi/metrics.

## Status

Accepted (2026-11-16, work package 03.03).

## Tài liệu liên quan

- [03.03 Event ingestion](../../crates/game-engine/plans/03-event-ingestion.md)
- [03.04 Command/idempotency](../../crates/game-engine/plans/04-command-idempotency.md)
- [ADR 0014 Round runtime](./0014-round-runtime-monotonic.md)
- [Module dependencies](../architecture/MODULE_DEPENDENCIES.md)
