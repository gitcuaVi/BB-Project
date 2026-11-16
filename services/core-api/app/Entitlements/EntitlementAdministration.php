<?php

declare(strict_types=1);

namespace App\Entitlements;

use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Identity\AuditLogger;
use App\Identity\TokenSubject;
use App\Models\EntitlementGrant;
use App\Models\Subscription;
use App\Models\User;
use Carbon\CarbonImmutable;
use Illuminate\Support\Facades\DB;

/** Thay đổi quyền và audit phải commit hoặc rollback cùng nhau (12.06). */
final class EntitlementAdministration
{
    public function __construct(private readonly AuditLogger $audit) {}

    public function setSubscription(User $subject, Plan $plan, ?CarbonImmutable $expiresAt, EntitlementAuditContext $context): void
    {
        if ($expiresAt !== null && $expiresAt <= CarbonImmutable::now('UTC')) {
            throw new CloudApiException(CloudErrorCode::InvalidRequest, 'expires_at must be in the future');
        }
        DB::transaction(function () use ($subject, $plan, $expiresAt, $context): void {
            self::lockAccount($subject);
            Subscription::query()->updateOrCreate(['user_id' => $subject->id], ['plan' => $plan->value, 'source' => 'manual', 'expires_at' => $expiresAt]);
            $this->record('entitlement_plan_set', $subject, $context);
        });
    }

    public function grant(User $subject, GrantTerms $terms, EntitlementAuditContext $context): void
    {
        DB::transaction(function () use ($subject, $terms, $context): void {
            self::lockAccount($subject);
            EntitlementGrant::query()->updateOrCreate(
                ['user_id' => $subject->id, 'kind' => $terms->kind, 'item_id' => $terms->itemId],
                ['expires_at' => $terms->expiresAt],
            );
            $this->record('entitlement_granted', $subject, $context);
        });
    }

    public function revokeGrant(User $subject, GrantKind $kind, string $itemId, EntitlementAuditContext $context): void
    {
        DB::transaction(function () use ($subject, $kind, $itemId, $context): void {
            self::lockAccount($subject);
            $deleted = EntitlementGrant::query()->where('user_id', $subject->id)->where('kind', $kind)->where('item_id', $itemId)->delete();
            if ($deleted > 0) {
                $this->record('entitlement_revoked', $subject, $context);
            }
        });
    }

    private static function lockAccount(User $subject): void
    {
        // Khóa một dòng ổn định cả khi subscription/grant chưa tồn tại; serialize admin retries.
        User::query()->whereKey($subject->id)->lockForUpdate()->sole();
    }

    private function record(string $action, User $subject, EntitlementAuditContext $context): void
    {
        $this->audit->record($action, TokenSubject::User, $context->actor->id, 'user', $subject->id, $context->requestId);
    }
}
