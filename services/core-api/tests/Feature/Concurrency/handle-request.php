<?php

declare(strict_types=1);

/*
 * Xử lý một HTTP request trong tiến trình riêng, với kết nối database riêng. ConcurrencyTestCase
 * gửi mô tả request qua stdin và đọc status cùng body từ stdout.
 */

use Illuminate\Contracts\Http\Kernel;
use Illuminate\Foundation\Application;
use Illuminate\Http\Request;

require __DIR__.'/../../../vendor/autoload.php';

/** @var Application $app */
$app = require __DIR__.'/../../../bootstrap/app.php';

/** @var array{method: string, uri: string, headers: array<string, string>, body: array<string, mixed>|null, config: array<string, mixed>} $input */
$input = json_decode((string) stream_get_contents(STDIN), true, 64, JSON_THROW_ON_ERROR);

$kernel = $app->make(Kernel::class);
$kernel->bootstrap();
config($input['config']);

$content = $input['body'] === null ? null : json_encode($input['body'], JSON_THROW_ON_ERROR);
$request = Request::create($input['uri'], $input['method'], server: ['CONTENT_TYPE' => 'application/json', 'HTTP_ACCEPT' => 'application/json'], content: $content);
$request->headers->add($input['headers']);
$response = $kernel->handle($request);

echo json_encode(['status' => $response->getStatusCode(), 'body' => (string) $response->getContent()], JSON_THROW_ON_ERROR);
