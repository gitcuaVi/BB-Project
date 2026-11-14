<?php

declare(strict_types=1);

namespace App\Console\Commands;

use App\Publishing\PackageSigner;
use Illuminate\Console\Command;

/**
 * Tạo khóa ký package mới. Seed chỉ in ra terminal của người vận hành để đưa vào secret manager;
 * public key + key_id đóng gói vào Studio. Lệnh không ghi file và không log.
 */
final class GeneratePackageSigningKey extends Command
{
    protected $signature = 'core:package-signing-key {key_id : key_id mới, ví dụ content-2027}';

    protected $description = 'Tạo cặp khóa Ed25519 cho chữ ký content package';

    public function handle(): int
    {
        $keyId = (string) $this->argument('key_id');
        if (preg_match('/^[a-z0-9]+(-[a-z0-9]+)*$/', $keyId) !== 1 || strlen($keyId) > 64) {
            $this->error('key_id must match ^[a-z0-9]+(-[a-z0-9]+)*$ and be at most 64 characters');

            return self::INVALID;
        }
        $seed = random_bytes(SODIUM_CRYPTO_SIGN_SEEDBYTES);
        $encodedSeed = PackageSigner::base64Url($seed);
        sodium_memzero($seed);
        $publicKey = (new PackageSigner($keyId, $encodedSeed))->publicKey();

        $this->line("CORE_PACKAGE_SIGNING_KEY_ID={$keyId}");
        $this->line("CORE_PACKAGE_SIGNING_SEED={$encodedSeed}");
        $this->line("public key (Studio trusted keys): {$publicKey}");
        $this->warn('Lưu seed vào secret manager. Không commit, không gửi qua chat/log.');

        return self::SUCCESS;
    }
}
