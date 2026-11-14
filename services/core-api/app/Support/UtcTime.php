<?php

declare(strict_types=1);

namespace App\Support;

use DateTimeInterface;
use DateTimeZone;

/** Định dạng `utc_timestamp` của contract: ISO-8601 UTC, mili-giây, hậu tố Z. */
final class UtcTime
{
    public static function format(DateTimeInterface $time): string
    {
        return \DateTimeImmutable::createFromInterface($time)->setTimezone(new DateTimeZone('UTC'))->format('Y-m-d\TH:i:s.v\Z');
    }
}
