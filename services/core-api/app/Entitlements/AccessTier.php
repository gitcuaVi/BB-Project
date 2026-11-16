<?php

declare(strict_types=1);

namespace App\Entitlements;

/** access_tier của game pack: premium cần Pro hoặc grant game_pack. */
enum AccessTier: string
{
    case Free = 'free';
    case Premium = 'premium';
}
