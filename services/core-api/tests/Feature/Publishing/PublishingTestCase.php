<?php

declare(strict_types=1);

namespace Tests\Feature\Publishing;

use App\Contracts\ContractValidator;
use App\Identity\Role;
use App\Models\PublishedVersion;
use App\Publishing\PackageBlobStore;
use App\Publishing\PackageSigner;
use Illuminate\Testing\TestResponse;
use Symfony\Component\HttpFoundation\Response as HttpResponse;
use Tests\Feature\Catalog\CatalogTestCase;
use Tests\Support\StudioPackageVerifier;

abstract class PublishingTestCase extends CatalogTestCase
{
    protected const KEY_ID = 'test-signing-key';

    protected string $adminToken;

    protected function setUp(): void
    {
        parent::setUp();
        // Khóa tạm cho mỗi test; không có khóa thật nào trong repo.
        config(['core.packages.signing_key_id' => self::KEY_ID, 'core.packages.signing_seed' => PackageSigner::base64Url(random_bytes(SODIUM_CRYPTO_SIGN_SEEDBYTES))]);
        $this->adminToken = $this->loginAs($this->user(Role::Admin));
    }

    /**
     * @param  array<string, mixed>  $body
     * @return TestResponse<HttpResponse>
     */
    protected function publish(string $packId, array $body = []): TestResponse
    {
        return $this->withToken($this->adminToken)->postJson("/v1/catalog/game-packs/{$packId}/publish", ['schema_version' => 1, ...$body]);
    }

    /**
     * @param  array<string, mixed>  $body
     * @return TestResponse<HttpResponse>
     */
    protected function republish(string $packId, string $version, array $body = []): TestResponse
    {
        return $this->withToken($this->adminToken)->postJson("/v1/catalog/game-packs/{$packId}/versions/{$version}/republish", ['schema_version' => 1, ...$body]);
    }

    /**
     * Publish thành công một version mới; trả về published_version.
     *
     * @return array<string, mixed>
     */
    protected function publishNew(string $packId): array
    {
        $response = $this->publish($packId);
        $response->assertCreated();
        $this->assertContract($response, 'catalog-published-version-response');

        return $response->json('published_version');
    }

    protected function storedVersion(string $packageId): PublishedVersion
    {
        return PublishedVersion::query()->whereKey($packageId)->sole();
    }

    /** Game pack có hai câu hỏi bật, sẵn sàng publish. */
    protected function publishablePack(): string
    {
        $packId = $this->createGamePack();
        $this->postQuestion($packId, self::exactWord())->assertCreated();
        $this->postQuestion($packId, self::exactWord(['prompt' => 'Cái ghế tiếng Anh là gì?', 'answer' => 'CHAIR', 'display_pattern' => 'C___R']))->assertCreated();

        return $packId;
    }

    /** @return list<string> question_id theo thứ tự trong bản nháp */
    protected function draftQuestionIds(string $packId): array
    {
        $entries = $this->withToken($this->editorToken)->getJson("/v1/catalog/game-packs/{$packId}/questions")->json('entries');

        return array_values(array_map(fn (array $entry) => (string) $entry['question']['question_id'], $entries));
    }

    /**
     * Những gì Studio nhận: change package_published, byte manifest và byte từng file.
     *
     * @return array{change: array<string, mixed>, manifest: string, files: array<string, string>}
     */
    protected function download(string $packageId): array
    {
        $version = PublishedVersion::query()->findOrFail($packageId);
        $blobs = $this->app->make(PackageBlobStore::class);
        $files = [];
        foreach ($version->files as $file) {
            $files[$file->path] = $blobs->get($file->sha256);
        }

        return [
            'change' => [
                'change_id' => 'change-test',
                'change_type' => 'package_published',
                'game_pack_id' => $version->game_pack_id,
                'package_id' => $version->id,
                'game_pack_version' => $version->game_pack_version,
                'changed_at' => '2026-11-15T00:00:00.000Z',
                'manifest_sha256' => $version->manifest_sha256,
                'manifest_size_bytes' => $version->manifest_size_bytes,
                'minimum_studio_version' => $version->minimum_studio_version,
            ],
            'manifest' => $blobs->get($version->manifest_sha256),
            'files' => $files,
        ];
    }

    protected function studio(string $studioVersion = '1.2.0'): StudioPackageVerifier
    {
        $publicKey = $this->app->make(PackageSigner::class)->publicKey();

        return new StudioPackageVerifier($this->app->make(ContractValidator::class), [self::KEY_ID => $publicKey], $studioVersion);
    }
}
