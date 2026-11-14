<?php

declare(strict_types=1);

namespace Tests\Feature\Catalog;

use App\Models\CatalogAsset;
use Illuminate\Http\UploadedFile;
use Illuminate\Support\Facades\Storage;
use Illuminate\Testing\TestResponse;
use Symfony\Component\HttpFoundation\Response as HttpResponse;

final class AssetAndPreviewTest extends CatalogTestCase
{
    /** @return TestResponse<HttpResponse> */
    private function upload(string $packId, string $name, string $bytes): TestResponse
    {
        return $this->withToken($this->editorToken)->post("/v1/catalog/game-packs/{$packId}/assets", ['file' => UploadedFile::fake()->createWithContent($name, $bytes)], ['Accept' => 'application/json']);
    }

    public function test_valid_image_is_stored_with_sniffed_metadata(): void
    {
        $packId = $this->createGamePack();
        // Tên/đuôi file sai cũng không sao: định dạng lấy từ nội dung.
        $response = $this->upload($packId, 'photo.jpg', (string) base64_decode(self::PNG_1X1));
        $response->assertCreated();
        $this->assertContract($response, 'catalog-asset-response');
        $this->assertSame(['image/png', 1, 1], [$response->json('asset.media_type'), $response->json('asset.width'), $response->json('asset.height')]);
        Storage::disk('local')->assertExists(CatalogAsset::query()->sole()->storage_path);
    }

    public function test_reuploading_the_same_image_is_idempotent(): void
    {
        $packId = $this->createGamePack();
        $this->assertSame($this->uploadPng($packId), $this->uploadPng($packId));
        $this->assertSame(1, CatalogAsset::query()->count());
    }

    public function test_invalid_images_are_rejected_before_storage(): void
    {
        $packId = $this->createGamePack();
        $cases = [
            'svg' => ['logo.svg', '<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>'],
            'corrupt png' => ['fake.png', "\x89PNG\r\n\x1A\n".str_repeat("\0", 40)],
            'text renamed to png' => ['notes.png', 'hello'],
            'too large' => ['big.png', "\x89PNG\r\n\x1A\n".str_repeat('A', 5_242_880)],
        ];
        foreach ($cases as $label => [$name, $bytes]) {
            $response = $this->upload($packId, $name, $bytes);
            $this->assertCloudError($response, 422, 'asset_invalid');
            $this->assertSame(0, CatalogAsset::query()->count(), $label);
        }
        $this->assertCloudError($this->withToken($this->editorToken)->post("/v1/catalog/game-packs/{$packId}/assets", [], ['Accept' => 'application/json']), 400, 'invalid_request');
    }

    public function test_preview_blocks_publishing_without_enabled_questions(): void
    {
        $packId = $this->createGamePack();
        $this->postQuestion($packId, self::exactWord(['is_enabled' => false]))->assertCreated();
        $preview = $this->withToken($this->editorToken)->getJson("/v1/catalog/game-packs/{$packId}/preview");
        $this->assertContract($preview, 'catalog-game-pack-preview-response');
        $this->assertFalse($preview->json('is_publishable'));
        $this->assertSame(['no_enabled_questions'], array_column($preview->json('issues'), 'code'));
    }

    public function test_preview_warns_about_duplicates_but_stays_publishable(): void
    {
        $packId = $this->createGamePack();
        $first = $this->postQuestion($packId, self::exactWord())->json('entry.question.question_id');
        $second = $this->postQuestion($packId, self::exactWord(['prompt' => '  cái bật LỬA   tiếng anh là gì? ']))->json('entry.question.question_id');
        $preview = $this->withToken($this->editorToken)->getJson("/v1/catalog/game-packs/{$packId}/preview");
        $this->assertContract($preview, 'catalog-game-pack-preview-response');
        $this->assertTrue($preview->json('is_publishable'));
        $this->assertSame([
            ['severity' => 'warning', 'code' => 'duplicate_prompt', 'question_ids' => [$first, $second]],
            ['severity' => 'warning', 'code' => 'duplicate_answer', 'question_ids' => [$first, $second]],
        ], $preview->json('issues'));
    }

    public function test_preview_blocks_questions_whose_image_disappeared(): void
    {
        $packId = $this->createGamePack();
        $assetId = $this->uploadPng($packId);
        $questionId = $this->postQuestion($packId, self::exactWord(['question_type' => 'image_word', 'answer' => 'CAT', 'display_pattern' => 'C__', 'image_asset_id' => $assetId]))->json('entry.question.question_id');
        CatalogAsset::query()->whereKey($assetId)->delete();

        $preview = $this->withToken($this->editorToken)->getJson("/v1/catalog/game-packs/{$packId}/preview");
        $this->assertFalse($preview->json('is_publishable'));
        $this->assertSame([['severity' => 'blocking', 'code' => 'image_asset_missing', 'question_ids' => [$questionId]]], $preview->json('issues'));
    }
}
