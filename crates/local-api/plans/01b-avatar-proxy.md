# 05.01b — Bounded HTTPS avatar proxy

## Phạm vi

GET /avatar?src phục vụ nhu cầu của Overlay 07.04. Không sửa UI, Domain/Engine, public event contracts hoặc audio route. /voice vẫn 503 vì thiếu audio stream/ack contract 10.04.

## Công việc

- [x] Validate HTTPS URL, giới hạn độ dài, port và credentials.
- [x] Chặn IP literal/local names, DNS private/special-use và redirect.
- [x] Pin DNS đã kiểm tra cho kết nối TLS, không proxy/cookie/credentials của caller.
- [x] Giới hạn body, codec/dimensions, normalize về PNG.
- [x] Cache TTL/entry/byte bounded, timeout và backpressure.
- [x] Fixture HTTP/image, route, cache và timeout tests.

## Policy

URL tối đa 2048 byte, HTTPS port 443, không userinfo/fragment/IP literal hoặc tên local/search. Resolve tối đa 32 địa chỉ và reject toàn bộ nếu có địa chỉ không thuộc public ranges được cho phép. Chặn private/loopback/link-local/multicast/documentation/CGNAT và IPv6 mapped/NAT64/tunnel; policy IPv6 chỉ cho conservative global unicast. Địa chỉ đã kiểm tra được pin vào Reqwest resolver cho hostname gốc để giữ TLS hostname validation. Redirect bị từ chối; không dùng environment proxy, browser Authorization/Cookie/Referer hoặc custom trust bypass.

Request deadline 2 giây cho fetch/normalize, connect timeout 1 giây; UI có timeout 3 giây. Tối đa 2 cache misses đang xử lý, không queue chờ vô hạn (429 khi busy). Native DNS và image decode chạy blocking worker; permit của DNS/decoder giữ trong worker cho đến khi xong kể cả waiter đã timeout. Native DNS/CPU decode không forcibly cancel; số worker đang xử lý vẫn giới hạn.

Chỉ HTTP 200, Content-Type PNG/JPEG/WebP đúng magic và decode được; không SVG/GIF/AVIF hoặc Content-Encoding nén. Body tối đa 512 KiB, kể cả chunked không Content-Length. ImageReader strict width/height ≤512 và allocation budget 16 MiB best effort theo codec; output re-encode RGBA PNG tối đa 1 MiB, bỏ metadata/animation/upstream headers. Không ghi file/SQLite hoặc log source URL/query; Reqwest errors bỏ URL trước khi giữ source context.

Cache memory-only: 5 phút monotonic TTL, FIFO tối đa 64 entries/16 MiB PNG; expired/oldest bị evict, failures không cache. Concurrent miss cùng URL có thể fetch hai lần trong giới hạn 2, chưa single-flight. Debug không in cache URLs. Browser response vẫn no-store; cache backend không thay đổi CSP img-src self.

Host/Origin guard 05.01a giữ nguyên, thêm Sec-Fetch-Site chỉ same-origin/none khi header có mặt để chặn cross-site image fetch từ browser. Đây không thay token/role auth 05.02.

## Errors và nghiệm thu

400 URL/query không hợp lệ, 403 address/fetch-site blocked, 429 busy, 504 timeout, 415 unsupported/malformed raster, 413 size limit, 502 DNS/upstream/network, 500 worker error. Không phản chiếu source URL hoặc nội dung upstream lỗi. Overlay tiếp tục fallback chữ cái khi ảnh lỗi như behavior hiện có.

13 test mới gồm URL/IP/DNS-mixed policy, 3 codec normalize, malformed/SVG/MIME spoof/size/dimensions, cache hit/expiry/eviction/failure, debug redaction, total timeout, 2 concurrent requests/third busy, real HTTP fixture headers/body/chunked/redirect và successful proxy route/cache. CI không gọi CDN thật, test không tắt TLS của production client. Cùng 8 bootstrap tests: Local API có 21 tests; toàn Rust workspace 336 tests đạt, fmt/Clippy sạch.

Dependency Reqwest 0.12.28/Rustls cho HTTPS streaming và DNS pinning, image 0.25.9 chỉ PNG/JPEG/WebP cho decode/re-encode; Cargo resolve theo Rust 1.85. Axum bật query extraction và serde đã có trong workspace. Không HTTP/codec dependency vào Domain/Engine. Xem [ADR 0019](../../../docs/decisions/0019-bounded-avatar-proxy.md).

## Tài liệu liên quan

- [Local API plan](../PLAN.md)
- [Bootstrap 05.01a](./01a-bootstrap-overlay.md)
- [Overlay plan](../../../apps/overlay/PLAN.md)
- [Voice 10.04](../../voice-runtime/plans/04-audio-queue.md)
