<?php

declare(strict_types=1);

namespace Tests\Feature\Sync;

use Illuminate\Testing\TestResponse;
use Symfony\Component\HttpFoundation\Response as HttpResponse;
use Tests\Feature\Publishing\PublishingTestCase;

abstract class StudioSyncTestCase extends PublishingTestCase
{
    protected string $deviceToken;

    protected string $deviceId;

    protected function setUp(): void
    {
        parent::setUp();
        $tokens = $this->activateDevice($this->activationCodeFor($this->user()));
        $this->deviceToken = (string) $tokens['access_token'];
        $this->deviceId = (string) $tokens['device_id'];
    }

    /** @return TestResponse<HttpResponse> */
    protected function changes(?string $cursor = null, ?int $limit = null): TestResponse
    {
        $query = http_build_query(array_filter(['cursor' => $cursor, 'limit' => $limit], fn (mixed $value) => $value !== null));

        return $this->flushHeaders()->withToken($this->deviceToken)->withHeader('Studio-Version', '1.2.0')->getJson('/v1/sync/changes'.($query === '' ? '' : "?{$query}"));
    }

    /**
     * Đọc hết feed như Studio: commit từng trang rồi mới dùng next_cursor.
     *
     * @return array{cursor: string, changes: list<array<string, mixed>>}
     */
    protected function syncAll(?string $cursor = null, int $limit = 100): array
    {
        $changes = [];
        do {
            $page = $this->changes($cursor, $limit);
            $page->assertOk();
            $this->assertContract($page, 'sync-changes');
            foreach ($page->json('changes') as $change) {
                $this->assertIsArray($change);
                $changes[] = $change;
            }
            $cursor = (string) $page->json('next_cursor');
        } while ($page->json('has_more') === true);

        return ['cursor' => $cursor, 'changes' => $changes];
    }

    /**
     * GET của Studio; header test của Laravel giữ qua các request nên flush trước mỗi lần.
     *
     * @param  array<string, string>  $headers
     * @return TestResponse<HttpResponse>
     */
    protected function deviceGet(string $url, array $headers = []): TestResponse
    {
        return $this->flushHeaders()->withToken($this->deviceToken)->withHeaders($headers)->get($url);
    }

    /** @return TestResponse<HttpResponse> */
    protected function lifecycle(string $packId, string $version, string $action): TestResponse
    {
        return $this->flushHeaders()->withToken($this->adminToken)->postJson("/v1/catalog/game-packs/{$packId}/versions/{$version}/{$action}");
    }

    /**
     * Tải package qua HTTP như Studio: manifest theo package_id, từng file theo sha256.
     *
     * @return array{manifest: string, files: array<string, string>}
     */
    protected function downloadOverHttp(string $packageId): array
    {
        $manifest = $this->deviceGet("/v1/packages/{$packageId}/manifest");
        $manifest->assertOk();
        $bytes = (string) $manifest->getContent();
        $files = [];
        foreach (json_decode($bytes, true, 64, JSON_THROW_ON_ERROR)['files'] as $file) {
            $response = $this->deviceGet("/v1/packages/{$packageId}/files/{$file['sha256']}");
            $response->assertOk();
            $files[$file['path']] = (string) $response->getContent();
        }

        return ['manifest' => $bytes, 'files' => $files];
    }

    /**
     * Change package_published của package trong feed.
     *
     * @param  list<array<string, mixed>>  $changes
     * @return array<string, mixed>
     */
    protected static function publishedChange(array $changes, string $packageId): array
    {
        foreach ($changes as $change) {
            if ($change['change_type'] === 'package_published' && $change['package_id'] === $packageId) {
                return $change;
            }
        }
        self::fail("No package_published change for {$packageId}");
    }
}
