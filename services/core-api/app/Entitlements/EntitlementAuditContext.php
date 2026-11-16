<?php

declare(strict_types=1);

namespace App\Entitlements;

use App\Models\User;

final readonly class EntitlementAuditContext
{
    public function __construct(public User $actor, public string $requestId) {}
}
