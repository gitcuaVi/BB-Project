<?php

declare(strict_types=1);

namespace App\Identity;

use DateTimeImmutable;

/** Token plaintext chỉ tồn tại trong response vừa phát; DB chỉ giữ hash. */
final readonly class IssuedTokens
{
    /** @param  list<string>  $scopes */
    public function __construct(
        public string $accessToken,
        public int $accessExpiresInSeconds,
        public string $refreshToken,
        public DateTimeImmutable $refreshExpiresAt,
        public array $scopes,
    ) {}
}
