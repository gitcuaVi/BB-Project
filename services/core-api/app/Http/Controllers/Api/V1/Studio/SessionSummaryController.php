<?php

declare(strict_types=1);

namespace App\Http\Controllers\Api\V1\Studio;

use App\Contracts\ContractValidator;
use App\Http\Controllers\Api\ContractRequests;
use App\Http\Controllers\Controller;
use App\Http\Middleware\AuthenticateBearer;
use App\Models\Device;
use App\Summaries\SummaryIngest;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use LogicException;

/** POST /v1/session-summaries (cloud-core.v1, scope studio.summary.write). Body không bao giờ được log. */
final class SessionSummaryController extends Controller
{
    use ContractRequests;

    public function store(Request $request, ContractValidator $contracts, SummaryIngest $ingest): JsonResponse
    {
        $body = $this->contractBody($request, $contracts, 'session-summary');
        $device = $request->attributes->get(AuthenticateBearer::DEVICE);
        if (! $device instanceof Device) {
            throw new LogicException('auth.bearer:device must run before this controller');
        }
        $summary = json_decode((string) json_encode($body, JSON_THROW_ON_ERROR), true, 64, JSON_THROW_ON_ERROR);
        $outcome = $ingest->ingest($device, $summary);

        return new JsonResponse($outcome->toContract(), $outcome->isNew ? 201 : 200);
    }
}
