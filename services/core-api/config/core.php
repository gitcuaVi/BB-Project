<?php

return [
    // Thư mục contracts/ (nguồn thật của schema). Deploy phải copy kèm thư mục này.
    'contracts_path' => env('CORE_CONTRACTS_PATH', base_path('../../contracts')),

    // Studio cũ hơn version này không được activate (studio_version_unsupported).
    'minimum_studio_version' => env('CORE_MINIMUM_STUDIO_VERSION', '1.0.0'),

    'tokens' => [
        'device_access_ttl_seconds' => (int) env('CORE_DEVICE_ACCESS_TTL', 3600),
        'device_refresh_ttl_days' => (int) env('CORE_DEVICE_REFRESH_TTL_DAYS', 90),
        'user_access_ttl_seconds' => (int) env('CORE_USER_ACCESS_TTL', 900),
        'user_refresh_ttl_days' => (int) env('CORE_USER_REFRESH_TTL_DAYS', 30),
    ],

    // Content package (12.03). Seed Ed25519 32 byte dạng base64url, lấy từ secret manager; tạo bằng
    // `php artisan core:package-signing-key`. Không commit, không log.
    'packages' => [
        'disk' => env('CORE_PACKAGE_DISK', 'local'),
        'signing_key_id' => env('CORE_PACKAGE_SIGNING_KEY_ID'),
        'signing_seed' => env('CORE_PACKAGE_SIGNING_SEED'),
        // Mức Studio tối thiểu mặc định cho package mới; publish không được đặt thấp hơn.
        'minimum_studio_version' => env('CORE_PACKAGE_MINIMUM_STUDIO_VERSION', '1.0.0'),
    ],

    // Session summary (12.05): số liệu bị xóa khi phiên kết thúc quá số ngày này
    // (`core:prune-session-summaries`, chạy hằng ngày).
    'summaries' => [
        'retention_days' => (int) env('CORE_SUMMARY_RETENTION_DAYS', 365),
    ],

    // Entitlement (12.06, ADR 0009): snapshot dùng offline tối đa grace giờ; nguồn plan qua adapter.
    'entitlements' => [
        'snapshot_grace_hours' => (int) env('CORE_ENTITLEMENT_GRACE_HOURS', 72),
        'billing_provider' => env('CORE_BILLING_PROVIDER', 'manual'),
    ],

    'activation_code_ttl_minutes' => (int) env('CORE_ACTIVATION_CODE_TTL_MINUTES', 10),

    // Mỗi phút; khóa theo IP (và email với login).
    'rate_limits' => [
        'login' => (int) env('CORE_RATE_LOGIN', 5),
        'device_activation' => (int) env('CORE_RATE_DEVICE_ACTIVATION', 10),
        'token_refresh' => (int) env('CORE_RATE_TOKEN_REFRESH', 30),
        'activation_code' => (int) env('CORE_RATE_ACTIVATION_CODE', 10),
    ],
];
