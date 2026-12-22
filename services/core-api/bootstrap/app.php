<?php

use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Http\Middleware\AssignRequestId;
use App\Http\Middleware\AuthenticateBearer;
use Illuminate\Foundation\Application;
use Illuminate\Foundation\Configuration\Exceptions;
use Illuminate\Foundation\Configuration\Middleware;
use Illuminate\Http\Exceptions\ThrottleRequestsException;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Log;
use Symfony\Component\HttpKernel\Exception\HttpExceptionInterface;

return Application::configure(basePath: dirname(__DIR__))
    ->withRouting(
        api: __DIR__.'/../routes/api.php',
        apiPrefix: '',
        commands: __DIR__.'/../routes/console.php',
        health: '/up',
    )
    ->withMiddleware(function (Middleware $middleware): void {
        $middleware->prepend(AssignRequestId::class);
        $middleware->alias(['auth.bearer' => AuthenticateBearer::class]);
    })
    ->withExceptions(function (Exceptions $exceptions): void {
        // Lỗi 4xx là câu trả lời bình thường cho client (token hết hạn, rate limit), không phải sự cố.
        // Lỗi 5xx (ví dụ thiếu khóa ký) vẫn theo đường báo lỗi mặc định ở mức error.
        $exceptions->report(function (CloudApiException $exception): bool {
            if ($exception->errorCode->httpStatus() >= 500) {
                return true;
            }
            Log::info($exception->errorCode->value);

            return false;
        });

        $isApi = fn (Request $request) => $request->is('v1/*');

        $exceptions->render(fn (CloudApiException $exception, Request $request) => $exception->toResponse($request));

        $exceptions->render(function (ThrottleRequestsException $exception, Request $request) use ($isApi) {
            if (! $isApi($request)) {
                return null;
            }
            $retryAfter = (int) ($exception->getHeaders()['Retry-After'] ?? 60);

            return CloudApiException::respond($request, CloudErrorCode::RateLimited, $retryAfter);
        });

        // Lỗi ngoài dự kiến trên API: không lộ chi tiết, trả internal_error theo contract.
        $exceptions->render(function (Throwable $exception, Request $request) use ($isApi) {
            if (! $isApi($request) || $exception instanceof HttpExceptionInterface) {
                return null;
            }

            return CloudApiException::respond($request, CloudErrorCode::InternalError);
        });
    })->create();
