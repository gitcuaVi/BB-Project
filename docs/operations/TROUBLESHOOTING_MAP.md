# Bản đồ xử lý sự cố

## Connector đỏ hoặc reconnect liên tục

1. Kiểm tra auth/token expiry.
2. Kiểm tra platform status/rate limit/quota.
3. Kiểm tra cursor/resume token.
4. So sánh raw fixture với parser hiện tại.
5. Không bỏ dedup để “sửa nhanh”.

## Overlay không cập nhật

1. Kiểm tra `/health` và WebSocket status.
2. Kiểm tra overlay token/origin.
3. So sánh sequence cuối client/server.
4. Yêu cầu full snapshot.
5. Kiểm tra OBS có shutdown source when hidden hay không.

## Chấm sai hoặc điểm sai

1. Trích event log của round.
2. Chạy replay bằng cùng content version.
3. Kiểm tra QuestionType và normalizer version.
4. Kiểm tra first-answer policy.
5. Kiểm tra monotonic window boundary.

## Giọng không phát

1. Kiểm tra VoiceJob state/error code.
2. Kiểm tra circuit breaker và API credential.
3. Kiểm tra nhận audio delta/queue.
4. Kiểm tra overlay audio unlocked.
5. Kiểm tra OBS control audio via source.
6. Xác nhận fallback local TTS.

## Khởi động lại thấy phiên dở dang

1. Không xóa SQLite.
2. Validate snapshot checksum.
3. Replay tail event log.
4. So sánh invariant/session state.
5. Continue hoặc safely terminate bằng workflow chuẩn.

## Sync package lỗi

1. Kiểm tra manifest version/minimum Studio version.
2. Kiểm tra checksum/signature.
3. Kiểm tra download resume và disk space.
4. Giữ version cũ active.
5. Không sửa trực tiếp published package local.

## Tài liệu liên quan

- [Runbook sự cố khi vận hành](./RUNBOOKS.md)
- [Hướng dẫn đọc code](./READING_GUIDE.md)
- [Functional flows](../architecture/FUNCTIONAL_FLOWS.md)
- [Testing standards](../standards/TESTING.md)
- [Infrastructure plan](../../infrastructure/PLAN.md)

