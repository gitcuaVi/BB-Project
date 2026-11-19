# 0019 — HTTPS avatar fetch, DNS pinning và raster normalization

## Context

Overlay 07.04 chỉ tải ảnh qua same-origin /avatar?src để giữ CSP img-src self. Proxy phải có URL/address policy, timeout, body/dimensions/cache bounds và không mang credentials của Local API sang CDN. 05.01a đã có read-only loopback bootstrap; auth/voice chưa tích hợp.

## Decision

- 05.01b thêm Reqwest/Rustls và image chỉ tại Local API. Reqwest 0.12 cho streaming HTTPS, redirect/proxy controls và DNS address override; image 0.25 chỉ enable PNG/JPEG/WebP. Lock chọn bản compatible Rust 1.85, không thêm network/codec vào core.
- Validate URL tối đa 2048 byte, HTTPS:443, không userinfo/fragment/literal IP/local names. Native DNS resolve giới hạn 32 answers, reject nếu bất kỳ answer private/special-use; pin toàn tập được phép vào hostname resolver, giữ TLS certificate/hostname validation. Conservative IPv6 global unicast, không mapped/NAT64/6to4/documentation. Không redirect, environment proxy, caller headers hoặc TLS bypass.
- Deadline 2 giây gồm fetch/decode, connect 1 giây. 2 misses concurrent, busy trả 429 không chờ queue. Native DNS và decode là blocking jobs, owned permits nằm trong jobs để timeout không tạo backlog unbounded. Timeout chấm dứt caller wait; không forcibly cancel native DNS/decoder.
- HTTP 200 và MIME PNG/JPEG/WebP phải khớp bytes và decode hợp lệ. Giới hạn body512 KiB kể cả chunked; không compressed Content-Encoding. Strict image dimensions512×512, decoder allocation budget16 MiB best effort. Re-encode static RGBA PNG tối đa1 MiB, không giữ metadata/animation, SVG/GIF/AVIF hoặc upstream response headers.
- Memory cache TTL5 phút, tối đa64 entries/16 MiB, FIFO/expiry, không failures. Không disk/SQLite, source URL/query logging hoặc Debug cache dumps. Reqwest source error giữ context sau without_url; HTTP chỉ status an toàn.
- Response image/png giữ CSP/nosniff/no-store/referrer policy của bootstrap. Sec-Fetch-Site cross-site/same-site bị reject khi browser gửi header; same-origin/none hoặc client không gửi header được áp Host/Origin guard như trước. Full token auth vẫn ở 05.02.
- Audio không đổi, vẫn 503 chờ contract10.04. Không thực hiện TTS/voice integration hoặc sửa shared wire contracts trong 05.01b.

## Alternatives

- Fetch URL rồi kiểm IP sau: có thể đã truy cập mạng nội bộ hoặc DNS rebinding.
- Validate DNS rồi để HTTP client resolve lại: tạo khoảng hở giữa kiểm tra và kết nối.
- Tin MIME/Content-Length hoặc phục vụ SVG trực tiếp: không chặn spoof/chunked oversize/active image payload.
- Cache vô hạn hoặc decode trên executor: tăng memory/CPU pressure và chặn loopback handlers.

## Consequences

Avatar hợp lệ trả PNG; bị chặn/timeout/không hỗ trợ sẽ dùng fallback chữ cái đã có trong Overlay. Không có CDN integration test dùng Internet; fixture kiểm policy, streaming và route tách khỏi production TLS. Cache misses cùng URL có thể fetch hai lần, chưa single-flight. Policy public-IP conservative có thể từ chối CDN đặc biệt; không nới bằng arbitrary user config ở work package này.

## Status

Accepted (2026-11-19, work package 05.01b).

## Tài liệu liên quan

- [05.01b](../../crates/local-api/plans/01b-avatar-proxy.md)
- [ADR0018](./0018-loopback-bootstrap.md)
- [Reqwest ClientBuilder](https://docs.rs/reqwest/0.12.28/reqwest/struct.ClientBuilder.html)
- [Image decoder limits](https://docs.rs/image/0.25.9/image/struct.Limits.html)
