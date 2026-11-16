<?php

declare(strict_types=1);

namespace App\Entitlements\Billing;

use App\Models\User;
use Carbon\CarbonImmutable;

/**
 * Nguồn plan của tài khoản. Phần còn lại của hệ thống chỉ thấy interface này, nên thêm billing thật
 * (Stripe, App Store…) là thêm implementation, không đổi contract hay entitlement logic.
 */
interface BillingProvider
{
    /** Plan còn hiệu lực tại $now, hoặc null nếu không có (→ Free mặc định). */
    public function activeSubscription(User $user, CarbonImmutable $now): ?SubscriptionState;
}
