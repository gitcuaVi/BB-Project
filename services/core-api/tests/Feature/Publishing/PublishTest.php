<?php

declare(strict_types=1);

namespace Tests\Feature\Publishing;

use App\Identity\Role;
use App\Models\AuditLog;
use App\Models\GamePack;
use App\Models\PublishedVersion;

final class PublishTest extends PublishingTestCase
{
    public function test_first_publish_creates_a_signed_package_that_studio_activates(): void
    {
        $packId = $this->publishablePack();
        $response = $this->publish($packId);
        $response->assertCreated();
        $this->assertContract($response, 'catalog-published-version-response');

        $version = $response->json('published_version');
        $this->assertSame(['1.0.0', 'initial', 'available', '1.0.0', 2], [$version['game_pack_version'], $version['version_bump'], $version['status'], $version['minimum_studio_version'], $version['question_count']]);
        $this->assertSame(self::KEY_ID, $response->json('manifest.signature.key_id'));
        $this->assertSame('1.0.0', GamePack::query()->findOrFail($packId)->latest_published_version);
        $this->assertTrue(AuditLog::query()->where('action', 'catalog_version_published')->where('subject_id', $version['package_id'])->exists());

        $download = $this->download($version['package_id']);
        $this->assertSame('activate', $this->studio()->verify($download['change'], $download['manifest'], $download['files']));
        // Manifest trả về đúng là manifest đã lưu (cùng checksum Studio nhận qua sync).
        $this->assertSame($response->json('manifest'), json_decode($download['manifest'], true));
    }

    public function test_package_includes_question_images(): void
    {
        $packId = $this->createGamePack();
        $assetId = $this->uploadPng($packId);
        $this->postQuestion($packId, self::exactWord(['question_type' => 'image_word', 'answer' => 'CAT', 'display_pattern' => 'C__', 'image_asset_id' => $assetId]))->assertCreated();
        $this->uploadPng($this->createGamePack());

        $version = $this->publishNew($packId);
        $files = $this->download($version['package_id'])['files'];
        $this->assertSame(['questions.json', "images/{$assetId}.png"], array_keys($files));
        $this->assertSame(base64_decode(self::PNG_1X1), $files["images/{$assetId}.png"]);
    }

    public function test_publishing_unchanged_content_is_idempotent(): void
    {
        $packId = $this->publishablePack();
        $first = $this->publishNew($packId);
        $again = $this->publish($packId);
        $again->assertOk();
        $this->assertContract($again, 'catalog-published-version-response');
        $this->assertSame($first, $again->json('published_version'));
        $this->assertSame(1, AuditLog::query()->where('action', 'catalog_version_published')->count());
    }

    public function test_version_follows_the_kind_of_change(): void
    {
        $packId = $this->publishablePack();
        $this->publishNew($packId);
        [$lighter, $chair] = $this->draftQuestionIds($packId);

        $this->withToken($this->editorToken)->putJson("/v1/catalog/questions/{$lighter}", ['schema_version' => 1, 'question' => self::exactWord(['prompt' => 'Bật lửa là gì?'])])->assertOk();
        $this->assertSame(['1.0.1', 'patch'], array_values(array_intersect_key($this->publishNew($packId), array_flip(['game_pack_version', 'version_bump']))));

        $this->postQuestion($packId, self::exactWord(['prompt' => 'Cái bàn?', 'answer' => 'TABLE', 'display_pattern' => 'T____']))->assertCreated();
        $this->assertSame('1.1.0', $this->publishNew($packId)['game_pack_version']);

        $this->withToken($this->editorToken)->putJson("/v1/catalog/questions/{$lighter}", ['schema_version' => 1, 'question' => self::exactWord(['prompt' => 'Bật lửa là gì?', 'answer' => 'FLAME', 'display_pattern' => 'F____'])])->assertOk();
        $this->assertSame(['2.0.0', 'major'], array_values(array_intersect_key($this->publishNew($packId), array_flip(['game_pack_version', 'version_bump']))));

        $this->withToken($this->editorToken)->deleteJson("/v1/catalog/questions/{$chair}")->assertNoContent();
        $this->assertSame('3.0.0', $this->publishNew($packId)['game_pack_version']);
    }

    public function test_raising_minimum_studio_version_is_a_patch(): void
    {
        $packId = $this->publishablePack();
        $this->publishNew($packId);
        $response = $this->publish($packId, ['minimum_studio_version' => '1.2.0']);
        $response->assertCreated();
        $this->assertSame(['1.0.1', '1.2.0'], [$response->json('published_version.game_pack_version'), $response->json('manifest.minimum_studio_version')]);
        // Studio cũ hơn mức tối thiểu không activate.
        $download = $this->download($response->json('published_version.package_id'));
        $this->assertSame('studio_version_too_old', $this->studio('1.1.9')->verify($download['change'], $download['manifest'], $download['files']));
    }

    public function test_minimum_studio_version_cannot_go_below_the_server_floor(): void
    {
        config(['core.packages.minimum_studio_version' => '1.1.0']);
        $packId = $this->publishablePack();
        $this->assertCloudError($this->publish($packId, ['minimum_studio_version' => '1.0.9']), 400, 'invalid_request');
        $this->assertSame('1.1.0', $this->publishNew($packId)['minimum_studio_version']);
    }

    public function test_only_catalog_publish_scope_may_publish(): void
    {
        $packId = $this->publishablePack();
        $this->assertCloudError($this->withToken($this->editorToken)->postJson("/v1/catalog/game-packs/{$packId}/publish", ['schema_version' => 1]), 403, 'insufficient_scope');
        $streamer = $this->loginAs($this->user(Role::Streamer));
        $this->assertCloudError($this->withToken($streamer)->postJson("/v1/catalog/game-packs/{$packId}/publish", ['schema_version' => 1]), 403, 'insufficient_scope');
        // Editor vẫn đọc được lịch sử version.
        $this->withToken($this->editorToken)->getJson("/v1/catalog/game-packs/{$packId}/versions")->assertOk();
    }

    public function test_blocked_or_archived_packs_are_not_published(): void
    {
        $empty = $this->createGamePack();
        $this->postQuestion($empty, self::exactWord(['is_enabled' => false]))->assertCreated();
        $response = $this->publish($empty);
        $this->assertCloudError($response, 409, 'game_pack_not_publishable');
        $this->assertStringContainsString('no_enabled_questions', (string) $response->json('error.message'));

        $archived = $this->publishablePack();
        $this->withToken($this->editorToken)->postJson("/v1/catalog/game-packs/{$archived}/archive")->assertOk();
        $this->assertCloudError($this->publish($archived), 409, 'game_pack_archived');
        $this->assertCloudError($this->publish('missing-pack'), 404, 'catalog_item_not_found');
        $this->assertCloudError($this->publish($archived, ['game_pack_version' => '9.9.9']), 400, 'invalid_request');
    }

    public function test_publishing_without_a_signing_key_is_unavailable(): void
    {
        config(['core.packages.signing_seed' => null]);
        $packId = $this->publishablePack();
        $response = $this->publish($packId);
        $this->assertCloudError($response, 503, 'service_unavailable');
        $this->assertSame(0, PublishedVersion::query()->count());
        $this->assertNull(GamePack::query()->findOrFail($packId)->latest_published_version);
    }
}
