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
use App\Identity\DeviceActivation;
use App\Identity\IssuedTokens;
use App\Identity\TokenService;
use App\Identity\TokenSubject;
use App\Models\AuthToken;
use App\Models\Device;
use App\Support\UtcTime;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Http\Response;

/** Studio surface (contracts/openapi/cloud-core.v1): activate, refresh, revoke device token. */
final class DeviceAuthController extends Controller
{
    use ContractRequests;

    public function __construct(private readonly ContractValidator $contracts) {}

    public function activate(Request $request, DeviceActivation $activation): JsonResponse
    {
        $body = $this->contractBody($request, $this->contracts, 'device-activation-request');
        [$device, $issued] = $activation->activate($body->activation_code, $body->device_name, $body->studio_version, $body->os_platform, RequestId::of($request));

        return self::tokenResponse($device, $issued, 201);
    }

    public function refresh(Request $request, TokenService $tokens): JsonResponse
    {
        $body = $this->contractBody($request, $this->contracts, 'token-refresh-request');
        // Kiểm tra trước khi xoay vòng: token sai device hoặc device đã thu hồi không được làm mất
        // refresh token của chủ hợp lệ.
        if ($tokens->refreshTokenSubjectId($body->refresh_token, TokenSubject::Device) !== $body->device_id) {
            throw new CloudApiException(CloudErrorCode::InvalidToken);
        }
        $device = Device::query()->find($body->device_id) ?? throw new CloudApiException(CloudErrorCode::InvalidToken);
        if ($device->isRevoked()) {
            $tokens->revokeSubject(TokenSubject::Device, $device->id);
            throw new CloudApiException(CloudErrorCode::DeviceRevoked);
        }
        [, $issued] = $tokens->rotate(
            $body->refresh_token,
            TokenSubject::Device,
            (int) config('core.tokens.device_access_ttl_seconds'),
            (int) config('core.tokens.device_refresh_ttl_days'),
            RequestId::of($request),
        );

        return self::tokenResponse($device, $issued, 200);
    }

    public function revoke(Request $request, TokenService $tokens): Response
    {
        $token = $request->attributes->get(AuthenticateBearer::TOKEN);
        if (! $token instanceof AuthToken) {
            throw new CloudApiException(CloudErrorCode::InvalidToken);
        }
        $tokens->revokeFamily($token->family_id);

        return response()->noContent();
    }

    private static function tokenResponse(Device $device, IssuedTokens $issued, int $status): JsonResponse
    {
        return new JsonResponse([
            'schema_version' => 1,
            'device_id' => $device->id,
            'token_type' => 'Bearer',
            'access_token' => $issued->accessToken,
            'access_token_expires_in_s' => $issued->accessExpiresInSeconds,
            'refresh_token' => $issued->refreshToken,
            'refresh_token_expires_at' => UtcTime::format($issued->refreshExpiresAt),
            'scopes' => $issued->scopes,
        ], $status, ['Cache-Control' => 'no-store']);
    }
}
