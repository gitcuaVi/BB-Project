<?php

declare(strict_types=1);

/**
 * Validate mọi fixture trong contracts/fixtures/<schema>/{valid,invalid} bằng PHP và so với
 * `expected_valid`. Exit code 1 nếu bất kỳ fixture nào cho kết quả khác TypeScript.
 *
 *   composer install && composer check
 */

use LiveQuizStudio\Contracts\ContractRegistry;

require __DIR__ . '/../vendor/autoload.php';

$contractsRoot = dirname(__DIR__, 3);
$registry = new ContractRegistry($contractsRoot);

$checked = 0;
$mismatches = [];
foreach ($registry->schemaNames() as $schemaName) {
    foreach (['valid', 'invalid'] as $folder) {
        $paths = glob("{$contractsRoot}/fixtures/{$schemaName}/{$folder}/*.json") ?: [];
        if ($paths === []) {
            $mismatches[] = "{$schemaName}/{$folder}: no fixtures";
            continue;
        }
        foreach ($paths as $path) {
            $fixture = ContractRegistry::readJson($path);
            $expected = $fixture->expected_valid ?? null;
            if ($expected !== ($folder === 'valid')) {
                $mismatches[] = "{$schemaName}/{$folder}/" . basename($path) . ': expected_valid does not match folder';
                continue;
            }
            $actual = $registry->isValid($schemaName, $fixture->message);
            $checked++;
            if ($actual !== $expected) {
                $mismatches[] = sprintf('%s/%s/%s: PHP says %s', $schemaName, $folder, basename($path), $actual ? 'valid' : 'invalid');
            }
        }
    }
}

if ($mismatches !== []) {
    fwrite(STDERR, "PHP validator disagrees with fixtures:\n  " . implode("\n  ", $mismatches) . "\n");
    exit(1);
}

fwrite(STDOUT, "PHP validator: {$checked} fixtures across " . count($registry->schemaNames()) . " schemas agree with expected_valid.\n");
