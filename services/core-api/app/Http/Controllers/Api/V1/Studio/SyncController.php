<?php

declare(strict_types=1);

namespace App\Http\Controllers\Api\V1\Studio;

use App\Http\Controllers\Controller;
use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Http\Middleware\AuthenticateBearer;
use App\Models\Device;
use App\Models\DeviceSyncState;
use App\Publishing\SemanticVersion;
use App\Sync\ChangeFeed;
use Carbon\CarbonImmutable;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;

/** GET /v1/sync/changes (cloud-core.v1, scope studio.sync.read). */
final class SyncController extends Controller
{
    public function changes(Request $request, ChangeFeed $feed): JsonResponse
    {
        $studioVersion = $request->header('Studio-Version');
        if (! is_string($studioVersion) || ! SemanticVersion::isValid($studioVersion)) {
            throw new CloudApiException(CloudErrorCode::InvalidRequest, 'Studio-Version header must be MAJOR.MINOR.PATCH');
        }
        $cursor = self::cursor($request);
        $page = $feed->page($cursor, self::limit($request));

        $device = $request->attributes->get(AuthenticateBearer::DEVICE);
        if ($device instanceof Device) {
            // Gửi cursor = đã commit tới đó: ghi nhận (ack) idempotent, chỉ tiến.
            self::acknowledge($device, $cursor === null ? 0 : $feed->sequenceOf($cursor), $studioVersion);
        }

        return new JsonResponse($page);
    }

    private static function acknowledge(Device $device, int $sequence, string $studioVersion): void
    {
        DB::transaction(function () use ($device, $sequence, $studioVersion) {
            // Chưa có dòng thì FOR UPDATE không khóa được gì: hai lần sync đầu tiên cùng lúc sẽ cùng
            // insert. Tạo dòng trước (bỏ qua nếu đã có) rồi mới khóa.
            DeviceSyncState::query()->insertOrIgnore(['device_id' => $device->id, 'acknowledged_sequence' => 0, 'studio_version' => $studioVersion, 'last_synced_at' => CarbonImmutable::now('UTC')]);
            $state = DeviceSyncState::query()->lockForUpdate()->findOrFail($device->id);
            $state->fill([
                'acknowledged_sequence' => max($state->acknowledged_sequence, $sequence),
                'studio_version' => $studioVersion,
                'last_synced_at' => CarbonImmutable::now('UTC'),
            ])->save();
        });
    }

    private static function cursor(Request $request): ?string
    {
        $cursor = $request->query('cursor');
        if ($cursor === null) {
            return null;
        }
        if (! is_string($cursor) || $cursor === '' || strlen($cursor) > 512) {
            throw new CloudApiException(CloudErrorCode::InvalidRequest, 'cursor must be 1-512 characters');
        }

        return $cursor;
    }

    private static function limit(Request $request): int
    {
        $limit = $request->query('limit');
        if ($limit === null) {
            return ChangeFeed::DEFAULT_PAGE_SIZE;
        }
        if (! is_string($limit) || preg_match('/^[1-9]\d{0,2}$/', $limit) !== 1 || (int) $limit > ChangeFeed::MAX_PAGE_SIZE) {
            throw new CloudApiException(CloudErrorCode::InvalidRequest, 'limit must be an integer from 1 to 200');
        }

        return (int) $limit;
    }
}
