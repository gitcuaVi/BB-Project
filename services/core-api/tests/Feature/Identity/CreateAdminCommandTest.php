<?php

declare(strict_types=1);

namespace Tests\Feature\Identity;

use App\Identity\Role;
use App\Models\AuditLog;
use App\Models\User;
use Illuminate\Testing\PendingCommand;
use PHPUnit\Framework\Attributes\DataProvider;

final class CreateAdminCommandTest extends IdentityTestCase
{
    private const PASSWORD = 'mật-khẩu-rất-dài-01';

    public function test_created_admin_can_log_in_and_use_an_admin_endpoint(): void
    {
        $this->createAdmin('  Chu.Kenh@Example.TEST ')
            ->expectsQuestion('Mật khẩu', self::PASSWORD)
            ->expectsQuestion('Nhập lại mật khẩu', self::PASSWORD)
            ->doesntExpectOutputToContain(self::PASSWORD)
            ->assertSuccessful()
            ->run();

        $user = User::query()->sole();
        $this->assertSame('chu.kenh@example.test', $user->email);
        $this->assertSame(Role::Admin, $user->role);
        $this->assertNotSame(self::PASSWORD, $user->password);

        $login = $this->postJson('/v1/auth/login', ['schema_version' => 1, 'email' => $user->email, 'password' => self::PASSWORD]);
        $login->assertOk();
        $this->withToken((string) $login->json('access_token'))->getJson('/v1/reports/sessions')->assertOk();
    }

    public function test_audit_records_the_creation_without_email_or_password(): void
    {
        $this->createAdmin('chu.kenh@example.test')
            ->expectsQuestion('Mật khẩu', self::PASSWORD)
            ->expectsQuestion('Nhập lại mật khẩu', self::PASSWORD)
            ->assertSuccessful()
            ->run();

        $audit = AuditLog::query()->where('action', 'admin_created')->sole();
        $this->assertSame(User::query()->sole()->id, $audit->subject_id);
        $this->assertSame(['source' => 'console'], $audit->metadata);
        $this->assertStringNotContainsString('chu.kenh', (string) json_encode($audit->toArray()));
    }

    public function test_existing_account_is_neither_promoted_nor_changed(): void
    {
        $streamer = $this->user();
        $before = $streamer->fresh()?->getAttributes();

        $this->createAdmin(mb_strtoupper($streamer->email))->assertFailed()->run();

        $this->assertSame($before, $streamer->fresh()?->getAttributes());
        $this->assertSame(1, User::query()->count());
        $this->assertSame(0, AuditLog::query()->count());
    }

    public function test_account_is_rolled_back_when_the_audit_cannot_be_written(): void
    {
        AuditLog::creating(static function (): void {
            throw new \RuntimeException('audit unavailable');
        });

        try {
            $this->createAdmin('chu.kenh@example.test')
                ->expectsQuestion('Mật khẩu', self::PASSWORD)
                ->expectsQuestion('Nhập lại mật khẩu', self::PASSWORD)
                ->run();
            $this->fail('The audit failure must not be swallowed.');
        } catch (\RuntimeException $error) {
            $this->assertSame('audit unavailable', $error->getMessage());
        } finally {
            AuditLog::flushEventListeners();
        }
        $this->assertSame(0, User::query()->count());
    }

    #[DataProvider('rejectedPasswords')]
    public function test_unusable_password_is_rejected(string $password): void
    {
        $this->createAdmin('chu.kenh@example.test')->expectsQuestion('Mật khẩu', $password)->assertExitCode(2)->run();

        $this->assertSame(0, User::query()->count());
    }

    /** @return array<string, array{string}> */
    public static function rejectedPasswords(): array
    {
        return [
            'empty' => [''],
            'eleven characters' => ['ngắn-quá-01'],
            // 40 ký tự nhưng 120 byte: bcrypt sẽ bỏ phần sau byte 72.
            'longer than bcrypt can use' => [str_repeat('ậ', 40)],
        ];
    }

    public function test_mismatched_confirmation_is_rejected(): void
    {
        $this->createAdmin('chu.kenh@example.test')
            ->expectsQuestion('Mật khẩu', self::PASSWORD)
            ->expectsQuestion('Nhập lại mật khẩu', self::PASSWORD.'x')
            ->assertExitCode(2)
            ->run();

        $this->assertSame(0, User::query()->count());
    }

    public function test_invalid_email_and_non_interactive_use_are_rejected_before_asking(): void
    {
        $this->createAdmin('khong-phai-email')->assertExitCode(2)->run();
        $this->createAdmin('chu.kenh@example.test', ['--no-interaction' => true])->assertExitCode(2)->run();

        $this->assertSame(0, User::query()->count());
    }

    /** @param  array<string, bool>  $options */
    private function createAdmin(string $email, array $options = []): PendingCommand
    {
        $command = $this->artisan('core:create-admin', ['email' => $email, ...$options]);
        $this->assertInstanceOf(PendingCommand::class, $command);

        return $command;
    }
}
