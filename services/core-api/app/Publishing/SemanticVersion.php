<?php

declare(strict_types=1);

namespace App\Publishing;

use InvalidArgumentException;

/** `semantic_version` của contract: MAJOR.MINOR.PATCH, không pre-release, không số 0 đứng đầu. */
final readonly class SemanticVersion
{
    private const PATTERN = '/^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/';

    public function __construct(public int $major, public int $minor, public int $patch) {}

    public static function parse(string $version): self
    {
        if (preg_match(self::PATTERN, $version, $parts) !== 1) {
            throw new InvalidArgumentException("Not a semantic version: {$version}");
        }

        return new self((int) $parts[1], (int) $parts[2], (int) $parts[3]);
    }

    public static function isValid(string $version): bool
    {
        return preg_match(self::PATTERN, $version) === 1;
    }

    public static function initial(): self
    {
        return new self(1, 0, 0);
    }

    public function bump(VersionBump $bump): self
    {
        return match ($bump) {
            VersionBump::Initial => self::initial(),
            VersionBump::Major => new self($this->major + 1, 0, 0),
            VersionBump::Minor => new self($this->major, $this->minor + 1, 0),
            VersionBump::Patch => new self($this->major, $this->minor, $this->patch + 1),
        };
    }

    public function compare(self $other): int
    {
        return [$this->major, $this->minor, $this->patch] <=> [$other->major, $other->minor, $other->patch];
    }

    public function __toString(): string
    {
        return "{$this->major}.{$this->minor}.{$this->patch}";
    }
}
