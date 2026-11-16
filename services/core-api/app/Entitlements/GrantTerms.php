<?php

declare(strict_types=1);

namespace App\Entitlements;

use Carbon\CarbonImmutable;

final readonly class GrantTerms
{
    public function __construct(
        public GrantKind $kind,
        public string $itemId,
        public ?CarbonImmutable $expiresAt,
    ) {}
}
