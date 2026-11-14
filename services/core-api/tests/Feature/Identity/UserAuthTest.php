<?php

declare(strict_types=1);

namespace Tests\Feature\Identity;

use App\Identity\Role;
use App\Models\AuditLog;
use Database\Factories\UserFactory;

final class UserAuthTest extends IdentityTestCase
{
    public function test_login_returns_scopes_derived_from_role(): void
    {
        foreach (Role::cases() as $role) {
            $user = $this->user($role);
            $response = $this->postJson('/v1/auth/login', ['schema_version' => 1, 'email' => $user->email, 'password' => UserFactory::PASSWORD]);
            $response->assertOk();
            $this->assertContract($response, 'user-token-response');
            $this->assertSame($role->scopes(), $response->json('scopes'));
            $this->assertStringContainsString('no-store', (string) $response->headers->get('Cache-Control'));
        }
    }

    public function test_wrong_password_and_unknown_email_look_the_same(): void
    {
        $user = $this->user();
        $wrongPassword = $this->postJson('/v1/auth/login', ['schema_version' => 1, 'email' => $user->email, 'password' => 'not-the-password']);
        $unknownEmail = $this->postJson('/v1/auth/login', ['schema_version' => 1, 'email' => 'nobody@example.com', 'password' => 'not-the-password']);

        $this->assertCloudError($wrongPassword, 401, 'invalid_credentials');
        $this->assertCloudError($unknownEmail, 401, 'invalid_credentials');
        $this->assertSame($wrongPassword->json('error'), $unknownEmail->json('error'));
    }

    public function test_failed_logins_are_audited_without_raw_email(): void
    {
        $this->postJson('/v1/auth/login', ['schema_version' => 1, 'email' => 'victim@example.com', 'password' => 'guess-guess']);
        $log = AuditLog::query()->where('action', 'login_failed')->firstOrFail();
        $this->assertStringNotContainsString('victim@example.com', json_encode($log->toArray(), JSON_THROW_ON_ERROR));
    }

    public function test_login_is_rate_limited_per_email_and_ip(): void
    {
        $user = $this->user();
        for ($attempt = 0; $attempt < 5; $attempt++) {
            $this->postJson('/v1/auth/login', ['schema_version' => 1, 'email' => $user->email, 'password' => 'wrong-password']);
        }
        $blocked = $this->postJson('/v1/auth/login', ['schema_version' => 1, 'email' => $user->email, 'password' => UserFactory::PASSWORD]);
        $this->assertCloudError($blocked, 429, 'rate_limited');
        $this->assertNotNull($blocked->headers->get('Retry-After'));
        $this->assertTrue($blocked->json('error.is_retryable'));

        // Email khác từ cùng IP không bị khóa theo.
        $other = $this->user();
        $this->postJson('/v1/auth/login', ['schema_version' => 1, 'email' => $other->email, 'password' => UserFactory::PASSWORD])->assertOk();
    }

    public function test_user_refresh_rotates_and_logout_revokes(): void
    {
        $user = $this->user();
        $login = $this->postJson('/v1/auth/login', ['schema_version' => 1, 'email' => $user->email, 'password' => UserFactory::PASSWORD])->json();

        $refreshed = $this->postJson('/v1/auth/user-token/refresh', ['schema_version' => 1, 'refresh_token' => $login['refresh_token']]);
        $refreshed->assertOk();
        $this->assertContract($refreshed, 'user-token-response');

        $access = (string) $refreshed->json('access_token');
        $this->withToken($access)->postJson('/v1/auth/user-token/revoke')->assertNoContent();
        $this->assertCloudError($this->withToken($access)->getJson('/v1/me/devices'), 401, 'invalid_token');
    }

    public function test_least_privilege_editor_cannot_manage_devices(): void
    {
        $editor = $this->user(Role::Editor);
        $response = $this->withToken($this->loginAs($editor))->postJson('/v1/me/activation-codes');
        $this->assertCloudError($response, 403, 'insufficient_scope');
    }

    public function test_device_tokens_cannot_call_account_endpoints(): void
    {
        $tokens = $this->activateDevice($this->activationCodeFor($this->user()));
        $this->assertCloudError($this->withToken($tokens['access_token'])->getJson('/v1/me/devices'), 401, 'invalid_token');
    }
}
