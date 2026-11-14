<?php

declare(strict_types=1);

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Summaries\SessionReport;
use Carbon\CarbonImmutable;
use Exception;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;

/** GET /v1/reports/sessions (cloud-admin.v1, scope reports.read). */
final class ReportController extends Controller
{
    private const DEFAULT_DAYS = 30;

    private const MAX_DAYS = 366;

    public function sessions(Request $request, SessionReport $report): JsonResponse
    {
        $to = self::time($request, 'to') ?? CarbonImmutable::now('UTC');
        $from = self::time($request, 'from') ?? $to->subDays(self::DEFAULT_DAYS);
        if ($from >= $to || $from->diffInDays($to) > self::MAX_DAYS) {
            throw new CloudApiException(CloudErrorCode::InvalidRequest, 'from must be before to and the range at most 366 days');
        }
        $gamePackId = $request->query('game_pack_id');
        if ($gamePackId !== null && (! is_string($gamePackId) || $gamePackId === '' || strlen($gamePackId) > 256)) {
            throw new CloudApiException(CloudErrorCode::InvalidRequest, 'game_pack_id must be 1-256 characters');
        }

        return new JsonResponse($report->build($from, $to, $gamePackId));
    }

    private static function time(Request $request, string $name): ?CarbonImmutable
    {
        $value = $request->query($name);
        if ($value === null) {
            return null;
        }
        // RFC 3339 có múi giờ; quy về UTC.
        if (! is_string($value) || preg_match('/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d{1,6})?(Z|[+-]\d{2}:\d{2})$/', $value) !== 1) {
            throw new CloudApiException(CloudErrorCode::InvalidRequest, "{$name} must be an RFC 3339 date-time");
        }
        try {
            return (new CarbonImmutable($value))->setTimezone('UTC');
        } catch (Exception $exception) {
            throw new CloudApiException(CloudErrorCode::InvalidRequest, "{$name} must be an RFC 3339 date-time", previous: $exception);
        }
    }
}
