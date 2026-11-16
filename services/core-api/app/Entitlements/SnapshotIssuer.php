<?php

declare(strict_types=1);

namespace App\Entitlements;

use App\Models\Device;
use App\Models\User;
use App\Publishing\PackageSigner;
use App\Support\UtcTime;
use Carbon\CarbonImmutable;
use Illuminate\Support\Str;

/**
 * Phát entitlement-snapshot.v1 đã ký cho một device. valid_until = min(issued_at + grace,
 * plan_expires_at) để offline không kéo dài plan quá hạn. Grant hết hạn trước valid_until vẫn nằm
 * trong snapshot kèm expires_at; Studio tự lọc theo đồng hồ.
 */
final class SnapshotIssuer
{
    public function __construct(
        private readonly EntitlementResolver $resolver,
        private readonly PackageSigner $signer,
        private readonly int $graceHours,
    ) {}

    /** @return array<string, mixed> */
    public function issue(Device $device, User $owner): array
    {
        $now = CarbonImmutable::now('UTC');
        $entitlements = $this->resolver->resolve($owner, $now);
        $validUntil = $now->addHours($this->graceHours);
        if ($entitlements->planExpiresAt !== null && $entitlements->planExpiresAt < $validUntil) {
            $validUntil = $entitlements->planExpiresAt;
        }

        $unsigned = array_filter([
            'schema_version' => 1,
            'snapshot_id' => strtolower((string) Str::ulid()),
            'account_id' => $owner->id,
            'device_id' => $device->id,
            'plan' => $entitlements->plan->value,
            'plan_expires_at' => $entitlements->planExpiresAt === null ? null : UtcTime::format($entitlements->planExpiresAt),
            'capabilities' => $entitlements->capabilities(),
            'fallback_capabilities' => CapabilityMatrix::for(Plan::Free),
            'grants' => $entitlements->grantsForContract(),
            'issued_at' => UtcTime::format($now),
            'valid_until' => UtcTime::format($validUntil),
        ], fn (mixed $value) => $value !== null);

        return [...$unsigned, 'signature' => $this->signer->sign($unsigned)];
    }
}
