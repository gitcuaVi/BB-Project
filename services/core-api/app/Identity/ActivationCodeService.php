<?php

declare(strict_types=1);

namespace App\Identity;

use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Models\ActivationCode;
use App\Models\User;
use DateTimeImmutable;

/**
 * Activation code `XXXX-XXXX` (bỏ ký tự dễ nhầm 0/O/1/I), dùng một lần, hết hạn ngắn. Người dùng
 * lấy code trên web rồi nhập vào Studio; Studio không bao giờ thấy mật khẩu.
 */
final class ActivationCodeService
{
    private const ALPHABET = 'ABCDEFGHJKLMNPQRSTUVWXYZ23456789';

    /** @return array{code: string, expires_at: DateTimeImmutable} */
    public function create(User $user): array
    {
        $code = self::randomCode();
        $expiresAt = now()->toImmutable()->addMinutes((int) config('core.activation_code_ttl_minutes'));
        ActivationCode::create([
            'user_id' => $user->id,
            'code_hash' => self::hash($code),
            'expires_at' => $expiresAt,
            'created_at' => now(),
        ]);

        return ['code' => $code, 'expires_at' => $expiresAt];
    }

    /** Đánh dấu code đã dùng và trả về bản ghi; gọi trong transaction để chặn dùng đồng thời. */
    public function redeem(string $code): ActivationCode
    {
        $activation = ActivationCode::query()->where('code_hash', self::hash($code))->lockForUpdate()->first();
        if ($activation === null || $activation->used_at !== null || $activation->expires_at <= now()) {
            throw new CloudApiException(CloudErrorCode::ActivationCodeInvalid);
        }
        $activation->forceFill(['used_at' => now()])->save();

        return $activation;
    }

    public static function hash(string $code): string
    {
        return hash('sha256', $code);
    }

    private static function randomCode(): string
    {
        $characters = '';
        for ($index = 0; $index < 8; $index++) {
            $characters .= self::ALPHABET[random_int(0, strlen(self::ALPHABET) - 1)];
        }

        return substr($characters, 0, 4).'-'.substr($characters, 4);
    }
}
