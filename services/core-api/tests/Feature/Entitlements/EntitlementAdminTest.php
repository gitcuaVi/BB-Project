<?php

declare(strict_types=1);

namespace Tests\Feature\Entitlements;

use App\Models\AuditLog;
use App\Models\Device;
use App\Models\EntitlementGrant;
use App\Models\PublishedVersion;
use App\Models\Subscription;
use App\Models\User;
use Carbon\CarbonImmutable;
use PHPUnit\Framework\Attributes\DataProvider;
use RuntimeException;

final class EntitlementAdminTest extends EntitlementTestCase
{
    /** @return array<string, array{'subscription'|'grant'|'revoke'}> */
    public static function mutations(): array
    {
        return ['subscription' => ['subscription'], 'grant' => ['grant'], 'revoke' => ['revoke']];
    }

    /** @param 'subscription'|'grant'|'revoke' $mutation */
    #[DataProvider('mutations')]
    public function test_entitlement_mutation_and_audit_roll_back_together(string $mutation): void
    {
        if ($mutation === 'revoke') {
            $this->grant(['kind' => 'voice', 'item_id' => 'narrator'])->assertOk();
        }
        $auditCount = AuditLog::query()->count();
        AuditLog::created(static function (AuditLog $audit): void {
            if (str_starts_with($audit->action, 'entitlement_')) {
                throw new RuntimeException('Simulated audit storage failure');
            }
        });

        $response = match ($mutation) {
            'subscription' => $this->setPlan(['plan' => 'pro']),
            'grant' => $this->grant(['kind' => 'voice', 'item_id' => 'narrator']),
            'revoke' => $this->flushHeaders()->withToken($this->adminToken)->deleteJson("/v1/admin/users/{$this->streamerId}/grants/voice/narrator"),
        };

        $response->assertStatus(500);
        $this->assertSame(0, Subscription::query()->where('user_id', $this->streamerId)->count());
        $this->assertSame($mutation === 'revoke' ? 1 : 0, EntitlementGrant::query()->where('user_id', $this->streamerId)->count());
        $this->assertSame($auditCount, AuditLog::query()->count());
    }

    public function test_admin_sets_plan_and_grants_idempotently_with_audit(): void
    {
        $pro = $this->setPlan(['plan' => 'pro']);
        $pro->assertOk();
        $this->assertContract($pro, 'account-entitlements-response');
        $this->assertSame(['pro', 'manual', true], [$pro->json('plan'), $pro->json('plan_source'), $pro->json('capabilities.ai_voice')]);
        $this->setPlan(['plan' => 'pro'])->assertOk();

        $grant = $this->grant(['kind' => 'voice', 'item_id' => 'voice-narrator-vi', 'expires_at' => '2030-01-01T00:00:00.000Z']);
        $this->assertContract($grant, 'account-entitlements-response');
        $this->grant(['kind' => 'voice', 'item_id' => 'voice-narrator-vi', 'expires_at' => '2031-01-01T00:00:00.000Z'])->assertOk();
        $this->assertSame([['kind' => 'voice', 'item_id' => 'voice-narrator-vi', 'expires_at' => '2031-01-01T00:00:00.000Z']], $this->snapshot()->json('grants'));

        $revoked = $this->flushHeaders()->withToken($this->adminToken)->deleteJson("/v1/admin/users/{$this->streamerId}/grants/voice/voice-narrator-vi");
        $revoked->assertOk();
        $this->assertSame([], $revoked->json('grants'));
        $this->flushHeaders()->withToken($this->adminToken)->deleteJson("/v1/admin/users/{$this->streamerId}/grants/voice/voice-narrator-vi")->assertOk();

        $this->assertSame([2, 2, 1], [
            AuditLog::query()->where('action', 'entitlement_plan_set')->count(),
            AuditLog::query()->where('action', 'entitlement_granted')->count(),
            AuditLog::query()->where('action', 'entitlement_revoked')->count(),
        ]);
    }

    public function test_streamer_sees_own_entitlements_and_expired_items_drop_out(): void
    {
        $owner = User::query()->whereKey($this->streamerId)->sole();
        $token = $this->loginAs($owner);
        $mine = $this->flushHeaders()->withToken($token)->getJson('/v1/me/entitlements');
        $mine->assertOk();
        $this->assertContract($mine, 'account-entitlements-response');
        $this->assertSame(['free', 'default', []], [$mine->json('plan'), $mine->json('plan_source'), $mine->json('grants')]);

        // Plan và grant hết hạn không còn hiệu lực (kiểm ở server, không chờ client).
        Subscription::query()->create(['user_id' => $owner->id, 'plan' => 'pro', 'source' => 'manual', 'expires_at' => CarbonImmutable::now('UTC')->subMinute()]);
        EntitlementGrant::query()->create(['user_id' => $owner->id, 'kind' => 'theme', 'item_id' => 'neon', 'expires_at' => CarbonImmutable::now('UTC')->subMinute()]);
        $expired = $this->flushHeaders()->withToken($token)->getJson('/v1/me/entitlements');
        $this->assertSame(['free', 'default', []], [$expired->json('plan'), $expired->json('plan_source'), $expired->json('grants')]);
    }

    public function test_only_users_manage_may_change_entitlements(): void
    {
        $owner = User::query()->whereKey($this->streamerId)->sole();
        $streamer = $this->loginAs($owner);
        $this->assertCloudError($this->flushHeaders()->withToken($streamer)->putJson("/v1/admin/users/{$owner->id}/subscription", ['schema_version' => 1, 'plan' => 'pro']), 403, 'insufficient_scope');
        $this->assertCloudError($this->flushHeaders()->withToken($this->editorToken)->postJson("/v1/admin/users/{$owner->id}/grants", ['schema_version' => 1, 'kind' => 'game_pack', 'item_id' => 'x']), 403, 'insufficient_scope');
        $this->assertCloudError($this->setPlan(['plan' => 'pro'], 'missing-user'), 404, 'user_not_found');
        $this->assertCloudError($this->setPlan(['plan' => 'free', 'expires_at' => '2030-01-01T00:00:00.000Z']), 400, 'invalid_request');
        $this->assertCloudError($this->setPlan(['plan' => 'pro', 'expires_at' => '2020-01-01T00:00:00.000Z']), 400, 'invalid_request');
        $this->assertCloudError($this->flushHeaders()->withToken($this->adminToken)->deleteJson("/v1/admin/users/{$owner->id}/grants/sticker/x"), 400, 'invalid_request');
    }

    public function test_premium_packages_are_served_only_with_an_entitlement(): void
    {
        $packageId = $this->publishPremiumPack();
        $manifest = $this->flushHeaders()->withToken($this->adminToken)->getJson('/v1/catalog/game-packs/'.$this->packOf($packageId).'/versions/1.0.0')->json('manifest');
        $this->assertSame('premium', $manifest['access_tier']);
        $sha = $manifest['files'][0]['sha256'];

        $this->assertCloudError($this->flushHeaders()->withToken($this->deviceToken)->getJson("/v1/packages/{$packageId}/manifest"), 403, 'entitlement_required');
        $this->assertCloudError($this->flushHeaders()->withToken($this->deviceToken)->getJson("/v1/packages/{$packageId}/files/{$sha}"), 403, 'entitlement_required');

        // Grant đúng game pack mở khóa riêng pack đó.
        $this->grant(['kind' => 'game_pack', 'item_id' => $this->packOf($packageId)])->assertOk();
        $this->deviceGet("/v1/packages/{$packageId}/manifest")->assertOk();
        $this->flushHeaders()->withToken($this->adminToken)->deleteJson("/v1/admin/users/{$this->streamerId}/grants/game_pack/".$this->packOf($packageId))->assertOk();
        $this->assertCloudError($this->flushHeaders()->withToken($this->deviceToken)->getJson("/v1/packages/{$packageId}/manifest"), 403, 'entitlement_required');

        // Pro mở mọi pack premium; tài khoản khác không hưởng ké.
        $this->setPlan(['plan' => 'pro'])->assertOk();
        $this->deviceGet("/v1/packages/{$packageId}/files/{$sha}")->assertOk();
        $other = $this->activateDevice($this->activationCodeFor($this->user()));
        $this->assertCloudError($this->flushHeaders()->withToken((string) $other['access_token'])->getJson("/v1/packages/{$packageId}/manifest"), 403, 'entitlement_required');
        $this->assertNotSame($this->streamerId, Device::query()->whereKey($other['device_id'])->sole()->user_id);
    }

    public function test_free_packs_never_need_an_entitlement_and_tier_change_is_a_new_version(): void
    {
        $packId = $this->publishablePack();
        $free = $this->publishNew($packId);
        $this->deviceGet("/v1/packages/{$free['package_id']}/manifest")->assertOk();

        $category = $this->flushHeaders()->withToken($this->editorToken)->getJson("/v1/catalog/game-packs/{$packId}")->json('game_pack.category_id');
        $this->flushHeaders()->withToken($this->editorToken)->putJson("/v1/catalog/game-packs/{$packId}", ['schema_version' => 1, 'category_id' => $category, 'title' => 'Đồ vật trong nhà', 'access_tier' => 'premium'])->assertOk();
        $premium = $this->publishNew($packId);
        $this->assertSame(['1.0.1', 'patch'], [$premium['game_pack_version'], $premium['version_bump']]);
        // Version free cũ vẫn tải được; version premium mới thì không.
        $this->deviceGet("/v1/packages/{$free['package_id']}/manifest")->assertOk();
        $this->assertCloudError($this->flushHeaders()->withToken($this->deviceToken)->getJson("/v1/packages/{$premium['package_id']}/manifest"), 403, 'entitlement_required');
    }

    private function packOf(string $packageId): string
    {
        return PublishedVersion::query()->whereKey($packageId)->sole()->game_pack_id;
    }
}
