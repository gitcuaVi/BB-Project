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
 * Không nâng quyền hay đổi mật khẩu tài khoản đã có; đặt lại mật khẩu bằng core:reset-password.
 */
final class CreateAdmin extends Command
{
    use AsksForNewPassword;

    private const MAX_NAME_CHARACTERS = 255;

    protected $signature = 'core:create-admin
        {email : Email đăng nhập}
        {--name=Admin : Tên hiển thị}';

    protected $description = 'Tạo tài khoản admin; mật khẩu được hỏi qua prompt ẩn';

    public function handle(ContractValidator $contracts, AuditLogger $audit): int
    {
        if (! $this->canAskForPassword()) {
            return self::INVALID;
        }
        $email = $this->normalizedEmail();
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

        $password = $this->askForNewPassword($contracts, $email);
        if ($password === null) {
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

    private function emailTaken(): int
    {
        $this->error('Email này đã có tài khoản. Lệnh không đổi quyền hay mật khẩu tài khoản đã có.');

        return self::FAILURE;
    }
}
