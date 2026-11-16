<?php

declare(strict_types=1);

namespace App\Entitlements;

/**
 * Ma trận Free/Pro (ADR 0009). Nguồn thật duy nhất của capability: Studio nhận qua snapshot đã ký,
 * không tự suy ra. Free phải trùng BUILT_IN_FREE của contracts/tests/entitlement-rules.ts.
 */
final class CapabilityMatrix
{
    /** @return array{max_platforms: int, max_questions_per_session: int, ai_voice: bool, custom_themes: bool, all_premium_packs: bool} */
    public static function for(Plan $plan): array
    {
        return match ($plan) {
            Plan::Free => ['max_platforms' => 1, 'max_questions_per_session' => 30, 'ai_voice' => false, 'custom_themes' => false, 'all_premium_packs' => false],
            Plan::Pro => ['max_platforms' => 3, 'max_questions_per_session' => 500, 'ai_voice' => true, 'custom_themes' => true, 'all_premium_packs' => true],
        };
    }
}
