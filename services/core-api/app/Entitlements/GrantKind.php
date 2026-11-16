<?php

declare(strict_types=1);

namespace App\Entitlements;

enum GrantKind: string
{
    case GamePack = 'game_pack';
    case Theme = 'theme';
    case Voice = 'voice';
}
