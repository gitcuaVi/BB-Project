# Quy tắc Rust

## Workspace và crates

- Mỗi crate có phạm vi đúng theo `crates/*/PLAN.md`.
- `domain` không bật feature network/database.
- Dependency direction tuân theo tài liệu module dependencies.
- Dùng workspace dependency versions để tránh lệch phiên bản.

## Types

- Dùng newtype cho SessionId, RoundId, Milliseconds, Score.
- Tránh `String`/`i64` trần khi có ý nghĩa nghiệp vụ.
- Enum state phải exhaustive; không dùng string state trong core.
- Validate object qua constructor, hạn chế public field phá invariant.

## Error

- Library crate dùng typed error; application boundary mới chuyển sang response code.
- Không dùng `unwrap`/`expect` trong production path, trừ invariant đã được chứng minh và có chú thích.
- Thêm context ở boundary I/O; không làm mất source error.

## Async và concurrency

- Không giữ lock qua `.await`.
- Queue phải bounded và có chính sách overflow.
- Task nền phải có cancellation/shutdown path.
- Blocking I/O chạy ngoài async executor.
- Chỉ một owner được mutate session state.

## Time và persistence

- Inject clock cho test.
- Monotonic instant không serialize; serialize duration/deadline representation phù hợp để recovery.
- Transaction bao trùm result, score và event liên quan.

## Tooling bắt buộc

- `cargo fmt --check`
- `cargo clippy --all-targets --all-features -- -D warnings`
- `cargo test --workspace`
- Property/fuzz tests cho normalization và replay khi có thể.

## Tài liệu liên quan

- [Quy tắc code chung](./CODING_STANDARDS.md)
- [Testing standards](./TESTING.md)
- [Rust Domain plan](../../crates/domain/PLAN.md)
- [Game Engine plan](../../crates/game-engine/PLAN.md)

