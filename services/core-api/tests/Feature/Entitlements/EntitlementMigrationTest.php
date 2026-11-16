<?php

declare(strict_types=1);

namespace Tests\Feature\Entitlements;

use App\Entitlements\AccessTier;
use App\Models\GamePack;
use App\Models\PublishedVersion;
use Illuminate\Support\Facades\Artisan;
use Illuminate\Support\Facades\Schema;

final class EntitlementMigrationTest extends EntitlementTestCase
{
    public function test_migration_can_be_reversed_and_reapplied_without_changing_published_content(): void
    {
        $packId = $this->publishablePack();
        $published = $this->publishNew($packId);
        $uri = "/v1/packages/{$published['package_id']}/manifest";
        $manifestBefore = $this->deviceGet($uri)->assertOk()->getContent();

        $migrationPath = 'database/migrations/2026_11_15_000500_create_entitlement_tables.php';
        $this->assertSame(0, Artisan::call('migrate:rollback', ['--path' => $migrationPath, '--step' => 1]));
        $this->assertFalse(Schema::hasTable('subscriptions'));
        $this->assertFalse(Schema::hasTable('entitlement_grants'));
        $this->assertFalse(Schema::hasColumn('game_packs', 'access_tier'));
        $this->assertFalse(Schema::hasColumn('published_versions', 'access_tier'));

        $this->assertSame(0, Artisan::call('migrate', ['--path' => $migrationPath]));
        $this->assertTrue(Schema::hasTable('subscriptions'));
        $this->assertTrue(Schema::hasTable('entitlement_grants'));
        $this->assertSame(AccessTier::Free, GamePack::query()->whereKey($packId)->sole()->access_tier);
        $this->assertSame(AccessTier::Free, PublishedVersion::query()->whereKey($published['package_id'])->sole()->access_tier);
        $this->assertSame($manifestBefore, $this->deviceGet($uri)->assertOk()->getContent());
    }
}
