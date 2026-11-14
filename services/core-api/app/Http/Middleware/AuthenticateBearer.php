<?php

declare(strict_types=1);

namespace App\Http\Middleware;

use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Identity\TokenService;
use App\Identity\TokenSubject;
use App\Models\Device;
use App\Models\User;
use Closure;
use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\Response;

/**
 * `auth.bearer:<user|device>,<scope>...`: access token hợp lệ của đúng loại subject và có đủ scope.
 * Device bị thu hồi → `device_revoked` ngay cả khi token còn hạn.
 */
final class AuthenticateBearer
{
    public const TOKEN = 'auth_token';

    public const USER = 'auth_user';

    public const DEVICE = 'auth_device';

    public function __construct(private readonly TokenService $tokens) {}

    public function handle(Request $request, Closure $next, string $subject, string ...$requiredScopes): Response
    {
        $plain = $request->bearerToken();
        if ($plain === null || $plain === '') {
            throw new CloudApiException(CloudErrorCode::InvalidToken);
        }
        $subjectType = TokenSubject::from($subject);
        $token = $this->tokens->authenticate($plain, $subjectType);

        if ($subjectType === TokenSubject::Device) {
            $device = Device::query()->find($token->subject_id) ?? throw new CloudApiException(CloudErrorCode::InvalidToken);
            if ($device->isRevoked()) {
                throw new CloudApiException(CloudErrorCode::DeviceRevoked);
            }
            $device->forceFill(['last_seen_at' => now()])->save();
            $request->attributes->set(self::DEVICE, $device);
        } else {
            $user = User::query()->find($token->subject_id) ?? throw new CloudApiException(CloudErrorCode::InvalidToken);
            $request->attributes->set(self::USER, $user);
        }

        $missing = array_diff($requiredScopes, $token->scopes);
        if ($missing !== []) {
            throw new CloudApiException(CloudErrorCode::InsufficientScope);
        }
        $request->attributes->set(self::TOKEN, $token);

        return $next($request);
    }
}
