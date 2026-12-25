# Module plan: Shared packages

## Mục tiêu

Chia sẻ type, UI primitives và theme contract mà không trộn business logic giữa Studio và Overlay.

## Work packages

### 13.01 — contracts-ts

- [x] Generate TypeScript types từ schema.
- [x] Runtime validators.
- [x] Version compatibility helpers.

Kết quả 13.01 (`packages/contracts-ts`):

- `npm run generate` sinh từ `contracts/json-schema`. Mọi file trong `src/generated/` không sửa tay. `npm run check:generated` (CI `contracts-ts`) fail khi file lệch schema hoặc còn file thừa.
- **Types:** mỗi schema top-level và mỗi `$defs` thành một type.
    - Pattern `allOf: [{ if: { k: const|enum }, then: { properties } }]` thành discriminated union theo `k` (ví dụ `OverlayDelta` theo `delta_type`, `PlatformEvent` theo `event_type`, `Round` theo `round_state`). Field bị cấm trong nhánh thành `?: never`.
    - Ràng buộc if/then khác chỉ có ở validator, nên dữ liệu ngoài process phải qua validator trước.
- **Validators:**
    - Ajv standalone, mỗi schema một file (`validators/<name>.js`) để app chỉ bundle schema mình dùng, kèm file gộp `validators.js`.
    - Không `eval` và không import runtime: helper của Ajv, `date-time`/`uri` (trích từ ajv-formats, MIT) được nhúng vào file.
    - Đúng `expected_valid` trên toàn bộ fixture của 15 schema.
- **Helper:** `parseContract`, `checkSchemaVersion`, `supportedMajorVersion`, `SCHEMA_VERSIONS`.
- **Consumer:** Overlay đã thay type viết tay và generator riêng bằng package này (import theo subpath). Bundle overlay 451 KB; nếu import file gộp là 622 KB.

Consumer 00.05 (2026-11-20) đã regenerate VoiceAudioManifest/VoicePlaybackAck types + standalone validators từ schema mới; 89 SDK tests/typecheck/drift đạt trên 340 fixture/41 schema. Runtime boundary kiểm conditional required/forbidden, binary audio cross-field/header/hash kiểm riêng theo [normative contract](../contracts/events/voice-playback.v1.md). Không sửa tay generated files hoặc đổi UI behavior.

Consumer 00.06 đã regenerate VoiceMuteCommand/VoiceMuteState/VoiceMuteResult và standalone validators từ schema; 96 SDK tests, typecheck/drift đạt, trên 364 fixture/44 schema. Không sửa generated code bằng tay.

### 13.02 — UI primitives

- [ ] Button, dialog, status badge, error panel. Studio đã có kiểu chung trong [controls.css](../apps/studio/shell/controls.css) (08.07); chưa tách thành package vì Overlay không có điều khiển nào.
- [x] Accessibility và keyboard control cho Studio (2026-12-22): phím tắt Ctrl+1…6 và Ctrl+M cho điều khiển vòng, skip link, focus thấy rõ và không mất sau khi bấm, live region chỉ đọc khi nội dung đổi. Đã chạy trên cửa sổ Studio thật; chưa thử với trình đọc màn hình.
- [ ] Không đưa heavy admin UI vào overlay bundle.

### 13.03 — Theme SDK

- [ ] Theme tokens, font, colors, animation durations. Hiện mỗi ứng dụng giữ một `theme.css`; token và font dùng chung phải trùng nhau, test của Studio kiểm điều này (07.06, 08.07).
- [ ] Validate theme package.
- [ ] Safe asset URL policy.

## Nghiệm thu

- Generated files không sửa tay.
- Overlay và Studio dùng chung contract nhưng build độc lập.

## Tài liệu liên quan

- [TypeScript standards](../docs/standards/TYPESCRIPT.md)
- [Contract rules](../docs/architecture/CONTRACT_RULES.md)
- [Overlay plan](../apps/overlay/PLAN.md)
- [Studio plan](../apps/studio/PLAN.md)
