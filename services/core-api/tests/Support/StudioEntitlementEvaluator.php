<?php

declare(strict_types=1);

namespace Tests\Support;

use App\Contracts\ContractValidator;
use App\Entitlements\CapabilityMatrix;
use App\Entitlements\Plan;
use App\Publishing\CanonicalJson;
use DateTimeImmutable;

/**
 * Bản PHP của quy tắc Studio dùng entitlement snapshot (contracts/tests/entitlement-rules.ts), cùng
 * thứ tự: schema → khóa → chữ ký → device → issued_at → valid_until → grant còn hạn. Chỉ dùng trong
 * test; được đối chiếu với scenario fixtures trước khi dùng để kiểm snapshot do Cloud phát.
 */
final class StudioEntitlementEvaluator
{
    private const CLOCK_SKEW_SECONDS = 300;

    /** @param  array<string, string>  $trustedPublicKeys */
    public function __construct(
        private readonly ContractValidator $contracts,
        private readonly array $trustedPublicKeys,
        private readonly string $deviceId,
    ) {}

    /** @return array{source: string, reason?: string, plan: string, capabilities: array<string, mixed>, grants: list<array<string, mixed>>} */
    public function evaluate(?string $snapshotText, DateTimeImmutable $now): array
    {
        if ($snapshotText === null) {
            return self::fallback('no_snapshot');
        }
        $parsed = ContractValidator::decode($snapshotText);
        if ($parsed === null || ! $this->contracts->isValid('entitlement-snapshot', $parsed)) {
            return self::fallback('snapshot_invalid');
        }
        $snapshot = json_decode($snapshotText, true, 64, JSON_THROW_ON_ERROR);
        $publicKey = $this->trustedPublicKeys[$snapshot['signature']['key_id']] ?? null;
        if ($publicKey === null) {
            return self::fallback('signature_key_unknown');
        }
        if (! self::isSignatureValid($snapshot, $publicKey)) {
            return self::fallback('signature_invalid');
        }
        if ($snapshot['device_id'] !== $this->deviceId) {
            return self::fallback('device_mismatch');
        }
        if ($now->getTimestamp() < (new DateTimeImmutable($snapshot['issued_at']))->getTimestamp() - self::CLOCK_SKEW_SECONDS) {
            return self::fallback('snapshot_from_future');
        }
        if ($now >= new DateTimeImmutable($snapshot['valid_until'])) {
            return self::fallback('snapshot_expired', $snapshot['fallback_capabilities']);
        }
        $grants = array_values(array_filter($snapshot['grants'], fn (array $grant) => ! isset($grant['expires_at']) || $now < new DateTimeImmutable($grant['expires_at'])));

        return ['source' => 'snapshot', 'plan' => $snapshot['plan'], 'capabilities' => $snapshot['capabilities'], 'grants' => $grants];
    }

    /** @param  array{capabilities: array<string, mixed>, grants: list<array<string, mixed>>}  $decision */
    public static function canUsePremiumPack(array $decision, string $gamePackId): bool
    {
        if ($decision['capabilities']['all_premium_packs'] === true) {
            return true;
        }
        foreach ($decision['grants'] as $grant) {
            if ($grant['kind'] === 'game_pack' && $grant['item_id'] === $gamePackId) {
                return true;
            }
        }

        return false;
    }

    /**
     * @param  array<string, mixed>|null  $capabilities
     * @return array{source: string, reason: string, plan: string, capabilities: array<string, mixed>, grants: list<array<string, mixed>>}
     */
    private static function fallback(string $reason, ?array $capabilities = null): array
    {
        return ['source' => 'fallback', 'reason' => $reason, 'plan' => 'free', 'capabilities' => $capabilities ?? CapabilityMatrix::for(Plan::Free), 'grants' => []];
    }

    /** @param  array<string, mixed>  $snapshot */
    private static function isSignatureValid(array $snapshot, string $publicKey): bool
    {
        $signature = base64_decode(strtr($snapshot['signature']['value'], '-_', '+/'), true);
        $key = base64_decode(strtr($publicKey, '-_', '+/'), true);
        unset($snapshot['signature']);
        if ($signature === false || $key === false || strlen($signature) !== SODIUM_CRYPTO_SIGN_BYTES || strlen($key) !== SODIUM_CRYPTO_SIGN_PUBLICKEYBYTES) {
            return false;
        }

        return sodium_crypto_sign_verify_detached($signature, CanonicalJson::encode($snapshot), $key);
    }
}
