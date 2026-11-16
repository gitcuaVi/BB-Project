<?php

declare(strict_types=1);

namespace App\Entitlements;

use App\Entitlements\Billing\BillingProvider;
use App\Models\EntitlementGrant;
use App\Models\User;
use Carbon\CarbonImmutable;

/**
 * Tính quyền hiệu lực chỉ từ dữ liệu server (billing provider + grant). Không có đường nào nhận
 * plan/capability do client khai.
 */
final class EntitlementResolver
{
    public function __construct(private readonly BillingProvider $billing) {}

    public function resolve(User $user, ?CarbonImmutable $now = null): AccountEntitlements
    {
        $now ??= CarbonImmutable::now('UTC');
        $subscription = $this->billing->activeSubscription($user, $now);
        $grants = EntitlementGrant::query()
            ->where('user_id', $user->id)
            ->where(fn ($query) => $query->whereNull('expires_at')->orWhere('expires_at', '>', $now))
            ->orderBy('kind')->orderBy('item_id')
            ->get()->all();

        return new AccountEntitlements(
            $user->id,
            $subscription->plan ?? Plan::Free,
            $subscription?->expiresAt,
            $subscription->source ?? 'default',
            array_values($grants),
        );
    }
}
