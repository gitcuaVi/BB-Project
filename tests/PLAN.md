# Module plan: Kiểm thử hệ thống

## Work packages

### 15.01 — Contract tests

- [ ] Rust/TS/PHP cùng validate fixtures.
- [ ] Backward compatibility tests.
- [ ] Connector conformance suite.

### 15.02 — Integration tests

- [ ] Simulator → Engine → Overlay.
- [ ] Engine → Voice → Overlay audio ack.
- [ ] Connector reconnect → no duplicate score.
- [ ] Cloud sync interrupted → old package preserved.

### 15.03 — Load/endurance tests

- [ ] 100 events/giây trong 60 giây.
- [ ] Burst 1.000 comment/2 giây.
- [ ] 10.000 users/session mô phỏng.
- [ ] Overlay soak 4 giờ.

### 15.04 — Security/recovery tests

- [ ] HTML/script trong username/comment.
- [ ] Invalid token/origin/schema.
- [ ] Crash giữa transaction/voice/round.
- [ ] Secret scanning và log redaction.

## Nghiệm thu

- P95 xử lý nội bộ đạt mục tiêu trên máy benchmark.
- Không mất/nhân đôi điểm trong kịch bản reconnect/replay.
- Không còn lỗi security nghiêm trọng mở.

## Tài liệu liên quan

- [Testing standards](../docs/standards/TESTING.md)
- [Functional flows](../docs/architecture/FUNCTIONAL_FLOWS.md)
- [Contract rules](../docs/architecture/CONTRACT_RULES.md)
- [Troubleshooting map](../docs/operations/TROUBLESHOOTING_MAP.md)
