<?php

declare(strict_types=1);

namespace Tests\Feature\Publishing;

use App\Contracts\ContractValidator;
use App\Publishing\CanonicalJson;
use Tests\Support\StudioPackageVerifier;

/**
 * Nghiệm thu "Studio phát hiện package bị sửa": package do Cloud phát hành được activate, mọi
 * chỉnh sửa byte/manifest/chữ ký đều bị reject. Bộ kiểm PHP được đối chiếu trước với scenario
 * fixtures chung để chắc nó đúng quy tắc của Studio.
 */
final class PackageVerificationTest extends PublishingTestCase
{
    public function test_php_verifier_and_jcs_agree_with_every_shared_scenario(): void
    {
        $paths = glob(config('core.contracts_path').'/fixtures/scenarios/package-verification/*.json') ?: [];
        $this->assertGreaterThanOrEqual(11, count($paths));
        foreach ($paths as $path) {
            $scenario = json_decode((string) file_get_contents($path), true, 64, JSON_THROW_ON_ERROR);
            $files = [];
            foreach ($scenario['files'] as $file) {
                $files[$file['path']] = (string) base64_decode($file['content_base64'], true);
            }
            $verifier = new StudioPackageVerifier($this->app->make(ContractValidator::class), $scenario['trusted_public_keys'], $scenario['studio_version']);
            $expected = $scenario['expected_decision'] === 'activate' ? 'activate' : $scenario['expected_reason'];
            $this->assertSame($expected, $verifier->verify($scenario['published_change'], $scenario['manifest_text'], $files), basename($path));
        }
    }

    public function test_tampered_file_is_rejected(): void
    {
        $download = $this->download($this->publishNew($this->publishablePack())['package_id']);
        $files = $download['files'];
        $files['questions.json'] = str_replace('LIGHTER', 'LIGHTEX', $files['questions.json']);
        $this->assertSame('file_checksum_mismatch', $this->studio()->verify($download['change'], $download['manifest'], $files));

        $files = $download['files'];
        $files['questions.json'] = substr($files['questions.json'], 0, -1);
        $this->assertSame('file_size_mismatch', $this->studio()->verify($download['change'], $download['manifest'], $files));
    }

    public function test_modified_manifest_is_rejected_even_with_a_matching_checksum(): void
    {
        $download = $this->download($this->publishNew($this->publishablePack())['package_id']);
        $manifest = json_decode($download['manifest'], true);
        // Cùng độ dài byte để chỉ checksum (không phải size) phát hiện.
        $manifest['title'] = str_replace('nhà', 'nhá', $manifest['title']);
        $forged = CanonicalJson::encode($manifest);
        $this->assertSame('manifest_checksum_mismatch', $this->studio()->verify($download['change'], $forged, $download['files']));

        // Kẻ tấn công kiểm soát cả sync change: chữ ký vẫn chặn.
        $change = [...$download['change'], 'manifest_sha256' => hash('sha256', $forged), 'manifest_size_bytes' => strlen($forged)];
        $this->assertSame('signature_invalid', $this->studio()->verify($change, $forged, $download['files']));
    }

    public function test_package_signed_by_an_untrusted_key_is_rejected(): void
    {
        $download = $this->download($this->publishNew($this->publishablePack())['package_id']);
        $otherKey = new StudioPackageVerifier($this->app->make(ContractValidator::class), ['another-key' => str_repeat('A', 43)], '1.2.0');
        $this->assertSame('signature_key_unknown', $otherKey->verify($download['change'], $download['manifest'], $download['files']));
    }
}
