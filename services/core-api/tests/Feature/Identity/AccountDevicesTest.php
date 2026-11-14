<?php

declare(strict_types=1);

namespace Tests\Feature\Identity;

use App\Models\AuditLog;

final class AccountDevicesTest extends IdentityTestCase
{
    public function test_lists_active_and_revoked_devices_without_tokens(): void
    {
        $user = $this->user();
        $first = $this->activateDevice($this->activationCodeFor($user));
        $this->travel(1)->minutes();
        $second = $this->activateDevice($this->activationCodeFor($user));
        $access = $this->loginAs($user);
        $this->withToken($access)->postJson("/v1/me/devices/{$first['device_id']}/revoke")->assertNoContent();

        $response = $this->withToken($access)->getJson('/v1/me/devices');
        $response->assertOk();
        $this->assertContract($response, 'device-list-response');
        $this->assertSame([$second['device_id'], $first['device_id']], array_column($response->json('devices'), 'device_id'));
        $this->assertSame(['active', 'revoked'], array_column($response->json('devices'), 'status'));
        $this->assertStringNotContainsString($first['refresh_token'], (string) $response->getContent());
    }

    public function test_revoke_is_idempotent_and_audited_once(): void
    {
        $user = $this->user();
        $device = $this->activateDevice($this->activationCodeFor($user));
        $access = $this->loginAs($user);
        $this->withToken($access)->postJson("/v1/me/devices/{$device['device_id']}/revoke")->assertNoContent();
        $this->withToken($access)->postJson("/v1/me/devices/{$device['device_id']}/revoke")->assertNoContent();
        $this->assertDatabaseCount('audit_logs', AuditLog::query()->where('action', '!=', 'device_revoked')->count() + 1);
    }

    public function test_cannot_revoke_another_users_device(): void
    {
        $owner = $this->user();
        $device = $this->activateDevice($this->activationCodeFor($owner));
        $intruder = $this->user();

        $response = $this->withToken($this->loginAs($intruder))->postJson("/v1/me/devices/{$device['device_id']}/revoke");
        $this->assertCloudError($response, 404, 'device_not_found');
        $this->assertDatabaseHas('devices', ['id' => $device['device_id'], 'revoked_at' => null]);
    }
}
