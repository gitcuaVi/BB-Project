<?php

declare(strict_types=1);

namespace Tests\Feature\Sync;

final class PackageDownloadTest extends StudioSyncTestCase
{
    public function test_package_downloaded_over_http_activates(): void
    {
        $packId = $this->createGamePack();
        $assetId = $this->uploadPng($packId);
        $this->postQuestion($packId, self::exactWord(['question_type' => 'image_word', 'answer' => 'CAT', 'display_pattern' => 'C__', 'image_asset_id' => $assetId]))->assertCreated();
        $version = $this->publishNew($packId);

        $change = self::publishedChange($this->syncAll()['changes'], $version['package_id']);
        $manifest = $this->deviceGet("/v1/packages/{$version['package_id']}/manifest");
        $manifest->assertOk()->assertHeader('ETag', "\"{$change['manifest_sha256']}\"");
        $this->assertStringContainsString('immutable', (string) $manifest->headers->get('Cache-Control'));

        $download = $this->downloadOverHttp($version['package_id']);
        $this->assertSame('activate', $this->studio()->verify($change, $download['manifest'], $download['files']));
    }

    public function test_partial_new_version_keeps_the_previous_package_downloadable_and_resumes_with_range(): void
    {
        $packId = $this->publishablePack();
        $old = $this->publishNew($packId);
        $oldDownload = $this->downloadOverHttp($old['package_id']);
        $this->postQuestion($packId, self::exactWord([
            'prompt' => 'Cái bàn?',
            'answer' => 'TABLE',
            'display_pattern' => 'T____',
        ]))->assertCreated();
        $new = $this->publishNew($packId);
        $this->assertNotSame($old['package_id'], $new['package_id']);
        $changes = $this->syncAll()['changes'];
        $newChange = self::publishedChange($changes, $new['package_id']);
        $download = $this->downloadOverHttp($new['package_id']);
        $questions = $download['files']['questions.json'];
        $sha = hash('sha256', $questions);

        $partial = substr($questions, 0, 100);
        $this->assertSame('file_size_mismatch', $this->studio()->verify($newChange, $download['manifest'], ['questions.json' => $partial] + $download['files']));

        $oldDuringUpdate = $this->downloadOverHttp($old['package_id']);
        $this->assertSame($oldDownload, $oldDuringUpdate);
        $this->assertSame('activate', $this->studio()->verify(
            self::publishedChange($changes, $old['package_id']),
            $oldDuringUpdate['manifest'],
            $oldDuringUpdate['files'],
        ));

        $rest = $this->deviceGet("/v1/packages/{$new['package_id']}/files/{$sha}", ['Range' => 'bytes=100-', 'If-Range' => "\"{$sha}\""]);
        $rest->assertStatus(206)->assertHeader('Content-Range', 'bytes 100-'.(strlen($questions) - 1).'/'.strlen($questions));
        $resumed = $partial.$rest->getContent();
        $this->assertSame($questions, $resumed);
        $this->assertSame('activate', $this->studio()->verify($newChange, $download['manifest'], ['questions.json' => $resumed] + $download['files']));
    }

    public function test_range_edge_cases(): void
    {
        $version = $this->publishNew($this->publishablePack());
        $questions = $this->downloadOverHttp($version['package_id'])['files']['questions.json'];
        $sha = hash('sha256', $questions);
        $url = "/v1/packages/{$version['package_id']}/files/{$sha}";
        $size = strlen($questions);

        $this->assertSame(substr($questions, 10, 11), $this->deviceGet($url, ['Range' => 'bytes=10-20'])->assertStatus(206)->getContent());
        // ETag khác (file đã đổi) → trả cả file để Studio tải lại từ đầu.
        $this->deviceGet($url, ['Range' => 'bytes=10-', 'If-Range' => '"stale"'])->assertOk()->assertHeader('Accept-Ranges', 'bytes');
        // Range không hỗ trợ (nhiều khoảng) bị bỏ qua.
        $this->assertSame($questions, $this->deviceGet($url, ['Range' => 'bytes=0-1,5-9'])->assertOk()->getContent());

        $beyond = $this->deviceGet($url, ['Range' => "bytes={$size}-", 'Accept' => 'application/json']);
        $this->assertCloudError($beyond, 416, 'range_not_satisfiable');
        $beyond->assertHeader('Content-Range', "bytes */{$size}");
    }

    public function test_unknown_packages_and_files_are_not_found(): void
    {
        $version = $this->publishNew($this->publishablePack());
        $other = $this->publishNew($this->publishablePack());
        $otherSha = json_decode($this->downloadOverHttp($other['package_id'])['manifest'], true)['files'][0]['sha256'];

        $this->assertCloudError($this->flushHeaders()->withToken($this->deviceToken)->getJson('/v1/packages/missing/manifest'), 404, 'package_not_found');
        $this->assertCloudError($this->flushHeaders()->withToken($this->deviceToken)->getJson("/v1/packages/{$version['package_id']}/files/".str_repeat('0', 64)), 404, 'package_file_not_found');
        $this->assertCloudError($this->flushHeaders()->withToken($this->deviceToken)->getJson("/v1/packages/{$version['package_id']}/files/{$otherSha}"), 404, 'package_file_not_found');
        $this->assertCloudError($this->flushHeaders()->withToken($this->deviceToken)->getJson("/v1/packages/{$version['package_id']}/files/NOT-A-SHA"), 404, 'package_file_not_found');
        $this->assertCloudError($this->withToken($this->adminToken)->getJson("/v1/packages/{$version['package_id']}/manifest"), 401, 'invalid_token');
    }

    public function test_old_and_deprecated_versions_keep_running_while_revoked_ones_stop_being_served(): void
    {
        $packId = $this->publishablePack();
        $old = $this->publishNew($packId);
        $oldDownload = $this->downloadOverHttp($old['package_id']);
        $this->postQuestion($packId, self::exactWord(['prompt' => 'Cái bàn?', 'answer' => 'TABLE', 'display_pattern' => 'T____']))->assertCreated();
        $new = $this->publishNew($packId);
        $this->lifecycle($packId, '1.0.0', 'deprecate')->assertOk();

        // Session đã pin 1.0.0 vẫn tải lại được đúng package cũ (cài lại, sửa cache hỏng).
        $changes = $this->syncAll()['changes'];
        $again = $this->downloadOverHttp($old['package_id']);
        $this->assertSame($oldDownload, $again);
        $this->assertSame('activate', $this->studio()->verify(self::publishedChange($changes, $old['package_id']), $again['manifest'], $again['files']));

        $this->lifecycle($packId, '1.1.0', 'revoke')->assertOk();
        $this->assertCloudError($this->flushHeaders()->withToken($this->deviceToken)->getJson("/v1/packages/{$new['package_id']}/manifest"), 404, 'package_not_found');
        $sha = json_decode($oldDownload['manifest'], true)['files'][0]['sha256'];
        $this->assertCloudError($this->flushHeaders()->withToken($this->deviceToken)->getJson("/v1/packages/{$new['package_id']}/files/{$sha}"), 404, 'package_not_found');
        // Version deprecated không bị ảnh hưởng.
        $this->deviceGet("/v1/packages/{$old['package_id']}/manifest")->assertOk();
    }
}
