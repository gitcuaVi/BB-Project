<?php

declare(strict_types=1);

namespace App\Http\Middleware;

use App\Http\Errors\RequestId;
use Closure;
use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\Response;

/** Gắn correlation ID cho mọi request và trả lại qua header `X-Request-Id`. */
final class AssignRequestId
{
    public function handle(Request $request, Closure $next): Response
    {
        $id = RequestId::of($request);
        $response = $next($request);
        $response->headers->set(RequestId::HEADER, $id);

        return $response;
    }
}
