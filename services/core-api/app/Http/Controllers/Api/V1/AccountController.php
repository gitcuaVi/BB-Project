<?php

declare(strict_types=1);

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Http\Errors\RequestId;
use App\Http\Middleware\AuthenticateBearer;
use App\Identity\ActivationCodeService;
use App\Identity\AuditLogger;
use App\Identity\DeviceActivation;
use App\Identity\TokenSubject;
use App\Models\Device;
use App\Models\User;
use App\Support\UtcTime;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Http\Response;

/** Activation code và thiết bị của người dùng hiện tại (scope devices.manage). */
final class AccountController extends Controller
{
    public function createActivationCode(Request $request, ActivationCodeService $codes, AuditLogger $audit): JsonResponse
    {
        $user = self::user($request);
        $created = $codes->create($user);
        $audit->record('activation_code_created', TokenSubject::User, $user->id, 'user', $user->id, RequestId::of($request));

        return new JsonResponse(
            ['schema_version' => 1, 'activation_code' => $created['code'], 'expires_at' => UtcTime::format($created['expires_at'])],
            201,
            ['Cache-Control' => 'no-store'],
        );
    }

    public function listDevices(Request $request): JsonResponse
    {
        $devices = self::user($request)->devices()->orderByDesc('activated_at')->limit(100)->get();

        return new JsonResponse([
            'schema_version' => 1,
            'devices' => $devices->map(fn (Device $device) => array_filter([
                'device_id' => $device->id,
                'device_name' => $device->device_name,
                'os_platform' => $device->os_platform,
                'studio_version' => $device->studio_version,
                'activated_at' => UtcTime::format($device->activated_at),
                'last_seen_at' => $device->last_seen_at === null ? null : UtcTime::format($device->last_seen_at),
                'status' => $device->isRevoked() ? 'revoked' : 'active',
                'revoked_at' => $device->revoked_at === null ? null : UtcTime::format($device->revoked_at),
            ], fn ($value) => $value !== null))->values(),
        ]);
    }

    public function revokeDevice(Request $request, string $deviceId, DeviceActivation $activation): Response
    {
        $user = self::user($request);
        // Thiết bị của người khác trả cùng lỗi với thiết bị không tồn tại.
        $device = $user->devices()->whereKey($deviceId)->first() ?? throw new CloudApiException(CloudErrorCode::DeviceNotFound);
        $activation->revoke($device, TokenSubject::User, $user->id, RequestId::of($request));

        return response()->noContent();
    }

    private static function user(Request $request): User
    {
        $user = $request->attributes->get(AuthenticateBearer::USER);

        return $user instanceof User ? $user : throw new CloudApiException(CloudErrorCode::InvalidToken);
    }
}
