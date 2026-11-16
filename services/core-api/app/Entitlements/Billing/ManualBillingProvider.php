<?php

declare(strict_types=1);

namespace App\Entitlements\Billing;

use App\Entitlements\Plan;
use App\Models\Subscription;
use App\Models\User;
use Carbon\CarbonImmutable;

/** Plan do admin đặt thủ công (bảng subscriptions, source manual). */
final class ManualBillingProvider implements BillingProvider
{
    public function activeSubscription(User $user, CarbonImmutable $now): ?SubscriptionState
    {
        $subscription = Subscription::query()->whereKey($user->id)->first();
        if ($subscription === null || ($subscription->expires_at !== null && $subscription->expires_at <= $now)) {
            return null;
        }

        return new SubscriptionState(Plan::from($subscription->plan), $subscription->expires_at, 'manual');
    }
}
