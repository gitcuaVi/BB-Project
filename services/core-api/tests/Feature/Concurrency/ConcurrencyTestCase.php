<?php

declare(strict_types=1);

namespace Tests\Feature\Concurrency;

use Illuminate\Database\Connection;
use Illuminate\Foundation\Testing\RefreshDatabaseState;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Storage;
use Symfony\Component\Process\Process;
use Tests\Feature\Summaries\SessionSummaryTestCase;

/**
 * Nhiều request đồng thời trên PostgreSQL, mỗi request một tiến trình và một kết nối thật.
 *
 * Thứ tự không dựa vào may rủi: test giữ khóa bằng kết nối `holder`, chờ PostgreSQL báo mọi request
 * đang đợi khóa rồi mới thả. SQLite bỏ qua FOR UPDATE nên bộ test này chỉ chạy trên PostgreSQL.
 */
abstract class ConcurrencyTestCase extends SessionSummaryTestCase
{
    private const BLOCK_TIMEOUT_SECONDS = 20;

    /** @var list<PendingRequest> */
    private array $pending = [];

    protected function setUp(): void
    {
        if (getenv('DB_CONNECTION') !== 'pgsql') {
            $this->markTestSkipped('Needs PostgreSQL: SQLite ignores FOR UPDATE.');
        }
        // Tiến trình khác chỉ thấy dữ liệu đã commit, nên mỗi test dựng lại schema thay vì rollback.
        RefreshDatabaseState::$migrated = false;
        parent::setUp();
        config(['database.connections.holder' => config('database.connections.pgsql')]);
    }

    protected function tearDown(): void
    {
        foreach ($this->pending as $request) {
            $request->stop();
        }
        RefreshDatabaseState::$migrated = false;
        parent::tearDown();
    }

    /** Dữ liệu phải được commit để tiến trình khác thấy. */
    public function beginDatabaseTransaction(): void {}

    protected function holder(): Connection
    {
        return DB::connection('holder');
    }

    /** @param  array<string, mixed>|null  $body */
    protected function start(string $method, string $uri, ?string $token = null, ?array $body = null): PendingRequest
    {
        $process = new Process([PHP_BINARY, '-d', 'display_startup_errors=0', __DIR__.'/handle-request.php'], base_path(), timeout: 60);
        $process->setInput(json_encode([
            'method' => $method,
            'uri' => $uri,
            'headers' => ['Studio-Version' => '1.2.0', ...($token === null ? [] : ['Authorization' => "Bearer {$token}"])],
            'body' => $body === null ? null : ['schema_version' => 1, ...$body],
            'config' => [
                'core.packages.signing_key_id' => config('core.packages.signing_key_id'),
                'core.packages.signing_seed' => config('core.packages.signing_seed'),
                'filesystems.disks.local.root' => Storage::disk('local')->path(''),
            ],
        ], JSON_THROW_ON_ERROR));
        $process->start();

        return $this->pending[] = new PendingRequest($process);
    }

    /** Chờ tới khi đúng $count kết nối đang đợi khóa. */
    protected function waitUntilBlocked(int $count): void
    {
        $deadline = microtime(true) + self::BLOCK_TIMEOUT_SECONDS;
        do {
            $blocked = (int) DB::scalar("select count(*) from pg_stat_activity where datname = current_database() and wait_event_type = 'Lock'");
            if ($blocked === $count) {
                return;
            }
            usleep(20_000);
        } while (microtime(true) < $deadline);
        $finished = array_map(fn (PendingRequest $request) => $request->hasFinished() ? $request->wait() : 'running', $this->pending);
        $this->fail("Expected {$count} blocked requests, found {$blocked}: ".json_encode($finished));
    }

    /**
     * @param  list<PendingRequest>  $requests
     * @return list<int> status đã sắp xếp
     */
    protected static function statuses(array $requests): array
    {
        $statuses = array_map(fn (PendingRequest $request) => $request->wait()['status'], $requests);
        sort($statuses);

        return $statuses;
    }
}
