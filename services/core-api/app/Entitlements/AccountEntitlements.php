<?php

declare(strict_types=1);

namespace App\Entitlements;

use App\Models\EntitlementGrant;
use App\Support\UtcTime;
use Carbon\CarbonImmutable;

/** Quyền hiệu lực của một tài khoản tại một thời điểm (đã lọc grant hết hạn). */
final readonly class AccountEntitlements
{
    /**
     * @param  'default'|'manual'|'billing'  $source
     * @param  list<EntitlementGrant>  $grants
     */
    public function __construct(
        public string $accountId,
        public Plan $plan,
        public ?CarbonImmutable $planExpiresAt,
        public string $source,
        public array $grants,
    ) {}

    /** @return array{max_platforms: int, max_questions_per_session: int, ai_voice: bool, custom_themes: bool, all_premium_packs: bool} */
    public function capabilities(): array
    {
        return CapabilityMatrix::for($this->plan);
    }

    public function canUseGamePack(string $gamePackId, AccessTier $tier): bool
    {
        if ($tier === AccessTier::Free || $this->capabilities()['all_premium_packs']) {
            return true;
        }
        foreach ($this->grants as $grant) {
            if ($grant->kind === GrantKind::GamePack && $grant->item_id === $gamePackId) {
                return true;
            }
        }

        return false;
    }

    /** @return list<array<string, string>> grant theo contract, thứ tự ổn định */
    public function grantsForContract(): array
    {
        $grants = array_map(fn (EntitlementGrant $grant) => array_filter([
            'kind' => $grant->kind->value,
            'item_id' => $grant->item_id,
            'expires_at' => $grant->expires_at === null ? null : UtcTime::format($grant->expires_at),
        ], fn (?string $value) => $value !== null), $this->grants);
        usort($grants, fn (array $left, array $right) => [$left['kind'], $left['item_id']] <=> [$right['kind'], $right['item_id']]);

        return $grants;
    }

    /** @return array<string, mixed> account-entitlements-response.v1 */
    public function toContract(): array
    {
        return array_filter([
            'schema_version' => 1,
            'account_id' => $this->accountId,
            'plan' => $this->plan->value,
            'plan_expires_at' => $this->planExpiresAt === null ? null : UtcTime::format($this->planExpiresAt),
            'plan_source' => $this->source,
            'capabilities' => $this->capabilities(),
            'grants' => $this->grantsForContract(),
        ], fn (mixed $value) => $value !== null);
    }
}
