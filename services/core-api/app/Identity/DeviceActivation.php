<?php

declare(strict_types=1);

namespace App\Identity;

use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Models\Device;
use App\Support\SemanticVersion;
use Illuminate\Support\Facades\DB;

/** Đổi activation code lấy device + token Studio (least privilege: chỉ scope `studio.*`). */
final class DeviceActivation
{
    public function __construct(
        private readonly ActivationCodeService $codes,
        private readonly TokenService $tokens,
        private readonly AuditLogger $audit,
    ) {}

    /** @return array{Device, IssuedTokens} */
    public function activate(string $activationCode, string $deviceName, string $studioVersion, string $osPlatform, ?string $requestId): array
    {
        if (SemanticVersion::compare($studioVersion, (string) config('core.minimum_studio_version')) < 0) {
            throw new CloudApiException(CloudErrorCode::StudioVersionUnsupported);
        }

        return DB::transaction(function () use ($activationCode, $deviceName, $studioVersion, $osPlatform, $requestId) {
            $activation = $this->codes->redeem($activationCode);
            $device = Device::create([
                'user_id' => $activation->user_id,
                'device_name' => $deviceName,
                'os_platform' => $osPlatform,
                'studio_version' => $studioVersion,
                'activated_at' => now(),
            ]);
            $activation->forceFill(['device_id' => $device->id])->save();
            $issued = $this->tokens->issue(
                TokenSubject::Device,
                $device->id,
                TokenSubject::DEVICE_SCOPES,
                (int) config('core.tokens.device_access_ttl_seconds'),
                (int) config('core.tokens.device_refresh_ttl_days'),
            );
            $this->audit->record('device_activated', TokenSubject::User, $activation->user_id, 'device', $device->id, $requestId, ['studio_version' => $studioVersion]);

            return [$device, $issued];
        });
    }

    public function revoke(Device $device, TokenSubject $actorType, string $actorId, ?string $requestId): void
    {
        DB::transaction(function () use ($device, $actorType, $actorId, $requestId) {
            if (! $device->isRevoked()) {
                $device->forceFill(['revoked_at' => now()])->save();
                $this->audit->record('device_revoked', $actorType, $actorId, 'device', $device->id, $requestId);
            }
            $this->tokens->revokeSubject(TokenSubject::Device, $device->id);
        });
    }
}
