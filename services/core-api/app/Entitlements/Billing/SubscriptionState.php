<?php

declare(strict_types=1);

namespace App\Entitlements\Billing;

use App\Entitlements\Plan;
use Carbon\CarbonImmutable;

/** Plan đang có hiệu lực theo billing provider. */
final readonly class SubscriptionState
{
    /** @param  'manual'|'billing'  $source */
    public function __construct(
        public Plan $plan,
        public ?CarbonImmutable $expiresAt,
        public string $source,
    ) {}
}
