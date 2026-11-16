# 0010 — Atomic round settlement repository

## Context

02.02 cần ghi kết quả vòng, leaderboard và event receipt cùng transaction. Game Engine chưa triển khai; port phải nằm phía core, không đưa SQLite hoặc API SQL vào Domain.

## Decision

- Domain sở hữu `RoundResultRepository`, `RoundSettlement` và `SettlementCommit`. Đây là port lưu quyết định có sẵn, không thêm I/O implementation hoặc rule chấm điểm vào Domain.
- Settlement chứa session/round ID, `RoundResult` và snapshot leaderboard đầy đủ do Domain tạo. Constructor yêu cầu leaderboard đã apply round. Engine chịu trách nhiệm tính kết quả và dùng đúng leaderboard của session.
- Adapter dùng transaction IMMEDIATE để ghi `round_results`, thay toàn bộ `leaderboard_entries` của session và append receipt `round_result_committed` version 1. Không cộng điểm hoặc chuyển state trong SQL.
- Receipt dùng `event_id=round_id` trong session và sequence `MAX+1` cấp dưới write lock. Các event producer sau này phải dành namespace ID này cho settlement; collision là lỗi và rollback toàn bộ.
- Retry cùng nội dung serialize là `AlreadyCommitted`, không sửa projection kể cả sau các vòng mới hơn. Khác nội dung hoặc result cũ không có receipt là conflict, không tự đoán dữ liệu thiếu.
- Trước commit mới, tập round đã apply trong leaderboard phải bằng tập round đã persist cộng round hiện tại. Chặn snapshot thiếu round cũ/thừa round chưa commit. Core vẫn sở hữu tính đúng/sai của tổng điểm.
- Receipt lưu snapshot đầy đủ để giữ join order, participant metadata và previous ranks cho 02.03. Chưa có snapshot table writer, checksum verification hoặc replay API. Payload nhận type nghiệp vụ, không nhận JSON/map tùy ý hay raw comment/token.
- `occurred_at` là UTC do SQLite ghi phục vụ audit, không dùng xếp hạng hoặc deadline.
- Dependency mới của adapter: `live-quiz-domain` để implement core port; `serde_json` chuyển từ dev sang runtime để encode/decode type nghiệp vụ. Không thêm crate ngoài lock hiện có, không thay schema/contract trao đổi.

## Alternatives

- Trait trong adapter: consumer core phải phụ thuộc implementation, trái dependency direction.
- Chỉ ghi các leaderboard delta và cộng SQL: lặp nghiệp vụ, dễ cộng trùng khi retry.
- Chỉ so result khi retry: bỏ sót leaderboard khác và có thể làm hỏng projection của vòng sau.

## Consequences

- Event receipt lớn theo số người tham gia; đo tải/retention ở 02.04 và kiểm thử hệ thống trước production.
- Settlement của một session phải được Engine gửi tuần tự; conflict cần reload/reconcile, không tự retry snapshot cũ như một round mới.
- SQLite blocking vẫn phải chạy trên persistence worker khi Engine tích hợp.
- Repository content/session/answer/voice bổ sung theo consumer, không mở CRUD tùy ý trong 02.02.
- JSON của receipt là format nội bộ version 1; thay format phải có migration/compatibility strategy để giữ retry qua nâng cấp.

## Status

Accepted (2026-11-16, work package 02.02).

## Tài liệu liên quan

- [SQLite module plan](../../crates/persistence-sqlite/PLAN.md)
- [02.02 Repository adapters](../../crates/persistence-sqlite/plans/02-repository-adapters.md)
- [ADR 0005](./0005-sqlite-event-log-snapshot.md)
- [Module dependencies](../architecture/MODULE_DEPENDENCIES.md)
