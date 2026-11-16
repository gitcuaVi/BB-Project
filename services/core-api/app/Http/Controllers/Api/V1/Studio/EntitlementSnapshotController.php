<?php

declare(strict_types=1);

namespace App\Http\Controllers\Api\V1\Studio;

use App\Entitlements\SnapshotIssuer;
use App\Http\Controllers\Controller;
use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Http\Middleware\AuthenticateBearer;
use App\Models\Device;
use App\Models\User;
use App\Publishing\SemanticVersion;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use LogicException;

/** GET /v1/entitlements/snapshot (cloud-core.v1, scope studio.sync.read). */
final class EntitlementSnapshotController extends Controller
{
    public function show(Request $request, SnapshotIssuer $issuer): JsonResponse
    {
        $studioVersion = $request->header('Studio-Version');
        if (! is_string($studioVersion) || ! SemanticVersion::isValid($studioVersion)) {
            throw new CloudApiException(CloudErrorCode::InvalidRequest, 'Studio-Version header must be MAJOR.MINOR.PATCH');
        }
        $device = $request->attributes->get(AuthenticateBearer::DEVICE);
        if (! $device instanceof Device) {
            throw new LogicException('auth.bearer:device must run before this controller');
        }
        $snapshot = $issuer->issue($device, User::query()->whereKey($device->user_id)->sole());

        return new JsonResponse($snapshot, 200, ['Cache-Control' => 'no-store']);
    }
}
