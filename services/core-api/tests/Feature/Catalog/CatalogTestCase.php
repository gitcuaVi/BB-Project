<?php

declare(strict_types=1);

namespace Tests\Feature\Catalog;

use App\Identity\Role;
use Illuminate\Http\UploadedFile;
use Illuminate\Support\Facades\Storage;
use Illuminate\Testing\TestResponse;
use Symfony\Component\HttpFoundation\Response as HttpResponse;
use Tests\Feature\Identity\IdentityTestCase;

abstract class CatalogTestCase extends IdentityTestCase
{
    /** PNG 1×1 hợp lệ. */
    protected const PNG_1X1 = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==';

    protected string $editorToken;

    protected function setUp(): void
    {
        parent::setUp();
        Storage::fake('local');
        $this->editorToken = $this->loginAs($this->user(Role::Editor));
    }

    protected function createCategory(string $title = 'Học tiếng Anh'): string
    {
        $response = $this->withToken($this->editorToken)->postJson('/v1/catalog/categories', ['schema_version' => 1, 'title' => $title]);
        $response->assertCreated();
        $this->assertContract($response, 'catalog-category-response');

        return (string) $response->json('category.category_id');
    }

    protected function createGamePack(?string $categoryId = null): string
    {
        $response = $this->withToken($this->editorToken)->postJson('/v1/catalog/game-packs', ['schema_version' => 1, 'category_id' => $categoryId ?? $this->createCategory(), 'title' => 'Đồ vật trong nhà']);
        $response->assertCreated();
        $this->assertContract($response, 'catalog-game-pack-response');

        return (string) $response->json('game_pack.game_pack_id');
    }

    /**
     * @param  array<string, mixed>  $overrides
     * @return array<string, mixed>
     */
    protected static function exactWord(array $overrides = []): array
    {
        return [...[
            'question_type' => 'exact_word',
            'prompt' => 'Cái bật lửa tiếng Anh là gì?',
            'answer' => 'LIGHTER',
            'display_pattern' => 'L_G____',
            'duration_ms' => 10000,
            'base_score' => 100,
            'difficulty' => 'normal',
            'is_enabled' => true,
        ], ...$overrides];
    }

    /**
     * @param  array<string, mixed>  $question
     * @return TestResponse<HttpResponse>
     */
    protected function postQuestion(string $packId, array $question, ?int $position = null): TestResponse
    {
        $body = ['schema_version' => 1, 'question' => $question] + ($position === null ? [] : ['position' => $position]);

        return $this->withToken($this->editorToken)->postJson("/v1/catalog/game-packs/{$packId}/questions", $body);
    }

    protected function uploadPng(string $packId): string
    {
        $file = UploadedFile::fake()->createWithContent('cat.png', (string) base64_decode(self::PNG_1X1));
        $response = $this->withToken($this->editorToken)->post("/v1/catalog/game-packs/{$packId}/assets", ['file' => $file], ['Accept' => 'application/json']);
        $response->assertCreated();
        $this->assertContract($response, 'catalog-asset-response');

        return (string) $response->json('asset.asset_id');
    }
}
