<?php

// Proxy được tin khi đọc X-Forwarded-*. Rate limit theo IP cần IP thật của client, nên đặt khi API chạy
// sau TLS proxy/load balancer: danh sách IP hoặc CIDR cách nhau bằng dấu phẩy. `REMOTE_ADDR` tin mọi nơi
// gọi trực tiếp, chỉ dùng khi API không mở cổng ra ngoài proxy. Để trống thì bỏ qua X-Forwarded-*.
return [
    'proxies' => env('TRUSTED_PROXIES') ?: null,
];
