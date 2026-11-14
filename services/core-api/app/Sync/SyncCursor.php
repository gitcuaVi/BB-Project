<?php

declare(strict_types=1);

namespace App\Sync;

use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;

/**
 * Cursor opaque mã hóa sequence cuối cùng của trang đã trả. Client không suy luận cấu trúc; server
 * đổi được định dạng bằng tiền tố version.
 */
final class SyncCursor
{
    private const PREFIX = 'c1.';

    public static function encode(int $sequence): string
    {
        return self::PREFIX.rtrim(strtr(base64_encode((string) $sequence), '+/', '-_'), '=');
    }

    /**
     * Sequence trong cursor. Cursor hỏng là lỗi client (invalid_request); cursor vượt quá feed hiện
     * có (ví dụ feed đã được dựng lại) là sync_cursor_expired để Studio full sync lại.
     */
    public static function decode(string $cursor, int $latestSequence): int
    {
        $raw = str_starts_with($cursor, self::PREFIX) ? base64_decode(strtr(substr($cursor, strlen(self::PREFIX)), '-_', '+/'), true) : false;
        if ($raw === false || preg_match('/^(0|[1-9]\d{0,18})$/', $raw) !== 1) {
            throw new CloudApiException(CloudErrorCode::InvalidRequest, 'cursor is not a cursor issued by this server');
        }
        $sequence = (int) $raw;
        if ($sequence > $latestSequence) {
            throw new CloudApiException(CloudErrorCode::SyncCursorExpired);
        }

        return $sequence;
    }
}
