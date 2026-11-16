<?php

declare(strict_types=1);

namespace Tests\Feature\Entitlements;

use App\Contracts\ContractValidator;
use App\Entitlements\CapabilityMatrix;
use App\Entitlements\Plan;
use Carbon\CarbonImmutable;
use DateTimeImmutable;
use Tests\Support\StudioEntitlementEvaluator;

/**
 * Nghiệm thu: "mất cloud ngắn không cắt phiên đang chạy" (snapshot đã ký + grace + chốt capability
 * khi start) và "không tin entitlement do client tự khai" (chữ ký, device, server tự tính).
 */
final class EntitlementSnapshotTest extends EntitlementTestCase
{
    public function test_php_rules_agree_with_every_shared_entitlement_scenario(): void
    {
        $paths = glob(config('core.contracts_path').'/fixtures/scenarios/entitlements/*.json') ?: [];
        $this->assertGreaterThanOrEqual(11, count($paths));
        foreach ($paths as $path) {
            $scenario = json_decode((string) file_get_contents($path), true, 64, JSON_THROW_ON_ERROR);
            if ($scenario['snapshot_text'] !== null) {
                // Ma trận Free của server phải trùng BUILT_IN_FREE mà Studio đóng gói sẵn.
                $this->assertSame(CapabilityMatrix::for(Plan::Free), json_decode($scenario['snapshot_text'], true)['fallback_capabilities'], basename($path));
            }
            $evaluator = new StudioEntitlementEvaluator($this->app->make(ContractValidator::class), $scenario['trusted_public_keys'], $scenario['device_id']);
            $pinned = null;
            foreach ($scenario['steps'] as $step) {
                $now = (new DateTimeImmutable($scenario['issued_at']))->modify('+'.$step['at_hours'].' hours');
                $latest = $evaluator->evaluate($scenario['snapshot_text'], $now);
                $effective = match ($step['phase']) {
                    'session_start' => $pinned = $latest,
                    'during_session' => $pinned ?? $latest,
                    default => $latest,
                };
                if ($step['phase'] === 'session_end') {
                    $pinned = null;
                }
                $actual = array_filter([
                    'source' => $effective['source'],
                    'reason' => $effective['reason'] ?? null,
                    'plan' => $effective['plan'],
                    'max_platforms' => $effective['capabilities']['max_platforms'],
                    'can_use_premium_pack' => StudioEntitlementEvaluator::canUsePremiumPack($effective, $scenario['premium_game_pack_id']),
                ], fn (mixed $value) => $value !== null);
                $this->assertSame($step['expected'], $actual, basename($path)." {$step['phase']} +{$step['at_hours']}h");
            }
        }
    }

    public function test_free_account_gets_a_signed_free_snapshot(): void
    {
        $response = $this->snapshot();
        $response->assertOk()->assertHeader('Cache-Control', 'no-store, private');
        $this->assertContract($response, 'entitlement-snapshot');
        $this->assertSame(['free', CapabilityMatrix::for(Plan::Free), $this->deviceId], [$response->json('plan'), $response->json('capabilities'), $response->json('device_id')]);

        $decision = $this->evaluator()->evaluate((string) $response->getContent(), new DateTimeImmutable);
        $this->assertSame(['snapshot', 'free'], [$decision['source'], $decision['plan']]);
    }

    public function test_pro_snapshot_survives_a_short_outage_and_running_sessions_keep_pro(): void
    {
        $this->setPlan(['plan' => 'pro'])->assertOk();
        $response = $this->snapshot();
        $this->assertContract($response, 'entitlement-snapshot');
        $text = (string) $response->getContent();
        $issued = new DateTimeImmutable($response->json('issued_at'));
        $this->assertEquals($issued->modify('+72 hours'), new DateTimeImmutable($response->json('valid_until')));

        $evaluator = $this->evaluator();
        // Mất cloud 70 giờ: vẫn start phiên Pro bằng snapshot cũ.
        $atStart = $evaluator->evaluate($text, $issued->modify('+70 hours'));
        $this->assertSame(['snapshot', 'pro', 3], [$atStart['source'], $atStart['plan'], $atStart['capabilities']['max_platforms']]);
        // Snapshot hết hạn giữa phiên: phiên đang chạy giữ capability đã chốt (Studio rule), phiên mới là Free.
        $later = $evaluator->evaluate($text, $issued->modify('+73 hours'));
        $this->assertSame(['fallback', 'snapshot_expired', CapabilityMatrix::for(Plan::Free)], [$later['source'], $later['reason'] ?? null, $later['capabilities']]);
    }

    public function test_plan_expiry_caps_the_offline_grace(): void
    {
        $expires = CarbonImmutable::now('UTC')->addHours(5)->startOfSecond();
        $this->setPlan(['plan' => 'pro', 'expires_at' => $expires->format('Y-m-d\TH:i:s.v\Z')])->assertOk();
        $response = $this->snapshot();
        $this->assertContract($response, 'entitlement-snapshot');
        $this->assertSame($response->json('plan_expires_at'), $response->json('valid_until'));
        $after = $this->evaluator()->evaluate((string) $response->getContent(), $expires->addMinute()->toDateTimeImmutable());
        $this->assertSame('snapshot_expired', $after['reason'] ?? null);
    }

    public function test_client_cannot_raise_its_own_entitlements(): void
    {
        $text = (string) $this->snapshot()->getContent();
        // Sửa plan/capability trong file local: chữ ký không còn khớp.
        $forged = json_decode($text, true);
        $forged['plan'] = 'pro';
        $forged['capabilities'] = CapabilityMatrix::for(Plan::Pro);
        $decision = $this->evaluator()->evaluate((string) json_encode($forged), new DateTimeImmutable);
        $this->assertSame(['fallback', 'signature_invalid', 'free'], [$decision['source'], $decision['reason'] ?? null, $decision['plan']]);
        // Chép snapshot sang máy khác.
        $this->assertSame('device_mismatch', $this->evaluator('device-other')->evaluate($text, new DateTimeImmutable)['reason'] ?? null);
        // Server bỏ qua mọi claim client gửi kèm request.
        $claimed = $this->flushHeaders()->withToken($this->deviceToken)->withHeaders(['Studio-Version' => '1.2.0', 'X-Plan' => 'pro'])->getJson('/v1/entitlements/snapshot?plan=pro&max_platforms=3');
        $this->assertSame('free', $claimed->json('plan'));
    }

    public function test_snapshot_requires_a_device_token_and_studio_version(): void
    {
        $this->assertCloudError($this->flushHeaders()->withToken($this->deviceToken)->getJson('/v1/entitlements/snapshot'), 400, 'invalid_request');
        $this->assertCloudError($this->flushHeaders()->withToken($this->adminToken)->withHeader('Studio-Version', '1.2.0')->getJson('/v1/entitlements/snapshot'), 401, 'invalid_token');
        config(['core.packages.signing_seed' => null]);
        $this->assertCloudError($this->snapshot(), 503, 'service_unavailable');
    }
}
