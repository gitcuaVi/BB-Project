<?php

declare(strict_types=1);

namespace App\Http\Errors;

use Illuminate\Http\Request;
use Illuminate\Support\Str;

/** Correlation ID của request, dùng trong log, audit và body lỗi. Không chứa dữ liệu người dùng. */
final class RequestId
{
    public const ATTRIBUTE = 'request_id';

    public const HEADER = 'X-Request-Id';

    public static function of(Request $request): string
    {
        $existing = $request->attributes->get(self::ATTRIBUTE);
        if (is_string($existing)) {
            return $existing;
        }
        $id = 'req-'.Str::lower((string) Str::ulid());
        $request->attributes->set(self::ATTRIBUTE, $id);

        return $id;
    }
}
