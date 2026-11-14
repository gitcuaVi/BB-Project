# Quy tắc PHP và Laravel

## Module và layer

- Controller chỉ parse request, authorize, gọi use case và trả response.
- Business rule nằm trong action/service/domain object có test.
- Eloquent model không trở thành nơi chứa mọi nghiệp vụ.
- External storage/billing nằm sau interface/adapter.
- Queue job phải idempotent và có retry policy.

## Database

- Migration đã release không sửa lại.
- Transaction cho publish, entitlement và idempotent summary ingest.
- Index phải bám query thực tế.
- Published content immutable.
- Không lưu API key local của streamer trên cloud nếu không cần.

## API

- Request/response theo OpenAPI.
- Dùng Form Request/DTO validation.
- Error code ổn định.
- Pagination/cursor rõ ràng.
- Idempotency key cho endpoint retryable.

## Security

- Policy/gate cho mọi admin mutation.
- Audit log cho publish, role, device và entitlement.
- Rate limit auth/sync/upload.
- Signed URLs có thời hạn cho asset private.

## Tooling bắt buộc

- Formatter và static analysis.
- Unit/feature tests.
- Migration tests.
- OpenAPI contract tests.

## Tài liệu liên quan

- [Quy tắc code chung](./CODING_STANDARDS.md)
- [Testing standards](./TESTING.md)
- [Cloud Core API plan](../../services/core-api/PLAN.md)
- [Cloud sync contract](../../contracts/plans/04-cloud-sync.md)

