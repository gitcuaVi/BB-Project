<?php

declare(strict_types=1);

namespace App\Console\Commands;

use App\Contracts\ContractValidator;
use App\Identity\AuditLogger;
use App\Identity\TokenService;
use App\Identity\TokenSubject;
use App\Models\User;
use Illuminate\Console\Command;
use Illuminate\Support\Facades\DB;

/**
 * Đặt mật khẩu mới từ máy chủ khi chủ tài khoản quên mật khẩu; API không có đường tự đặt lại.
 * Mọi phiên đăng nhập của tài khoản bị thu hồi. Thiết bị Studio không dùng mật khẩu nên vẫn giữ.
 */
final class ResetPassword extends Command
{
    use AsksForNewPassword;

    protected $signature = 'core:reset-password
        {email : Email của tài khoản}';

    protected $description = 'Đặt lại mật khẩu của một tài khoản; mật khẩu được hỏi qua prompt ẩn';

    public function handle(ContractValidator $contracts, TokenService $tokens, AuditLogger $audit): int
    {
        if (! $this->canAskForPassword()) {
            return self::INVALID;
        }
        $email = $this->normalizedEmail();
        $user = User::query()->where('email', $email)->first();
        if ($user === null) {
            $this->error('Không có tài khoản nào dùng email này.');

            return self::FAILURE;
        }
        $password = $this->askForNewPassword($contracts, $email);
        if ($password === null) {
            return self::INVALID;
        }

        DB::transaction(function () use ($user, $password, $tokens, $audit): void {
            $user->fill(['password' => $password])->save();
            $tokens->revokeSubject(TokenSubject::User, $user->id);
            $audit->record('password_reset', null, null, 'user', $user->id, null, ['source' => 'console']);
        });
        $this->info('Đã đặt lại mật khẩu. Các phiên đăng nhập cũ đã hết hiệu lực.');
        $devices = $user->devices()->whereNull('revoked_at')->count();
        if ($devices > 0) {
            $this->line("{$devices} thiết bị Studio của tài khoản vẫn hoạt động. Nếu nghi tài khoản bị lộ, hãy thu hồi các thiết bị lạ.");
        }

        return self::SUCCESS;
    }
}
