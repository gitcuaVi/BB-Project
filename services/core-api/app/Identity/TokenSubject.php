<?php

declare(strict_types=1);

namespace App\Identity;

enum TokenSubject: string
{
    case User = 'user';
    case Device = 'device';

    /** Device token chỉ có scope Studio, không bao giờ có quyền authoring/admin. */
    public const DEVICE_SCOPES = ['studio.sync.read', 'studio.package.download', 'studio.summary.write'];
}
