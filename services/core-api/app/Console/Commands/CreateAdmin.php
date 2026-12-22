<?php

declare(strict_types=1);

namespace App\Console\Commands;

use App\Contracts\ContractValidator;
use App\Identity\AuditLogger;
use App\Identity\Role;
use App\Models\User;
use Illuminate\Console\Command;
use Illuminate\Database\UniqueConstraintViolationException;
use Illuminate\Support\Facades\DB;

/**
 * Tạo tài khoản admin từ máy chủ, dùng cho admin đầu tiên vì API không có đường tự đăng ký.
 * Mật khẩu chỉ nhập qua prompt ẩn: đối số dòng lệnh sẽ nằm lại trong shell history và danh sách
 * tiến trình. Không nâng quyền hay đổi mật khẩu tài khoản đã có.
 */
final class CreateAdmin extends Command
{
    private const MIN_PASSWORD_CHARACTERS = 12;

    /** bcrypt chỉ dùng 72 byte đầu; dài hơn sẽ bị cắt âm thầm. */
    private const MAX_PASSWORD_BYTES = 72;

    private const MAX_NAME_CHARACTERS = 255;

    protected $signature = 'core:create-admin
        {email : Email đăng nhập}
        {--name=Admin : Tên hiển thị}';

    protected $description = 'Tạo tài khoản admin; mật khẩu được hỏi qua prompt ẩn';

    public function handle(ContractValidator $contracts, AuditLogger $audit): int
    {
        if (! $this->input->isInteractive()) {
            $this->error('Lệnh cần hỏi mật khẩu, không dùng được với --no-interaction.');

            return self::INVALID;
        }
        // Cùng cách chuẩn hóa với đăng nhập, nếu không tài khoản tạo xong sẽ không đăng nhập được.
        $email = mb_strtolower(trim((string) $this->argument('email')));
        $name = trim((string) $this->option('name'));
        if (filter_var($email, FILTER_VALIDATE_EMAIL) === false) {
            $this->error('Email không hợp lệ.');

            return self::INVALID;
        }
        if ($name === '' || mb_strlen($name) > self::MAX_NAME_CHARACTERS) {
            $this->error('Tên phải có từ 1 đến '.self::MAX_NAME_CHARACTERS.' ký tự.');

            return self::INVALID;
        }
        if (User::query()->where('email', $email)->exists()) {
            return $this->emailTaken();
        }

        $password = (string) $this->secret('Mật khẩu', false);
        $problem = $this->passwordProblem($password);
        if ($problem !== null) {
            $this->error($problem);

            return self::INVALID;
        }
        if (! hash_equals($password, (string) $this->secret('Nhập lại mật khẩu', false))) {
            $this->error('Hai lần nhập mật khẩu không khớp.');

            return self::INVALID;
        }
        $login = (object) ['schema_version' => 1, 'email' => $email, 'password' => $password];
        if ($contracts->errorFor('user-login-request', $login) !== null) {
            $this->error('Email hoặc mật khẩu không dùng được với API đăng nhập.');

            return self::INVALID;
        }

        try {
            $user = DB::transaction(function () use ($name, $email, $password, $audit): User {
                $user = User::create(['name' => $name, 'email' => $email, 'password' => $password, 'role' => Role::Admin]);
                $audit->record('admin_created', null, null, 'user', $user->id, null, ['source' => 'console']);

                return $user;
            });
        } catch (UniqueConstraintViolationException) {
            return $this->emailTaken();
        }
        $this->info("Đã tạo admin {$user->id}.");

        return self::SUCCESS;
    }

    private function passwordProblem(string $password): ?string
    {
        return match (true) {
            ! mb_check_encoding($password, 'UTF-8') => 'Mật khẩu không phải UTF-8 hợp lệ.',
            mb_strlen($password) < self::MIN_PASSWORD_CHARACTERS => 'Mật khẩu phải có ít nhất '.self::MIN_PASSWORD_CHARACTERS.' ký tự.',
            strlen($password) > self::MAX_PASSWORD_BYTES => 'Mật khẩu không được dài quá '.self::MAX_PASSWORD_BYTES.' byte.',
            default => null,
        };
    }

    private function emailTaken(): int
    {
        $this->error('Email này đã có tài khoản. Lệnh không đổi quyền hay mật khẩu tài khoản đã có.');

        return self::FAILURE;
    }
}
