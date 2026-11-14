<?php

declare(strict_types=1);

namespace Tests\Feature\Catalog;

use App\Identity\Role;

final class CatalogCrudTest extends CatalogTestCase
{
    public function test_editor_manages_categories_and_game_packs(): void
    {
        $categoryId = $this->createCategory();
        $this->withToken($this->editorToken)->putJson("/v1/catalog/categories/{$categoryId}", ['schema_version' => 1, 'title' => 'Tiếng Anh', 'description' => 'Từ vựng'])->assertOk();
        $packId = $this->createGamePack($categoryId);

        $categories = $this->withToken($this->editorToken)->getJson('/v1/catalog/categories');
        $this->assertContract($categories, 'catalog-category-list-response');
        $this->assertSame(1, $categories->json('categories.0.game_pack_count'));
        $this->assertSame('Tiếng Anh', $categories->json('categories.0.title'));

        $packs = $this->withToken($this->editorToken)->getJson("/v1/catalog/game-packs?category_id={$categoryId}");
        $this->assertContract($packs, 'catalog-game-pack-list-response');
        $this->assertSame([$packId], array_column($packs->json('game_packs'), 'game_pack_id'));
        $this->assertDatabaseHas('audit_logs', ['action' => 'catalog_game_pack_created', 'subject_id' => $packId]);
    }

    public function test_streamer_has_no_catalog_access(): void
    {
        $streamer = $this->loginAs($this->user(Role::Streamer));
        $this->assertCloudError($this->withToken($streamer)->getJson('/v1/catalog/categories'), 403, 'insufficient_scope');
        $this->assertCloudError($this->withToken($streamer)->postJson('/v1/catalog/categories', ['schema_version' => 1, 'title' => 'X']), 403, 'insufficient_scope');
    }

    public function test_unknown_items_report_catalog_item_not_found(): void
    {
        $response = $this->withToken($this->editorToken)->postJson('/v1/catalog/game-packs', ['schema_version' => 1, 'category_id' => 'missing', 'title' => 'X']);
        $this->assertCloudError($response, 404, 'catalog_item_not_found');
        $this->assertCloudError($this->withToken($this->editorToken)->getJson('/v1/catalog/game-packs/missing'), 404, 'catalog_item_not_found');
    }

    public function test_archived_game_pack_is_read_only_and_archive_is_idempotent(): void
    {
        $packId = $this->createGamePack();
        $first = $this->withToken($this->editorToken)->postJson("/v1/catalog/game-packs/{$packId}/archive");
        $first->assertOk();
        $this->assertSame('archived', $first->json('game_pack.status'));
        $this->withToken($this->editorToken)->postJson("/v1/catalog/game-packs/{$packId}/archive")->assertOk();

        $this->assertCloudError($this->postQuestion($packId, self::exactWord()), 409, 'game_pack_archived');
        $update = $this->withToken($this->editorToken)->putJson("/v1/catalog/game-packs/{$packId}", ['schema_version' => 1, 'category_id' => $this->createCategory('Khác'), 'title' => 'Y']);
        $this->assertCloudError($update, 409, 'game_pack_archived');
    }

    public function test_client_cannot_set_status_or_ids_through_the_body(): void
    {
        $response = $this->withToken($this->editorToken)->postJson('/v1/catalog/game-packs', ['schema_version' => 1, 'category_id' => $this->createCategory(), 'title' => 'X', 'status' => 'archived']);
        $this->assertCloudError($response, 400, 'invalid_request');
    }
}
