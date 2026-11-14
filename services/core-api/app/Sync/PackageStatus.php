<?php

declare(strict_types=1);

namespace App\Sync;

/** Trạng thái version đã publish; chỉ tiến available → deprecated → revoked. */
enum PackageStatus: string
{
    case Available = 'available';
    case Deprecated = 'deprecated';
    case Revoked = 'revoked';

    public function rank(): int
    {
        return match ($this) {
            self::Available => 0,
            self::Deprecated => 1,
            self::Revoked => 2,
        };
    }

    /** Version revoked không được phục vụ tải; deprecated vẫn tải và chạy được. */
    public function isDownloadable(): bool
    {
        return $this !== self::Revoked;
    }
}
