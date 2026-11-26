# 05.05 — Emergency voice mute

## Phạm vi

Implement [contract 00.06](../../../contracts/plans/06-emergency-voice-mute.md) trên bounded Engine worker. Setting áp cho runtime, không phải game state; Engine vẫn sở hữu announcing → showing_result qua callback Cancelled hiện có. Không đổi game-state v1, không thêm dependency/migration và không làm Studio UI trong gói này.

## Công việc

- [x] GET/POST `/control/voice-mute`, control bearer only, JSON ≤4 KiB, response no-store và fail closed khi không có worker.
- [x] Runtime ID/revision, absolute setting và cache 256 accepted receipt; guard command conflict, revision stale/exhausted và runtime restart.
- [x] Cancel queue/artifact trước callback Engine, không enqueue khi mute; provider/ACK muộn không hồi sinh job, lỗi store ghi nhận và retry callback ở poll.
- [x] Unmute chỉ mở cho job tương lai; replay mới bị chặn khi mute, receipt cũ vẫn truy lại được.
- [x] Kiểm thử auth/transport/fixture parity, playing/generating/store failure, new round/unmute/replay, restart, eviction và schema-valid WebSocket.
- [x] Overlay snapshot dừng audio cũ/xóa queue dù ID khác hoặc job null; regression trước sửa đã fail.
- [x] Nghiệm thu cuối fmt/Clippy/test/build và cập nhật trạng thái.

## Hành vi

Worker dừng mọi open job và bỏ artifact trước khi gọi Engine, nên mute không phụ thuộc provider đang chậm hoặc store ghi cancellation thành công ngay. Vòng mới khi mute được kết thúc voice bằng cancelled, giữ nguyên result/score. Request synthesis chưa chạy bị bỏ; request đang chạy có thể hoàn tất trong budget của provider nhưng kết quả không còn được queue nhận.

Setting và accepted receipts chỉ giữ trong runtime. Restart có ID mới, revision 0/unmuted; game recovery không tự resume audio cũ. Client phải đọc GET state mới, không apply original duplicate receipt lên state có revision mới hơn. Studio sẽ sở hữu UI và persistent settings riêng.

Overlay chỉ quan sát terminal voice status hiện có. Mọi snapshot thay thế playback cũ: dừng current output, xóa pending queue, không autoplay job đang playing trong snapshot. Snapshot của queued/generating vẫn cho phép playing delta tương lai phát một lần.

## Kết quả nghiệm thu

427 Rust workspace tests pass, fmt/Clippy all-targets/all-features sạch; 131 Overlay tests, typecheck/lint/build đạt. Thêm 7 Rust tests (3 controller/fixture/eviction, 3 HTTP/provider/store/restart, 1 schema-valid WebSocket), mở rộng fail-closed test cho GET/POST và thêm 3 Overlay regression/transition tests. Hai test snapshot dừng stale audio đã fail trước sửa và pass sau sửa. Contract 00.06 được commit riêng, 364 fixtures/44 schema khớp TS/Rust/PHP, 1003 contract tests và 96 SDK tests đạt.

Không thêm dependency, migration hoặc thay đổi game-state v1. Audio browser/OBS thực tế và Studio settings UI vẫn nằm ngoài phạm vi nghiệm thu tự động.

## Tài liệu liên quan

- [Local API plan](../PLAN.md)
- [Normative contract](../../../contracts/events/voice-mute.v1.md)
- [ADR 0029](../../../docs/decisions/0029-runtime-voice-mute-control.md)
- [Overlay audio](../../../apps/overlay/plans/05-audio-effects.md)
