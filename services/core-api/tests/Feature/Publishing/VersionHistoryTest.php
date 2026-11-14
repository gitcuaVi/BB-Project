<?php

declare(strict_types=1);

namespace Tests\Feature\Publishing;

use App\Models\AuditLog;
use App\Publishing\Publisher;
use LogicException;

final class VersionHistoryTest extends PublishingTestCase
{
    public function test_old_versions_stay_byte_identical_after_new_publishes(): void
    {
        $packId = $this->publishablePack();
        $first = $this->publishNew($packId);
        $before = $this->download($first['package_id']);

        [$lighter] = $this->draftQuestionIds($packId);
        $this->withToken($this->editorToken)->putJson("/v1/catalog/questions/{$lighter}", ['schema_version' => 1, 'question' => self::exactWord(['answer' => 'FLAME', 'display_pattern' => 'F____'])])->assertOk();
        $this->publishNew($packId);

        // Session đã pin 1.0.0 vẫn tải được đúng package đó: cùng package_id, cùng byte.
        $show = $this->withToken($this->editorToken)->getJson("/v1/catalog/game-packs/{$packId}/versions/1.0.0");
        $show->assertOk();
        $this->assertContract($show, 'catalog-published-version-response');
        $this->assertSame($first, $show->json('published_version'));
        $this->assertSame($before, $this->download($first['package_id']));
        $this->assertSame('activate', $this->studio()->verify($before['change'], $before['manifest'], $before['files']));
        $this->assertSame('LIGHTER', json_decode($before['files']['questions.json'], true)['questions'][0]['answer']);
    }

    public function test_version_list_is_newest_first(): void
    {
        $packId = $this->publishablePack();
        $this->publishNew($packId);
        $this->postQuestion($packId, self::exactWord(['prompt' => 'Cái bàn?', 'answer' => 'TABLE', 'display_pattern' => 'T____']))->assertCreated();
        $this->publishNew($packId);

        $list = $this->withToken($this->editorToken)->getJson("/v1/catalog/game-packs/{$packId}/versions");
        $this->assertContract($list, 'catalog-published-version-list-response');
        $this->assertSame(['1.1.0', '1.0.0'], array_column($list->json('versions'), 'game_pack_version'));

        $other = $this->createGamePack();
        $empty = $this->withToken($this->editorToken)->getJson("/v1/catalog/game-packs/{$other}/versions");
        $this->assertContract($empty, 'catalog-published-version-list-response');
        $this->assertSame([], $empty->json('versions'));
    }

    public function test_rollback_republishes_old_content_as_a_new_version(): void
    {
        $packId = $this->publishablePack();
        $original = $this->publishNew($packId);
        [$lighter] = $this->draftQuestionIds($packId);
        $this->withToken($this->editorToken)->putJson("/v1/catalog/questions/{$lighter}", ['schema_version' => 1, 'question' => self::exactWord(['answer' => 'FLAME', 'display_pattern' => 'F____'])])->assertOk();
        $broken = $this->publishNew($packId);
        $brokenBefore = $this->download($broken['package_id']);

        $response = $this->republish($packId, '1.0.0');
        $response->assertCreated();
        $this->assertContract($response, 'catalog-published-version-response');
        $rollback = $response->json('published_version');
        $this->assertSame(['3.0.0', 'major', '1.0.0'], [$rollback['game_pack_version'], $rollback['version_bump'], $rollback['republished_from_version']]);
        $this->assertNotSame($original['package_id'], $rollback['package_id']);
        $this->assertTrue(AuditLog::query()->where('action', 'catalog_version_republished')->where('subject_id', $rollback['package_id'])->exists());

        $publisher = $this->app->make(Publisher::class);
        $this->assertSame(
            $publisher->questionsOf($this->storedVersion($original['package_id'])),
            $publisher->questionsOf($this->storedVersion($rollback['package_id'])),
        );
        $download = $this->download($rollback['package_id']);
        $this->assertSame('activate', $this->studio()->verify($download['change'], $download['manifest'], $download['files']));
        // Bản lỗi không bị sửa hay xóa; bản nháp cũng không bị đổi.
        $this->assertSame($brokenBefore, $this->download($broken['package_id']));
        $this->assertSame('FLAME', $this->withToken($this->editorToken)->getJson("/v1/catalog/game-packs/{$packId}/questions")->json('entries.0.question.answer'));

        // Republish nội dung trùng version mới nhất là idempotent.
        $again = $this->republish($packId, '3.0.0');
        $again->assertOk();
        $this->assertSame($rollback, $again->json('published_version'));
    }

    public function test_rollback_keeps_the_images_of_the_old_version(): void
    {
        $packId = $this->createGamePack();
        $asset = $this->uploadPng($packId);
        $this->postQuestion($packId, self::exactWord(['question_type' => 'image_word', 'answer' => 'CAT', 'display_pattern' => 'C__', 'image_asset_id' => $asset]))->assertCreated();
        $this->publishNew($packId);
        [$cat] = $this->draftQuestionIds($packId);
        $this->withToken($this->editorToken)->deleteJson("/v1/catalog/questions/{$cat}")->assertNoContent();
        $this->postQuestion($packId, self::exactWord())->assertCreated();
        $this->publishNew($packId);

        $rollback = $this->republish($packId, '1.0.0')->json('published_version');
        $download = $this->download($rollback['package_id']);
        $this->assertArrayHasKey("images/{$asset}.png", $download['files']);
        $this->assertSame('activate', $this->studio()->verify($download['change'], $download['manifest'], $download['files']));
    }

    public function test_unknown_or_malformed_versions(): void
    {
        $packId = $this->publishablePack();
        $this->publishNew($packId);
        $this->assertCloudError($this->withToken($this->editorToken)->getJson("/v1/catalog/game-packs/{$packId}/versions/9.9.9"), 404, 'catalog_item_not_found');
        $this->assertCloudError($this->withToken($this->editorToken)->getJson("/v1/catalog/game-packs/{$packId}/versions/latest"), 400, 'invalid_request');
        $this->assertCloudError($this->republish($packId, '2.0.0'), 404, 'catalog_item_not_found');
        $this->assertCloudError($this->withToken($this->editorToken)->postJson("/v1/catalog/game-packs/{$packId}/versions/1.0.0/republish", ['schema_version' => 1]), 403, 'insufficient_scope');
    }

    public function test_published_versions_cannot_be_modified_or_deleted(): void
    {
        $version = $this->storedVersion($this->publishNew($this->publishablePack())['package_id']);
        try {
            $version->forceFill(['question_count' => 99])->save();
            $this->fail('A published version was modified');
        } catch (LogicException) {
            $this->assertSame(2, $version->fresh()?->question_count);
        }
        $this->expectException(LogicException::class);
        $version->delete();
    }
}
