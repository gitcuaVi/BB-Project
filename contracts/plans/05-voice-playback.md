# 00.05 — Voice audio và playback acknowledgement v1

## Phạm vi

Contract prerequisite được trích từ 10.04 để mở dependency của Local API 05.01c và Overlay 07.05. Chỉ schema/fixture/generated SDK/conformance, chưa triển khai queue, playback, auth hoặc OpenAI. Không sửa nghĩa các schema v1 đã phát hành.

## Công việc

- [x] Manifest cho complete bounded WAV artifact, HTTP framing và byte/format limits.
- [x] Playback started/completed/failed acknowledgement và duplicate/stale policy.
- [x] Valid/invalid JSON fixtures và binary WAV golden fixture.
- [x] Generated TypeScript types/validators và consumer tests.
- [x] Rust/TypeScript/PHP validation, compatibility gate và tài liệu.

## Nghiệm thu

- Ba validator chấp nhận/từ chối cùng fixture.
- WAV golden khớp manifest format/byte count/hash/sample duration; transport job key round-trip opaque Unicode/dot IDs mà không đổi URL path.
- ACK không quyết định điểm hoặc sửa result; stale/duplicate không chuyển job lần hai.
- Không invent chunk protocol từ OpenAI; v1 dùng complete WAV artifact trước publish playing.

## Kết quả

Hai schema mới, local-voice OpenAPI và normative events/voice-playback.v1.md; 35 fixture JSON mới (manifest3 valid/13 invalid, ACK8 valid/11 invalid) và WAV silence golden524 byte. Generated SDK từ script hiện có, không sửa tay; conditional required/forbidden luôn kiểm ở runtime validator. Reference conformance kiểm byte/header/hash/duration và ownership/dedup/deadline semantics, không phải production queue.

944 TypeScript contract tests, 89 generated SDK tests/typecheck/drift, 5 Rust validator tests đạt. Rust/PHP/Ajv khớp 340 fixture/41 schema; compatibility gate với HEAD không có breaking change. Không thêm dependency runtime, không sửa Domain/Engine/Overlay behavior. Audio route vẫn 503 cho đến consumer 05.01c và auth/producer integration; Voice 10.04 chưa hoàn tất. Quyết định: [ADR 0020](../../docs/decisions/0020-voice-playback-contract.md).

## Tài liệu liên quan

- [Contracts plan](../PLAN.md)
- [Voice 10.04](../../crates/voice-runtime/plans/04-audio-queue.md)
- [Local API plan](../../crates/local-api/PLAN.md)
- [Contract rules](../../docs/architecture/CONTRACT_RULES.md)
