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

    'activation_code_ttl_minutes' => (int) env('CORE_ACTIVATION_CODE_TTL_MINUTES', 10),

    // Mỗi phút; khóa theo IP (và email với login).
    'rate_limits' => [
        'login' => (int) env('CORE_RATE_LOGIN', 5),
        'device_activation' => (int) env('CORE_RATE_DEVICE_ACTIVATION', 10),
        'token_refresh' => (int) env('CORE_RATE_TOKEN_REFRESH', 30),
        'activation_code' => (int) env('CORE_RATE_ACTIVATION_CODE', 10),
    ],
];
