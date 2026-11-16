<?php

declare(strict_types=1);

namespace Tests\Feature\Entitlements;

use App\Contracts\ContractValidator;
use App\Models\Device;
use App\Publishing\PackageSigner;
use Illuminate\Testing\TestResponse;
use Symfony\Component\HttpFoundation\Response as HttpResponse;
use Tests\Feature\Sync\StudioSyncTestCase;
use Tests\Support\StudioEntitlementEvaluator;

abstract class EntitlementTestCase extends StudioSyncTestCase
{
    protected string $streamerId;

    protected function setUp(): void
    {
        parent::setUp();
        // Device của StudioSyncTestCase thuộc một streamer; lấy id của chủ device.
        $this->streamerId = Device::query()->whereKey($this->deviceId)->sole()->user_id;
    }

    /** @return TestResponse<HttpResponse> */
    protected function snapshot(): TestResponse
    {
        return $this->flushHeaders()->withToken($this->deviceToken)->withHeader('Studio-Version', '1.2.0')->getJson('/v1/entitlements/snapshot');
    }

    /**
     * @param  array<string, mixed>  $body
     * @return TestResponse<HttpResponse>
     */
    protected function setPlan(array $body, ?string $userId = null): TestResponse
    {
        return $this->flushHeaders()->withToken($this->adminToken)->putJson('/v1/admin/users/'.($userId ?? $this->streamerId).'/subscription', ['schema_version' => 1, ...$body]);
    }

    /**
     * @param  array<string, mixed>  $body
     * @return TestResponse<HttpResponse>
     */
    protected function grant(array $body): TestResponse
    {
        return $this->flushHeaders()->withToken($this->adminToken)->postJson("/v1/admin/users/{$this->streamerId}/grants", ['schema_version' => 1, ...$body]);
    }

    protected function evaluator(?string $deviceId = null): StudioEntitlementEvaluator
    {
        $publicKey = $this->app->make(PackageSigner::class)->publicKey();

        return new StudioEntitlementEvaluator($this->app->make(ContractValidator::class), [self::KEY_ID => $publicKey], $deviceId ?? $this->deviceId);
    }

    /** Game pack premium đã publish; trả về package_id. */
    protected function publishPremiumPack(): string
    {
        $category = $this->createCategory();
        $created = $this->flushHeaders()->withToken($this->editorToken)->postJson('/v1/catalog/game-packs', ['schema_version' => 1, 'category_id' => $category, 'title' => 'Động vật hoang dã', 'access_tier' => 'premium']);
        $created->assertCreated();
        $this->assertContract($created, 'catalog-game-pack-response');
        $packId = (string) $created->json('game_pack.game_pack_id');
        $this->postQuestion($packId, self::exactWord())->assertCreated();

        return (string) $this->publishNew($packId)['package_id'];
    }
}
