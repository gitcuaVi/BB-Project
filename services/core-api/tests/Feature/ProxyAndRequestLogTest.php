<?php

declare(strict_types=1);

namespace Tests\Feature;

use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Log;
use Illuminate\Support\Facades\Route;
use Monolog\Formatter\JsonFormatter;
use Tests\TestCase;

final class ProxyAndRequestLogTest extends TestCase
{
    protected function setUp(): void
    {
        parent::setUp();
        Route::get('/_test/ip', fn (Request $request) => response()->json(['ip' => $request->ip()]));
    }

    protected function tearDown(): void
    {
        // Danh sách proxy là state tĩnh của Symfony Request.
        Request::setTrustedProxies([], Request::HEADER_X_FORWARDED_FOR);
        parent::tearDown();
    }

    public function test_forwarded_ip_is_ignored_when_no_proxy_is_trusted(): void
    {
        config(['trustedproxy.proxies' => null]);

        $this->assertSame('127.0.0.1', $this->ipSeenWith('203.0.113.9'));
    }

    public function test_forwarded_ip_is_used_only_from_a_trusted_proxy(): void
    {
        config(['trustedproxy.proxies' => '10.0.0.0/8, 127.0.0.1']);
        $this->assertSame('203.0.113.9', $this->ipSeenWith('203.0.113.9'));

        config(['trustedproxy.proxies' => '10.0.0.0/8']);
        $this->assertSame('127.0.0.1', $this->ipSeenWith('203.0.113.9'));
    }

    public function test_json_log_line_carries_the_request_id_returned_to_the_client(): void
    {
        $path = (string) tempnam(sys_get_temp_dir(), 'core-log');
        config(['logging.channels.stderr.handler_with.stream' => $path, 'logging.channels.stderr.formatter' => JsonFormatter::class]);
        Route::get('/_test/log', function () {
            Log::channel('stderr')->warning('probe');

            return response()->json([]);
        });

        $requestId = $this->getJson('/_test/log')->headers->get('X-Request-Id');
        $line = json_decode((string) file_get_contents($path), true, 16, JSON_THROW_ON_ERROR);
        Log::forgetChannel('stderr');
        @unlink($path);

        $this->assertSame('probe', $line['message']);
        $this->assertNotNull($requestId);
        $this->assertSame($requestId, $line['extra']['request_id']);
    }

    public function test_client_errors_are_logged_as_info_and_server_errors_as_error(): void
    {
        $spy = Log::spy();
        Route::get('/_test/client-error', fn () => throw new CloudApiException(CloudErrorCode::TokenExpired));
        Route::get('/_test/server-error', fn () => throw new CloudApiException(CloudErrorCode::ServiceUnavailable));

        $this->getJson('/_test/client-error')->assertStatus(401);
        $spy->shouldHaveReceived('info')->once()->with('token_expired');
        $spy->shouldNotHaveReceived('error');

        $this->getJson('/_test/server-error')->assertStatus(503);
        $spy->shouldHaveReceived('error')->once();
    }

    private function ipSeenWith(string $forwardedFor): string
    {
        return (string) $this->getJson('/_test/ip', ['X-Forwarded-For' => $forwardedFor])->json('ip');
    }
}
