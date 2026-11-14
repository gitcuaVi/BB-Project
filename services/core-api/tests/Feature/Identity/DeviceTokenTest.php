<?php

declare(strict_types=1);

namespace Tests\Feature\Identity;

use App\Models\Device;
use Illuminate\Testing\TestResponse;
use Symfony\Component\HttpFoundation\Response as HttpResponse;

final class DeviceTokenTest extends IdentityTestCase
{
    protected function setUp(): void
    {
        parent::setUp();
        $this->registerProtectedSyncRoute();
    }

    /** @return TestResponse<HttpResponse> */
    private function refresh(string $deviceId, string $refreshToken): TestResponse
    {
        return $this->postJson('/v1/auth/token/refresh', ['schema_version' => 1, 'device_id' => $deviceId, 'refresh_token' => $refreshToken]);
    }

    public function test_device_token_reaches_protected_studio_routes(): void
    {
        $tokens = $this->activateDevice($this->activationCodeFor($this->user()));
        $this->withToken($tokens['access_token'])->getJson('/v1/_test/sync')->assertOk();
        $this->assertDatabaseMissing('devices', ['id' => $tokens['device_id'], 'last_seen_at' => null]);
    }

    public function test_refresh_rotates_tokens_and_invalidates_the_old_access_token(): void
    {
        $first = $this->activateDevice($this->activationCodeFor($this->user()));
        $response = $this->refresh($first['device_id'], $first['refresh_token']);
        $response->assertOk();
        $this->assertContract($response, 'device-token-response');
        $second = $response->json();

        $this->assertNotSame($first['refresh_token'], $second['refresh_token']);
        $this->assertCloudError($this->withToken($first['access_token'])->getJson('/v1/_test/sync'), 401, 'invalid_token');
        $this->withToken($second['access_token'])->getJson('/v1/_test/sync')->assertOk();
    }

    public function test_reusing_a_rotated_refresh_token_revokes_the_whole_chain(): void
    {
        $first = $this->activateDevice($this->activationCodeFor($this->user()));
        $second = $this->refresh($first['device_id'], $first['refresh_token'])->json();

        // Kẻ trộm dùng lại refresh token cũ: bị từ chối và cả chuỗi bị thu hồi.
        $this->assertCloudError($this->refresh($first['device_id'], $first['refresh_token']), 401, 'invalid_token');
        $this->assertCloudError($this->withToken($second['access_token'])->getJson('/v1/_test/sync'), 401, 'invalid_token');
        $this->assertCloudError($this->refresh($first['device_id'], $second['refresh_token']), 401, 'invalid_token');
        $this->assertDatabaseHas('audit_logs', ['action' => 'refresh_token_reused', 'subject_id' => $first['device_id']]);
    }

    public function test_refresh_with_another_device_id_does_not_burn_the_owners_token(): void
    {
        $tokens = $this->activateDevice($this->activationCodeFor($this->user()));
        $this->assertCloudError($this->refresh('device-not-mine', $tokens['refresh_token']), 401, 'invalid_token');
        $this->refresh($tokens['device_id'], $tokens['refresh_token'])->assertOk();
    }

    public function test_revoked_device_cannot_sync_or_refresh(): void
    {
        $user = $this->user();
        $tokens = $this->activateDevice($this->activationCodeFor($user));

        $this->withToken($this->loginAs($user))->postJson("/v1/me/devices/{$tokens['device_id']}/revoke")->assertNoContent();

        // Access token bị thu hồi cùng device.
        $this->assertCloudError($this->withToken($tokens['access_token'])->getJson('/v1/_test/sync'), 401, 'invalid_token');
        $this->assertCloudError($this->refresh($tokens['device_id'], $tokens['refresh_token']), 401, 'device_revoked');
    }

    public function test_revoked_device_is_rejected_even_with_a_live_token(): void
    {
        $tokens = $this->activateDevice($this->activationCodeFor($this->user()));
        // Mô phỏng token còn sống (ví dụ thu hồi token bị lỗi giữa chừng): device revoked vẫn bị chặn.
        Device::query()->whereKey($tokens['device_id'])->update(['revoked_at' => now()]);
        $this->assertCloudError($this->withToken($tokens['access_token'])->getJson('/v1/_test/sync'), 401, 'device_revoked');
    }

    public function test_expired_access_token_reports_token_expired(): void
    {
        $tokens = $this->activateDevice($this->activationCodeFor($this->user()));
        $this->travel(3601)->seconds();
        $this->assertCloudError($this->withToken($tokens['access_token'])->getJson('/v1/_test/sync'), 401, 'token_expired');
    }

    public function test_device_logout_revokes_its_tokens(): void
    {
        $tokens = $this->activateDevice($this->activationCodeFor($this->user()));
        $this->withToken($tokens['access_token'])->postJson('/v1/auth/token/revoke')->assertNoContent();
        $this->assertCloudError($this->withToken($tokens['access_token'])->getJson('/v1/_test/sync'), 401, 'invalid_token');
        $this->assertCloudError($this->refresh($tokens['device_id'], $tokens['refresh_token']), 401, 'invalid_token');
    }

    public function test_missing_bearer_token_is_rejected(): void
    {
        $this->assertCloudError($this->getJson('/v1/_test/sync'), 401, 'invalid_token');
    }
}
