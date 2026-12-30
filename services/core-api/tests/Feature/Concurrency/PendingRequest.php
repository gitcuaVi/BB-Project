<?php

declare(strict_types=1);

namespace Tests\Feature\Concurrency;

use RuntimeException;
use Symfony\Component\Process\Process;

/** Một request đang chạy trong tiến trình khác. */
final class PendingRequest
{
    public function __construct(private readonly Process $process) {}

    public function hasFinished(): bool
    {
        return ! $this->process->isRunning();
    }

    public function stop(): void
    {
        $this->process->stop(0);
    }

    /** @return array{status: int, body: array<string, mixed>} */
    public function wait(): array
    {
        $this->process->wait();
        $output = json_decode($this->process->getOutput(), true);
        if (! is_array($output) || ! is_int($output['status'] ?? null)) {
            throw new RuntimeException('Request process failed: '.$this->process->getOutput().$this->process->getErrorOutput());
        }
        $body = json_decode((string) $output['body'], true);

        return ['status' => $output['status'], 'body' => is_array($body) ? $body : []];
    }
}
