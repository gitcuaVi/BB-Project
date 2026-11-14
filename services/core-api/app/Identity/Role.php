<?php

declare(strict_types=1);

namespace App\Identity;

/** Role người dùng web. Scope suy ra từ role (least privilege), không do client tự khai. */
enum Role: string
{
    case Admin = 'admin';
    case Editor = 'editor';
    case Streamer = 'streamer';

    /** @return list<string> */
    public function scopes(): array
    {
        return match ($this) {
            self::Admin => ['account.read', 'devices.manage', 'catalog.read', 'catalog.write', 'catalog.publish', 'users.manage', 'reports.read'],
            self::Editor => ['account.read', 'catalog.read', 'catalog.write'],
            self::Streamer => ['account.read', 'devices.manage'],
        };
    }
}
