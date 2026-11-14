# 01.01 — Entities và value objects

## Công việc

- [x] Tạo ID types: SessionId, RoundId, QuestionId, UserId, EventId.
- [x] Tạo Question, AnswerEvent, RoundResult và LeaderboardEntry.
- [x] Tạo enum QuestionType, Difficulty và RoundState.
- [x] Dùng newtype cho milliseconds và score.
- [x] Validate invariant ngay khi tạo object.

## Nghiệm thu

- Không thể tạo question duration bằng 0.
- Không thể tạo ID rỗng hoặc score âm.
- Domain type serialize theo contract v1.

## Kết quả

- Crate `live-quiz-domain` (`crates/domain`). Dependency duy nhất là `serde` để serialize; dev-dependency `serde_json`. Không có I/O, không đọc đồng hồ.
- ID opaque 1–256 code point: `SessionId`, `RoundId`, `QuestionId`, `UserId` (`platform_user_id`), `EventId`, `AssetId`. Người chơi định danh bằng `ParticipantKey` = (`Platform`, `UserId`); `DisplayName` chỉ để hiển thị.
- Newtype thời gian/điểm:
    - `MonotonicMs` (mốc trên clock Engine), `DurationMs` (≤ 24 giờ), `QuestionDuration` (3–120 giây, nên không thể bằng 0).
    - `Score`/`Count` không âm, ≤ i32::MAX, cộng có kiểm tra overflow. `BaseScore` 1–10.000. `Rank` ≥ 1.
- Entity:
    - `Question` (từ `game-pack-content` v1, đáp án typed `AnswerKey`), `AnswerEvent` (text nguyên văn ≤ 500 code point).
    - `RoundResult`/`RoundWinner`: có winner ⇔ có người đúng; đúng ≤ người tham gia ≤ comment.
    - `LeaderboardEntry`: 0 câu đúng ⇒ 0 điểm và 0 ms.
- Invariant được kiểm tra cả khi deserialize, nên JSON sai không thể thành domain object.
- Test: 38 unit test và 5 test contract (`tests/contract_v1.rs`):
    - Round-trip mọi fixture valid `game-pack-content`, mọi `round.result` và leaderboard entry trong `game-snapshot`/`overlay-delta`.
    - Từ chối mọi fixture invalid cấp câu hỏi của `game-pack-content`, giống validator TypeScript.
- CI: [.github/workflows/rust.yml](../../../.github/workflows/rust.yml) chạy fmt, clippy `-D warnings` và test.

## Tài liệu liên quan

- [Domain plan](../PLAN.md)
- [Rust standards](../../../docs/standards/RUST.md)
- [Contract rules](../../../docs/architecture/CONTRACT_RULES.md)
