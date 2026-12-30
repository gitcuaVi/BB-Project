<?php

declare(strict_types=1);

namespace Tests\Feature\Concurrency;

use App\Models\Device;
use App\Models\EntitlementGrant;
use App\Models\PublishedVersion;
use App\Models\Question;
use App\Models\SessionSummary;
use App\Models\User;
use App\Publishing\Publisher;
use Database\Factories\UserFactory;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Hash;

final class ConcurrentRequestsTest extends ConcurrencyTestCase
{
    public function test_one_activation_code_activates_one_device(): void
    {
        $user = $this->user();
        $code = $this->activationCodeFor($user);
        $body = ['activation_code' => $code, 'device_name' => 'Máy live', 'studio_version' => '1.2.0', 'os_platform' => 'windows'];
        $this->holder()->beginTransaction();
        $this->holder()->table('activation_codes')->where('user_id', $user->id)->lockForUpdate()->get();
        $requests = [];
        for ($index = 0; $index < 3; $index++) {
            $requests[] = $this->start('POST', '/v1/devices/activate', null, $body);
        }
        $this->waitUntilBlocked(3);
        $this->holder()->rollBack();

        $statuses = self::statuses($requests);
        $this->assertSame(201, $statuses[0]);
        $this->assertCount(1, array_keys($statuses, 201, true));
        $this->assertLessThan(500, $statuses[2]);
        $this->assertSame(1, Device::query()->where('user_id', $user->id)->count());
    }

    public function test_simultaneous_first_syncs_of_a_new_device_all_succeed(): void
    {
        // Dòng chưa commit làm mọi request cùng thấy "chưa có trạng thái" rồi cùng dừng ở lệnh ghi.
        $this->holder()->beginTransaction();
        $this->holder()->table('device_sync_states')->insert(['device_id' => $this->deviceId, 'acknowledged_sequence' => 0, 'studio_version' => '1.2.0', 'last_synced_at' => now()]);
        $requests = [];
        for ($index = 0; $index < 3; $index++) {
            $requests[] = $this->start('GET', '/v1/sync/changes', $this->deviceToken);
        }
        $this->waitUntilBlocked(3);
        $this->holder()->rollBack();

        $this->assertSame([200, 200, 200], self::statuses($requests));
        $this->assertSame(1, DB::table('device_sync_states')->where('device_id', $this->deviceId)->count());
    }

    public function test_simultaneous_publishes_of_one_draft_create_one_version(): void
    {
        $packId = $this->publishablePack();
        $this->holder()->beginTransaction();
        $this->holder()->table('game_packs')->where('id', $packId)->lockForUpdate()->get();
        $requests = [];
        for ($index = 0; $index < 3; $index++) {
            $requests[] = $this->start('POST', "/v1/catalog/game-packs/{$packId}/publish", $this->adminToken, []);
        }
        $this->waitUntilBlocked(3);
        $this->holder()->rollBack();

        $this->assertSame([200, 200, 201], self::statuses($requests));
        $this->assertSame(1, PublishedVersion::query()->where('game_pack_id', $packId)->count());
    }

    public function test_publish_releases_an_edit_that_was_saved_while_it_waited(): void
    {
        $packId = $this->publishablePack();
        $question = Question::query()->where('game_pack_id', $packId)->orderBy('position')->firstOrFail();
        $edited = [...$question->content, 'prompt' => 'Câu đã sửa'];
        $this->holder()->beginTransaction();
        $this->holder()->table('game_packs')->where('id', $packId)->lockForUpdate()->get();
        $request = $this->start('POST', "/v1/catalog/game-packs/{$packId}/publish", $this->adminToken, []);
        $this->waitUntilBlocked(1);
        $this->holder()->table('questions')->where('id', $question->id)->update(['content' => json_encode($edited, JSON_THROW_ON_ERROR)]);
        $this->holder()->commit();

        $response = $request->wait();
        $this->assertSame(201, $response['status']);
        $version = PublishedVersion::query()->where('game_pack_id', $packId)->sole();
        $prompts = array_column($this->app->make(Publisher::class)->questionsOf($version), 'prompt');
        $this->assertContains('Câu đã sửa', $prompts);
    }

    public function test_simultaneous_uploads_of_one_summary_store_it_once(): void
    {
        $summary = $this->summary();
        $this->holder()->beginTransaction();
        $this->holder()->table('session_summary_receipts')->insert(['session_id' => $summary['session_id'], 'content_sha256' => str_repeat('0', 64), 'received_at' => now()]);
        $requests = [];
        for ($index = 0; $index < 3; $index++) {
            $requests[] = $this->start('POST', '/v1/session-summaries', $this->deviceToken, $summary);
        }
        $this->waitUntilBlocked(3);
        $this->holder()->rollBack();

        foreach (self::statuses($requests) as $status) {
            $this->assertLessThan(300, $status);
        }
        $this->assertSame(1, SessionSummary::query()->count());
    }

    public function test_simultaneous_grants_of_one_item_keep_one_grant(): void
    {
        $user = $this->user();
        $this->holder()->beginTransaction();
        $this->holder()->table('users')->where('id', $user->id)->lockForUpdate()->get();
        $requests = [];
        for ($index = 0; $index < 3; $index++) {
            $requests[] = $this->start('POST', "/v1/admin/users/{$user->id}/grants", $this->adminToken, ['kind' => 'theme', 'item_id' => 'theme-neon']);
        }
        $this->waitUntilBlocked(3);
        $this->holder()->rollBack();

        foreach (self::statuses($requests) as $status) {
            $this->assertLessThan(300, $status);
        }
        $this->assertSame(1, EntitlementGrant::query()->where('user_id', $user->id)->count());
    }

    public function test_logout_also_ends_a_token_refresh_that_is_already_running(): void
    {
        $user = $this->user();
        $tokens = $this->postJson('/v1/auth/login', ['schema_version' => 1, 'email' => $user->email, 'password' => UserFactory::PASSWORD])->json();
        // Refresh dừng giữa chừng, sau khi đã nhận refresh token cũ và trước khi ghi token mới.
        $this->holder()->beginTransaction();
        $this->holder()->table('auth_tokens')->where('subject_id', $user->id)->where('kind', 'access')->lockForUpdate()->get();
        $refresh = $this->start('POST', '/v1/auth/user-token/refresh', null, ['refresh_token' => $tokens['refresh_token']]);
        $this->waitUntilBlocked(1);
        $logout = $this->start('POST', '/v1/auth/user-token/revoke', $tokens['access_token']);
        $this->waitUntilBlocked(2);
        $this->holder()->rollBack();

        $this->assertSame(204, $logout->wait()['status']);
        $refreshed = $refresh->wait();
        $this->assertSame(200, $refreshed['status']);
        $this->flushHeaders()->withToken($refreshed['body']['access_token'])->getJson('/v1/me/entitlements')->assertUnauthorized();
    }

    public function test_login_with_the_old_password_fails_when_a_reset_commits_first(): void
    {
        $user = $this->user();
        $this->holder()->beginTransaction();
        $this->holder()->table('users')->where('id', $user->id)->update(['password' => Hash::make('mat-khau-moi-9876')]);
        $login = $this->start('POST', '/v1/auth/login', null, ['email' => $user->email, 'password' => UserFactory::PASSWORD]);
        $this->waitUntilBlocked(1);
        $this->holder()->commit();

        $this->assertSame(401, $login->wait()['status']);
        $this->assertSame(0, DB::table('auth_tokens')->where('subject_id', User::query()->findOrFail($user->id)->id)->count());
    }
}
