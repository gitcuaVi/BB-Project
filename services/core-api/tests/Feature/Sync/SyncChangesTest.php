<?php

declare(strict_types=1);

namespace Tests\Feature\Sync;

use App\Identity\Role;
use App\Models\AuditLog;
use App\Models\CatalogChange;
use App\Models\DeviceSyncState;
use App\Sync\SyncCursor;

final class SyncChangesTest extends StudioSyncTestCase
{
    public function test_full_sync_lists_every_published_version_in_order(): void
    {
        $first = $this->publishNew($this->publishablePack());
        $second = $this->publishNew($this->publishablePack());

        $sync = $this->syncAll();
        $this->assertSame([$first['package_id'], $second['package_id']], array_column($sync['changes'], 'package_id'));
        $change = $sync['changes'][0];
        $this->assertSame(['package_published', $first['game_pack_version'], $first['manifest_sha256'], $first['manifest_size_bytes'], $first['minimum_studio_version']], [$change['change_type'], $change['game_pack_version'], $change['manifest_sha256'], $change['manifest_size_bytes'], $change['minimum_studio_version']]);
    }

    public function test_pages_follow_the_cursor_until_nothing_is_left(): void
    {
        foreach (range(1, 3) as $ignored) {
            $this->publishNew($this->publishablePack());
        }
        $paged = $this->syncAll(null, 2);
        $this->assertSame(array_column($this->syncAll()['changes'], 'change_id'), array_column($paged['changes'], 'change_id'));

        // Không có gì mới: trang rỗng, cursor giữ nguyên.
        $empty = $this->changes($paged['cursor']);
        $this->assertContract($empty, 'sync-changes');
        $this->assertSame([[], false, $paged['cursor']], [$empty->json('changes'), $empty->json('has_more'), $empty->json('next_cursor')]);

        // Publish thêm: chỉ change mới xuất hiện sau cursor.
        $new = $this->publishNew($this->publishablePack());
        $this->assertSame([$new['package_id']], array_column($this->syncAll($paged['cursor'])['changes'], 'package_id'));
    }

    public function test_reloading_an_interrupted_page_returns_the_same_changes(): void
    {
        $this->publishNew($this->publishablePack());
        $first = $this->changes(null, 1);
        $this->publishNew($this->publishablePack());
        $this->publishNew($this->publishablePack());

        // Studio bị ngắt trước khi commit trang 2: tải lại bằng cùng cursor ra đúng trang đó.
        $page = $this->changes((string) $first->json('next_cursor'), 1);
        $again = $this->changes((string) $first->json('next_cursor'), 1);
        $this->assertSame([$page->json('changes'), $page->json('next_cursor')], [$again->json('changes'), $again->json('next_cursor')]);
    }

    public function test_deprecate_and_revoke_are_forward_only_and_idempotent(): void
    {
        $packId = $this->publishablePack();
        $version = $this->publishNew($packId);

        $deprecated = $this->lifecycle($packId, '1.0.0', 'deprecate');
        $deprecated->assertOk();
        $this->assertContract($deprecated, 'catalog-published-version-response');
        $this->assertSame('deprecated', $deprecated->json('published_version.status'));
        $this->lifecycle($packId, '1.0.0', 'deprecate')->assertOk();
        $this->assertSame('revoked', $this->lifecycle($packId, '1.0.0', 'revoke')->json('published_version.status'));
        // Không lùi được: deprecate sau revoke là no-op.
        $this->assertSame('revoked', $this->lifecycle($packId, '1.0.0', 'deprecate')->json('published_version.status'));
        $this->lifecycle($packId, '1.0.0', 'revoke')->assertOk();

        $types = array_column(array_filter($this->syncAll()['changes'], fn (array $change) => $change['package_id'] === $version['package_id']), 'change_type');
        $this->assertSame(['package_published', 'package_deprecated', 'package_revoked'], $types);
        $this->assertSame(1, AuditLog::query()->where('action', 'catalog_version_deprecated')->count());
        $this->assertSame(1, AuditLog::query()->where('action', 'catalog_version_revoked')->count());
    }

    public function test_feed_replayed_by_status_rank_matches_server_status(): void
    {
        $packId = $this->publishablePack();
        $this->publishNew($packId);
        $this->postQuestion($packId, self::exactWord(['prompt' => 'Cái bàn?', 'answer' => 'TABLE', 'display_pattern' => 'T____']))->assertCreated();
        $this->publishNew($packId);
        $this->lifecycle($packId, '1.0.0', 'deprecate')->assertOk();
        $this->lifecycle($packId, '1.1.0', 'revoke')->assertOk();

        // Áp dụng feed hai lần (replay) theo quy tắc chỉ tiến của Studio.
        $rank = ['package_published' => 0, 'package_deprecated' => 1, 'package_revoked' => 2];
        $status = [];
        foreach ([...$this->syncAll()['changes'], ...$this->syncAll()['changes']] as $change) {
            $status[$change['package_id']] = max($status[$change['package_id']] ?? 0, $rank[$change['change_type']]);
        }
        $versions = $this->withToken($this->adminToken)->getJson("/v1/catalog/game-packs/{$packId}/versions")->json('versions');
        $expected = array_column(array_map(fn (array $version) => [$version['package_id'], ['available' => 0, 'deprecated' => 1, 'revoked' => 2][$version['status']]], $versions), 1, 0);
        ksort($status);
        ksort($expected);
        $this->assertSame($expected, $status);
    }

    public function test_sync_acknowledgement_only_moves_forward(): void
    {
        $this->publishNew($this->publishablePack());
        $this->publishNew($this->publishablePack());
        $end = $this->syncAll()['cursor'];
        $this->changes($end)->assertOk();
        $this->changes($end)->assertOk();
        $latest = (int) CatalogChange::query()->max('sequence');
        $this->assertSame($latest, DeviceSyncState::query()->findOrFail($this->deviceId)->acknowledged_sequence);

        // Gửi lại cursor cũ (Studio khôi phục backup) không làm lùi mốc đã xác nhận.
        $this->changes(SyncCursor::encode(1))->assertOk();
        $state = DeviceSyncState::query()->findOrFail($this->deviceId);
        $this->assertSame([$latest, '1.2.0'], [$state->acknowledged_sequence, $state->studio_version]);
    }

    public function test_invalid_requests_are_rejected_with_contract_errors(): void
    {
        $this->publishNew($this->publishablePack());
        $this->assertCloudError($this->changes('not-a-cursor'), 400, 'invalid_request');
        $this->assertCloudError($this->changes(SyncCursor::encode(999)), 410, 'sync_cursor_expired');
        $this->assertCloudError($this->changes(null, 0), 400, 'invalid_request');
        $this->assertCloudError($this->changes(null, 201), 400, 'invalid_request');
        $this->assertCloudError($this->flushHeaders()->withToken($this->deviceToken)->getJson('/v1/sync/changes'), 400, 'invalid_request');
        $this->assertCloudError($this->flushHeaders()->withHeader('Studio-Version', '1.2.0')->getJson('/v1/sync/changes'), 401, 'invalid_token');
        // Token người dùng không dùng được cho API của Studio.
        $userToken = $this->loginAs($this->user(Role::Admin));
        $this->assertCloudError($this->flushHeaders()->withToken($userToken)->withHeader('Studio-Version', '1.2.0')->getJson('/v1/sync/changes'), 401, 'invalid_token');
        // Admin endpoint cần catalog.publish.
        $packId = $this->publishablePack();
        $this->publishNew($packId);
        $this->assertCloudError($this->flushHeaders()->withToken($this->editorToken)->postJson("/v1/catalog/game-packs/{$packId}/versions/1.0.0/revoke"), 403, 'insufficient_scope');
        $this->assertCloudError($this->lifecycle($packId, '7.0.0', 'revoke'), 404, 'catalog_item_not_found');
    }
}
