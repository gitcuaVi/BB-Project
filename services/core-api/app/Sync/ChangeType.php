<?php

declare(strict_types=1);

namespace App\Sync;

/** change_type của sync-changes; mỗi loại đưa package tới đúng một trạng thái. */
enum ChangeType: string
{
    case Published = 'package_published';
    case Deprecated = 'package_deprecated';
    case Revoked = 'package_revoked';

    public function status(): PackageStatus
    {
        return match ($this) {
            self::Published => PackageStatus::Available,
            self::Deprecated => PackageStatus::Deprecated,
            self::Revoked => PackageStatus::Revoked,
        };
    }
}
