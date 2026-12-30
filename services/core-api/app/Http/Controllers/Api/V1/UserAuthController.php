<?php

declare(strict_types=1);

namespace App\Http\Controllers\Api\V1;

use App\Contracts\ContractValidator;
use App\Http\Controllers\Api\ContractRequests;
use App\Http\Controllers\Controller;
use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Http\Errors\RequestId;
use App\Http\Middleware\AuthenticateBearer;
use App\Identity\AuditLogger;
use App\Identity\IssuedTokens;
use App\Identity\TokenService;
use App\Identity\TokenSubject;
use App\Models\AuthToken;
use App\Models\User;
use App\Support\UtcTime;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Http\Response;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Hash;

/** Account surface (contracts/openapi/cloud-admin.v1): đăng nhập và token người dùng. */
final class UserAuthController extends Controller
{
    use ContractRequests;

    /** Hash của một chuỗi ngẫu nhiên, để vẫn tốn một lần so khớp khi email không tồn tại. */
    private static ?string $timingDecoyHash = null;

    public function __construct(
        private readonly ContractValidator $contracts,
        private readonly TokenService $tokens,
        private readonly AuditLogger $audit,
    ) {}

    public function login(Request $request): JsonResponse
    {
        $body = $this->contractBody($request, $this->contracts, 'user-login-request');
        $email = mb_strtolower(trim($body->email));
        $user = User::query()->where('email', $email)->first();
        // Luôn so khớp một hash để thời gian phản hồi không lộ email có tồn tại hay không.
        $hash = $user === null ? (self::$timingDecoyHash ??= Hash::make(bin2hex(random_bytes(16)))) : $user->password;
        $passwordMatches = Hash::check($body->password, $hash);
        if ($user === null || ! $passwordMatches) {
            $this->audit->record('login_failed', null, null, 'email', AuditLogger::fingerprint($email), RequestId::of($request));
            throw new CloudApiException(CloudErrorCode::InvalidCredentials);
        }
        $issued = DB::transaction(function () use ($user, $hash, $request): IssuedTokens {
            // So khớp mật khẩu tốn thời gian: nếu mật khẩu vừa được đặt lại trong lúc đó thì mật khẩu
            // cũ không được mở phiên mới sau khi mọi phiên cũ đã bị thu hồi.
            $current = User::query()->whereKey($user->id)->lockForUpdate()->first();
            if ($current === null || ! hash_equals($hash, $current->password)) {
                throw new CloudApiException(CloudErrorCode::InvalidCredentials);
            }
            $issued = $this->tokens->issue(
                TokenSubject::User,
                $current->id,
                $current->role->scopes(),
                (int) config('core.tokens.user_access_ttl_seconds'),
                (int) config('core.tokens.user_refresh_ttl_days'),
            );
            $this->audit->record('login_succeeded', TokenSubject::User, $current->id, 'user', $current->id, RequestId::of($request));

            return $issued;
        });

        return self::tokenResponse($user, $issued);
    }

    public function refresh(Request $request): JsonResponse
    {
        $body = $this->contractBody($request, $this->contracts, 'user-token-refresh-request');
        [$old, $issued] = $this->tokens->rotate(
            $body->refresh_token,
            TokenSubject::User,
            (int) config('core.tokens.user_access_ttl_seconds'),
            (int) config('core.tokens.user_refresh_ttl_days'),
            RequestId::of($request),
        );
        $user = User::query()->find($old->subject_id) ?? throw new CloudApiException(CloudErrorCode::InvalidToken);

        return self::tokenResponse($user, $issued);
    }

    public function revoke(Request $request): Response
    {
        $token = $request->attributes->get(AuthenticateBearer::TOKEN);
        if (! $token instanceof AuthToken) {
            throw new CloudApiException(CloudErrorCode::InvalidToken);
        }
        $this->tokens->revokeFamily($token);

        return response()->noContent();
    }

    private static function tokenResponse(User $user, IssuedTokens $issued): JsonResponse
    {
        return new JsonResponse([
            'schema_version' => 1,
            'user_id' => $user->id,
            'role' => $user->role->value,
            'token_type' => 'Bearer',
            'access_token' => $issued->accessToken,
            'access_token_expires_in_s' => $issued->accessExpiresInSeconds,
            'refresh_token' => $issued->refreshToken,
            'refresh_token_expires_at' => UtcTime::format($issued->refreshExpiresAt),
            'scopes' => $issued->scopes,
        ], 200, ['Cache-Control' => 'no-store']);
    }
}
