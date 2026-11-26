# 00.06 / 05.05 / 07.05 — Emergency voice mute

## Phạm vi và quyết định

- Thêm contract voice-mute-command/state/result v1 và GET/POST `/control/voice-mute`, chỉ control role, bearer token qua header. Không sửa game-command/state v1 đã phát hành.
- Mute là setting toàn runtime, không phải game state. State chứa runtime_id/revision/is_muted; command là absolute set, có command_id và expected_revision. Runtime ID sai hoặc revision cũ bị reject; retry receipt bounded trả duplicate trước optimistic check.
- Mọi request đi qua bounded Engine worker. Mute dừng các job đang mở, bỏ artifact và ngăn job mới generating/playing; Engine chuyển announcing → showing_result bằng callback cancelled hiện có, giữ result/score. Nếu store lỗi, mute vẫn có hiệu lực, lỗi được ghi và callback được thử lại qua poll.
- Overlay nhận terminal voice status qua WebSocket hiện có; audio output dừng pending fetch/playback và queue. Unmute không phát lại job cũ; cần round/replay mới. Không thêm mute field vào schema game-view strict của consumer cũ.
- Revision tăng cho mỗi command accepted, cache tối đa 256 receipt. Sau eviction, expected_revision chặn lệnh cũ áp lại. State chỉ trong runtime; restart có runtime ID mới, revision 0/is_muted false. Recovery vẫn không tự phát audio cũ.

## Công việc

- [x] Schema, valid/invalid fixtures, OpenAPI và [normative behavior](../events/voice-mute.v1.md).
- [x] Generated SDK và contract tests TS/Rust/PHP, compatibility gate.
- [x] Worker/controller/auth routes và suppression queue/provider ([05.05](../../crates/local-api/plans/05-emergency-voice-mute.md)).
- [x] Tests mute playing/generating, late provider/ACK, new round/replay, unmute, restart/eviction/authorization, WebSocket và Overlay cancellation.
- [x] Plan/functional flow/[ADR 0029](../../docs/decisions/0029-runtime-voice-mute-control.md) cập nhật.

## Nghiệm thu contract 00.06

3 schema mới, 24 fixtures mới: toàn bộ 364 fixture/44 schema được Ajv/Rust/PHP kiểm cùng expected_valid. 1003 TypeScript contract tests và 96 SDK tests pass; typecheck/drift và compatibility gate đạt. Không sửa schema game-command/game-state v1. Implementation 05.05 và Overlay hoàn tất: 427 Rust workspace test và 131 Overlay test pass, fmt/Clippy/typecheck/lint/build sạch. Chưa nghiệm thu audio browser/OBS thực tế hoặc Studio settings UI.

## Tài liệu liên quan

- [Contracts plan](../PLAN.md)
- [Local API plan](../../crates/local-api/PLAN.md)
- [Voice queue](../../crates/voice-runtime/plans/04-audio-queue.md)
- [Overlay audio](../../apps/overlay/plans/05-audio-effects.md)
