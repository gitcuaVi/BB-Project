<?php

declare(strict_types=1);

namespace Tests\Feature\Identity;

use App\Identity\Role;
use App\Models\AuditLog;
use App\Models\User;
use Database\Factories\UserFactory;
use Illuminate\Testing\PendingCommand;
use Illuminate\Testing\TestResponse;
use PHPUnit\Framework\Attributes\DataProvider;
use Symfony\Component\HttpFoundation\Response as HttpResponse;

final class ResetPasswordCommandTest extends IdentityTestCase
{
    private const NEW_PASSWORD = 'mật-khẩu-mới-rất-dài-01';

    public function test_only_the_new_password_works_and_the_role_is_kept(): void
    {
        $user = $this->user(Role::Editor);

        $this->resetTo(self::NEW_PASSWORD, '  '.mb_strtoupper($user->email).' ')
            ->doesntExpectOutputToContain(self::NEW_PASSWORD)
            ->assertSuccessful()
            ->run();

        $this->assertCloudError($this->login($user, UserFactory::PASSWORD), 401, 'invalid_credentials');
        $this->login($user, self::NEW_PASSWORD)->assertOk()->assertJsonPath('role', 'editor');
    }

    public function test_existing_sessions_of_that_user_end_but_studio_devices_and_other_users_stay(): void
    {
        $user = $this->user();
        $other = $this->user();
        $session = $this->login($user, UserFactory::PASSWORD)->json();
        $otherAccess = $this->loginAs($other);
        $device = $this->activateDevice($this->activationCodeFor($user));

        $this->resetTo(self::NEW_PASSWORD, $user->email)
            ->expectsOutputToContain('1 thiết bị Studio')
            ->assertSuccessful()
            ->run();

        $this->assertCloudError($this->withToken($session['access_token'])->getJson('/v1/me/devices'), 401, 'invalid_token');
        $refresh = ['schema_version' => 1, 'refresh_token' => $session['refresh_token']];
        $this->assertCloudError($this->postJson('/v1/auth/user-token/refresh', $refresh), 401, 'invalid_token');
        $this->withToken($otherAccess)->getJson('/v1/me/devices')->assertOk();
        $deviceRefresh = ['schema_version' => 1, 'device_id' => $device['device_id'], 'refresh_token' => $device['refresh_token']];
        $this->postJson('/v1/auth/token/refresh', $deviceRefresh)->assertOk();
    }

    public function test_audit_records_the_reset_without_email_or_password(): void
    {
        $user = $this->user();
        $this->resetTo(self::NEW_PASSWORD, $user->email)->assertSuccessful()->run();

        $audit = AuditLog::query()->where('action', 'password_reset')->sole();
        $this->assertSame($user->id, $audit->subject_id);
        $this->assertSame(['source' => 'console'], $audit->metadata);
        $this->assertStringNotContainsString($user->email, (string) json_encode($audit->toArray()));
    }

    public function test_nothing_changes_when_the_audit_cannot_be_written(): void
    {
        $user = $this->user();
        $access = $this->loginAs($user);
        AuditLog::creating(static function (): void {
            throw new \RuntimeException('audit unavailable');
        });

        try {
            $this->resetTo(self::NEW_PASSWORD, $user->email)->run();
            $this->fail('The audit failure must not be swallowed.');
        } catch (\RuntimeException $error) {
            $this->assertSame('audit unavailable', $error->getMessage());
        } finally {
            AuditLog::flushEventListeners();
        }
        $this->withToken($access)->getJson('/v1/me/devices')->assertOk();
        $this->login($user, UserFactory::PASSWORD)->assertOk();
    }

    /** @return array<string, array{string, string|null}> */
    public static function rejectedPasswords(): array
    {
        return [
            'quá ngắn' => ['ngắn-quá-01', null],
            'dài hơn bcrypt dùng được' => [str_repeat('ậ', 40), null],
            'nhập lại không khớp' => [self::NEW_PASSWORD, self::NEW_PASSWORD.'x'],
        ];
    }

    #[DataProvider('rejectedPasswords')]
    public function test_unusable_password_keeps_the_old_one(string $password, ?string $confirmation): void
    {
        $user = $this->user();
        $command = $this->resetPassword($user->email)->expectsQuestion('Mật khẩu', $password);
        if ($confirmation !== null) {
            $command->expectsQuestion('Nhập lại mật khẩu', $confirmation);
        }
        $command->assertExitCode(2)->run();

        $this->login($user, UserFactory::PASSWORD)->assertOk();
    }

    public function test_unknown_email_and_non_interactive_use_stop_before_asking(): void
    {
        $user = $this->user();
        $this->resetPassword('khong-co@example.test')->assertExitCode(1)->run();
        $this->resetPassword($user->email, ['--no-interaction' => true])->assertExitCode(2)->run();

        $this->assertSame(1, User::query()->count());
        $this->login($user, UserFactory::PASSWORD)->assertOk();
    }

    /** @return TestResponse<HttpResponse> */
    private function login(User $user, string $password): TestResponse
    {
        return $this->postJson('/v1/auth/login', ['schema_version' => 1, 'email' => $user->email, 'password' => $password]);
    }

    private function resetTo(string $password, string $email): PendingCommand
    {
        return $this->resetPassword($email)
            ->expectsQuestion('Mật khẩu', $password)
            ->expectsQuestion('Nhập lại mật khẩu', $password);
    }

    /** @param  array<string, bool>  $options */
    private function resetPassword(string $email, array $options = []): PendingCommand
    {
        $command = $this->artisan('core:reset-password', ['email' => $email, ...$options]);
        $this->assertInstanceOf(PendingCommand::class, $command);

        return $command;
    }
}
