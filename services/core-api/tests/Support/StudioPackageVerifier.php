<?php

declare(strict_types=1);

namespace Tests\Support;

use App\Contracts\ContractValidator;
use App\Publishing\CanonicalJson;
use App\Publishing\SemanticVersion;

/**
 * Bản PHP của quy tắc xác minh package phía Studio (contracts/tests/package-verification-rules.ts),
 * cùng thứ tự kiểm tra: checksum manifest → schema → chữ ký → identity → Studio version → nhất
 * quán manifest → từng file → nội dung. Chỉ dùng trong test để chứng minh package do Cloud phát
 * hành được Studio chấp nhận và mọi chỉnh sửa bị phát hiện; được kiểm lại bằng scenario fixtures.
 */
final class StudioPackageVerifier
{
    /** @param  array<string, string>  $trustedPublicKeys  key_id → public key base64url */
    public function __construct(
        private readonly ContractValidator $contracts,
        private readonly array $trustedPublicKeys,
        private readonly string $studioVersion,
    ) {}

    /**
     * @param  array<string, mixed>  $change  catalog change package_published (sync-changes)
     * @param  array<string, string>  $files  path → byte đã tải
     * @return string 'activate' hoặc reason của reject
     */
    public function verify(array $change, string $manifestBytes, array $files): string
    {
        if (strlen($manifestBytes) !== $change['manifest_size_bytes']) {
            return 'manifest_size_mismatch';
        }
        if (hash('sha256', $manifestBytes) !== $change['manifest_sha256']) {
            return 'manifest_checksum_mismatch';
        }
        $parsed = ContractValidator::decode($manifestBytes);
        if ($parsed === null || ! $this->contracts->isValid('content-package-manifest', $parsed)) {
            return 'manifest_invalid';
        }
        $manifest = json_decode($manifestBytes, true, 64, JSON_THROW_ON_ERROR);

        $publicKey = $this->trustedPublicKeys[$manifest['signature']['key_id']] ?? null;
        if ($publicKey === null) {
            return 'signature_key_unknown';
        }
        if (! self::isSignatureValid($manifest, $publicKey)) {
            return 'signature_invalid';
        }
        foreach (['package_id', 'game_pack_id', 'game_pack_version', 'minimum_studio_version'] as $field) {
            if ($manifest[$field] !== $change[$field]) {
                return 'package_identity_mismatch';
            }
        }
        if (SemanticVersion::parse($this->studioVersion)->compare(SemanticVersion::parse($manifest['minimum_studio_version'])) < 0) {
            return 'studio_version_too_old';
        }
        if (! self::isManifestConsistent($manifest)) {
            return 'manifest_invalid';
        }
        foreach ($manifest['files'] as $file) {
            $bytes = $files[$file['path']] ?? null;
            if ($bytes === null) {
                return 'file_missing';
            }
            if (strlen($bytes) !== $file['size_bytes']) {
                return 'file_size_mismatch';
            }
            if (hash('sha256', $bytes) !== $file['sha256']) {
                return 'file_checksum_mismatch';
            }
        }

        return $this->isContentConsistent($manifest, $files) ? 'activate' : 'content_invalid';
    }

    /** @param  array<string, mixed>  $manifest */
    private static function isSignatureValid(array $manifest, string $publicKey): bool
    {
        $signature = base64_decode(strtr($manifest['signature']['value'], '-_', '+/'), true);
        $key = base64_decode(strtr($publicKey, '-_', '+/'), true);
        unset($manifest['signature']);
        if ($signature === false || $key === false || strlen($signature) !== SODIUM_CRYPTO_SIGN_BYTES || strlen($key) !== SODIUM_CRYPTO_SIGN_PUBLICKEYBYTES) {
            return false;
        }

        return sodium_crypto_sign_verify_detached($signature, CanonicalJson::encode($manifest), $key);
    }

    /** @param  array<string, mixed>  $manifest */
    private static function isManifestConsistent(array $manifest): bool
    {
        $paths = array_column($manifest['files'], 'path');
        $assetIds = array_column($manifest['files'], 'asset_id');

        return count(array_unique($paths)) === count($paths)
            && count(array_unique($assetIds)) === count($assetIds)
            && array_sum(array_column($manifest['files'], 'size_bytes')) === $manifest['total_size_bytes'];
    }

    /**
     * @param  array<string, mixed>  $manifest
     * @param  array<string, string>  $files
     */
    private function isContentConsistent(array $manifest, array $files): bool
    {
        $questionsFile = array_values(array_filter($manifest['files'], fn (array $file) => $file['role'] === 'questions'))[0];
        $decoded = ContractValidator::decode($files[$questionsFile['path']]);
        if ($decoded === null || ! $this->contracts->isValid('game-pack-content', $decoded)) {
            return false;
        }
        $content = json_decode($files[$questionsFile['path']], true, 64, JSON_THROW_ON_ERROR);
        $imageIds = array_column(array_filter($manifest['files'], fn (array $file) => $file['role'] === 'image'), 'asset_id');
        foreach ($content['questions'] as $question) {
            if (isset($question['image_asset_id']) && ! in_array($question['image_asset_id'], $imageIds, true)) {
                return false;
            }
        }

        return $content['game_pack_id'] === $manifest['game_pack_id']
            && $content['game_pack_version'] === $manifest['game_pack_version']
            && count($content['questions']) === $manifest['question_count'];
    }
}
