<?php

declare(strict_types=1);

namespace App\Http\Errors;

use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use RuntimeException;
use Throwable;

/** Lỗi có code ổn định; render thành body cloud-api-error v1. */
final class CloudApiException extends RuntimeException
{
    public function __construct(
        public readonly CloudErrorCode $errorCode,
        string $message = '',
        public readonly ?int $retryAfterSeconds = null,
        ?Throwable $previous = null,
    ) {
        parent::__construct($message === '' ? $errorCode->value : $message, 0, $previous);
    }

    public static function respond(Request $request, CloudErrorCode $code, ?int $retryAfterSeconds = null, ?string $message = null): JsonResponse
    {
        $error = [
            'code' => $code->value,
            'category' => $code->category(),
            'is_retryable' => $code->isRetryable(),
        ];
        if ($code->category() === 'unavailable') {
            $error['retry_after_s'] = max(1, min(3600, $retryAfterSeconds ?? 1));
        }
        if ($message !== null && $message !== '') {
            $error['message'] = mb_substr($message, 0, 500);
        }
        $response = new JsonResponse(
            ['schema_version' => 1, 'request_id' => RequestId::of($request), 'error' => $error],
            $code->httpStatus(),
        );
        if (isset($error['retry_after_s'])) {
            $response->headers->set('Retry-After', (string) $error['retry_after_s']);
        }

        return $response;
    }

    public function toResponse(Request $request): JsonResponse
    {
        // Message chỉ có khi được truyền tường minh (chuỗi cố định cho người đọc, không chứa dữ liệu nhạy cảm).
        $message = $this->getMessage() === $this->errorCode->value ? null : $this->getMessage();

        return self::respond($request, $this->errorCode, $this->retryAfterSeconds, $message);
    }
}
