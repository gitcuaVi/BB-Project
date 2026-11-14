<?php

declare(strict_types=1);

namespace App\Publishing;

use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use RuntimeException;
use SodiumException;

/**
 * Ký manifest bằng Ed25519 trên JCS của manifest đã bỏ field `signature` (cloud-vocabulary
 * `package_signature`). Seed 32 byte lấy từ cấu hình (secret manager); không bao giờ log, không
 * trả ra API. Studio chỉ tin `key_id` có public key đóng gói sẵn.
 */
final class PackageSigner
{
    private const KEY_ID_PATTERN = '/^[a-z0-9]+(-[a-z0-9]+)*$/';

    public function __construct(
        private readonly ?string $keyId,
        #[\SensitiveParameter] private readonly ?string $seed,
    ) {}

    /**
     * @param  array<string, mixed>  $unsignedManifest
     * @return array{algorithm: string, key_id: string, canonicalization: string, value: string}
     */
    public function sign(array $unsignedManifest): array
    {
        [$keyId, $keyPair] = $this->keyPair();
        $message = CanonicalJson::encode($unsignedManifest);
        try {
            $signature = sodium_crypto_sign_detached($message, sodium_crypto_sign_secretkey($keyPair));
            // Tự kiểm để không bao giờ phát hành chữ ký sai (khóa cấu hình hỏng, lỗi encode).
            if (! sodium_crypto_sign_verify_detached($signature, $message, sodium_crypto_sign_publickey($keyPair))) {
                throw new RuntimeException('Package signature failed self-verification');
            }
        } finally {
            sodium_memzero($keyPair);
        }

        return ['algorithm' => 'ed25519', 'key_id' => $keyId, 'canonicalization' => 'jcs-rfc8785', 'value' => self::base64Url($signature)];
    }

    /** Public key (base64url) của khóa đang cấu hình, để đóng gói vào Studio. */
    public function publicKey(): string
    {
        [, $keyPair] = $this->keyPair();
        try {
            return self::base64Url(sodium_crypto_sign_publickey($keyPair));
        } finally {
            sodium_memzero($keyPair);
        }
    }

    /** @return array{0: string, 1: non-empty-string} key_id và keypair sodium */
    private function keyPair(): array
    {
        $seed = $this->seed === null ? false : base64_decode(strtr($this->seed, '-_', '+/'), true);
        if ($this->keyId === null || preg_match(self::KEY_ID_PATTERN, $this->keyId) !== 1 || strlen($this->keyId) > 64 || $seed === false || strlen($seed) !== SODIUM_CRYPTO_SIGN_SEEDBYTES) {
            throw new CloudApiException(CloudErrorCode::ServiceUnavailable, 'package signing is not configured');
        }
        try {
            return [$this->keyId, sodium_crypto_sign_seed_keypair($seed)];
        } catch (SodiumException $exception) {
            throw new RuntimeException('Cannot derive the package signing key', previous: $exception);
        } finally {
            sodium_memzero($seed);
        }
    }

    public static function base64Url(string $bytes): string
    {
        return rtrim(strtr(base64_encode($bytes), '+/', '-_'), '=');
    }
}
