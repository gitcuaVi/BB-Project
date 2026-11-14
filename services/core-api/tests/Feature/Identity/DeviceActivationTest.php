<?php

declare(strict_types=1);

namespace Tests\Feature\Identity;

use App\Models\ActivationCode;
use App\Models\AuthToken;

final class DeviceActivationTest extends IdentityTestCase
{
    public function test_streamer_activates_studio_with_a_one_time_code(): void
    {
        $user = $this->user();
        $tokens = $this->activateDevice($this->activationCodeFor($user));

        $this->assertSame(['studio.sync.read', 'studio.package.download', 'studio.summary.write'], $tokens['scopes']);
        $this->assertDatabaseHas('devices', ['id' => $tokens['device_id'], 'user_id' => $user->id, 'revoked_at' => null]);
        $this->assertDatabaseHas('audit_logs', ['action' => 'device_activated', 'subject_id' => $tokens['device_id']]);
    }

    public function test_tokens_and_codes_are_stored_only_as_hashes(): void
    {
        $code = $this->activationCodeFor($this->user());
        $tokens = $this->activateDevice($code);

        $this->assertDatabaseMissing('activation_codes', ['code_hash' => $code]);
        $this->assertDatabaseHas('activation_codes', ['code_hash' => hash('sha256', $code)]);
        foreach (AuthToken::all() as $token) {
            $this->assertNotSame($tokens['access_token'], $token->token_hash);
            $this->assertNotSame($tokens['refresh_token'], $token->token_hash);
        }
        $this->assertDatabaseHas('auth_tokens', ['token_hash' => hash('sha256', $tokens['refresh_token'])]);
    }

    public function test_activation_code_works_only_once(): void
    {
        $code = $this->activationCodeFor($this->user());
        $this->activateDevice($code);

        $second = $this->postJson('/v1/devices/activate', ['schema_version' => 1, 'activation_code' => $code, 'device_name' => 'Máy 2', 'studio_version' => '1.2.0', 'os_platform' => 'windows']);
        $this->assertCloudError($second, 401, 'activation_code_invalid');
    }

    public function test_expired_activation_code_is_rejected(): void
    {
        $code = $this->activationCodeFor($this->user());
        $this->travel(11)->minutes();

        $response = $this->postJson('/v1/devices/activate', ['schema_version' => 1, 'activation_code' => $code, 'device_name' => 'Máy', 'studio_version' => '1.2.0', 'os_platform' => 'windows']);
        $this->assertCloudError($response, 401, 'activation_code_invalid');
        $this->assertNull(ActivationCode::query()->first()?->used_at);
    }

    public function test_body_is_validated_against_the_contract(): void
    {
        $lowercase = $this->postJson('/v1/devices/activate', ['schema_version' => 1, 'activation_code' => 'k7mq-4xzp', 'device_name' => 'Máy', 'studio_version' => '1.2.0', 'os_platform' => 'windows']);
        $this->assertCloudError($lowercase, 400, 'invalid_request');

        $future = $this->postJson('/v1/devices/activate', ['schema_version' => 2, 'activation_code' => 'K7MQ-4XZP']);
        $this->assertCloudError($future, 400, 'unsupported_schema_version');

        $notJson = $this->call('POST', '/v1/devices/activate', [], [], [], ['CONTENT_TYPE' => 'application/json'], 'not json');
        $this->assertCloudError($notJson, 400, 'invalid_request');
    }

    public function test_outdated_studio_cannot_activate(): void
    {
        config(['core.minimum_studio_version' => '1.10.0']);
        $code = $this->activationCodeFor($this->user());

        $response = $this->postJson('/v1/devices/activate', ['schema_version' => 1, 'activation_code' => $code, 'device_name' => 'Máy', 'studio_version' => '1.9.9', 'os_platform' => 'windows']);
        $this->assertCloudError($response, 409, 'studio_version_unsupported');
        // Code chưa bị tiêu: Studio cập nhật rồi dùng lại được.
        $this->activateDevice($code, '1.10.0');
    }

    public function test_every_response_carries_a_request_id(): void
    {
        $response = $this->postJson('/v1/devices/activate', ['schema_version' => 1]);
        $this->assertSame($response->headers->get('X-Request-Id'), $response->json('request_id'));
    }
}
