<?php

declare(strict_types=1);

namespace App\Console\Commands;

use App\Contracts\ContractValidator;
use Illuminate\Console\Command;

/**
 * Hỏi mật khẩu mới hai lần qua prompt ẩn. Không nhận mật khẩu bằng đối số vì nó sẽ nằm lại trong
 * shell history và danh sách tiến trình.
 *
 * @phpstan-require-extends Command
 */
trait AsksForNewPassword
{
    private const MIN_PASSWORD_CHARACTERS = 12;

    /** bcrypt chỉ dùng 72 byte đầu; dài hơn sẽ bị cắt âm thầm. */
    private const MAX_PASSWORD_BYTES = 72;

    private function canAskForPassword(): bool
    {
        if ($this->input->isInteractive()) {
            return true;
        }
        $this->error('Lệnh cần hỏi mật khẩu, không dùng được với --no-interaction.');

        return false;
    }

    /** Cùng cách chuẩn hóa với đăng nhập, nếu không tài khoản sẽ không đăng nhập được. */
    private function normalizedEmail(): string
    {
        return mb_strtolower(trim((string) $this->argument('email')));
    }

    /** Mật khẩu dùng được với API đăng nhập, hoặc null sau khi đã báo lý do. */
    private function askForNewPassword(ContractValidator $contracts, string $email): ?string
    {
        $password = (string) $this->secret('Mật khẩu', false);
        $problem = self::passwordProblem($password);
        if ($problem === null && ! hash_equals($password, (string) $this->secret('Nhập lại mật khẩu', false))) {
            $problem = 'Hai lần nhập mật khẩu không khớp.';
        }
        $login = (object) ['schema_version' => 1, 'email' => $email, 'password' => $password];
        if ($problem === null && $contracts->errorFor('user-login-request', $login) !== null) {
            $problem = 'Email hoặc mật khẩu không dùng được với API đăng nhập.';
        }
        if ($problem === null) {
            return $password;
        }
        $this->error($problem);

        return null;
    }

    private static function passwordProblem(string $password): ?string
    {
        return match (true) {
            ! mb_check_encoding($password, 'UTF-8') => 'Mật khẩu không phải UTF-8 hợp lệ.',
            mb_strlen($password) < self::MIN_PASSWORD_CHARACTERS => 'Mật khẩu phải có ít nhất '.self::MIN_PASSWORD_CHARACTERS.' ký tự.',
            strlen($password) > self::MAX_PASSWORD_BYTES => 'Mật khẩu không được dài quá '.self::MAX_PASSWORD_BYTES.' byte.',
            default => null,
        };
    }
}
