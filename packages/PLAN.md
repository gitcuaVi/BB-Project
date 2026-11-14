# Module plan: Shared packages

## Mục tiêu

Chia sẻ type, UI primitives và theme contract mà không trộn business logic giữa Studio và Overlay.

## Work packages

### 13.01 — contracts-ts

- [ ] Generate TypeScript types từ schema.
- [ ] Runtime validators.
- [ ] Version compatibility helpers.

### 13.02 — UI primitives

- [ ] Button, dialog, status badge, error panel.
- [ ] Accessibility và keyboard control cho Studio.
- [ ] Không đưa heavy admin UI vào overlay bundle.

### 13.03 — Theme SDK

- [ ] Theme tokens, font, colors, animation durations.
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
