<?php

declare(strict_types=1);

namespace App\Sync;

use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;

/**
 * Một khoảng byte từ header Range (`bytes=start-` hoặc `bytes=start-end`), dùng để resume download.
 * Range khác dạng này (nhiều khoảng, suffix, sai cú pháp) bị bỏ qua và trả cả file, đúng RFC 9110.
 */
final readonly class ByteRange
{
    private function __construct(public int $start, public int $end) {}

    /**
     * @param  string|null  $ifRange  If-Range; khác ETag hiện tại thì trả cả file
     * @return self|null null = trả cả file (200)
     */
    public static function from(?string $range, ?string $ifRange, string $etag, int $size): ?self
    {
        if ($range === null || ($ifRange !== null && $ifRange !== $etag)) {
            return null;
        }
        if (preg_match('/^bytes=(\d{1,19})-(\d{0,19})$/', $range, $parts) !== 1) {
            return null;
        }
        $start = (int) $parts[1];
        $end = $parts[2] === '' ? $size - 1 : min((int) $parts[2], $size - 1);
        if ($start >= $size) {
            throw new CloudApiException(CloudErrorCode::RangeNotSatisfiable);
        }

        return $end < $start ? null : new self($start, $end);
    }

    public function length(): int
    {
        return $this->end - $this->start + 1;
    }

    public function contentRange(int $size): string
    {
        return "bytes {$this->start}-{$this->end}/{$size}";
    }
}
