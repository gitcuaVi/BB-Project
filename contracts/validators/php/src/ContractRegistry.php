<?php

declare(strict_types=1);

namespace LiveQuizStudio\Contracts;

use JsonException;
use Opis\JsonSchema\Validator;
use RuntimeException;

/**
 * Nạp schema từ contracts/json-schema giống tests/contract-registry.ts: schema dùng chung trong
 * shared/ được đăng ký theo $id trước, rồi mới validate message theo schema top-level.
 */
final class ContractRegistry
{
    private const SCHEMA_FILE_PATTERN = '/^(?<name>[a-z0-9-]+)\.v(?<major>\d+)\.schema\.json$/';

    private readonly Validator $validator;

    /** @var array<string, string> schema name => $id */
    private array $schemaIds = [];

    public function __construct(private readonly string $contractsRoot)
    {
        $this->validator = new Validator();
        $this->validator->setMaxErrors(1);
        $this->registerDirectory($this->contractsRoot . '/json-schema/shared');
        $this->schemaIds = $this->registerDirectory($this->contractsRoot . '/json-schema');
    }

    /** @return list<string> tên schema top-level, sắp xếp ổn định. */
    public function schemaNames(): array
    {
        $names = array_keys($this->schemaIds);
        sort($names);

        return $names;
    }

    public function isValid(string $schemaName, mixed $message): bool
    {
        $schemaId = $this->schemaIds[$schemaName] ?? throw new RuntimeException("Unknown schema {$schemaName}");

        return $this->validator->validate($message, $schemaId)->isValid();
    }

    /** @return array<string, string> schema name => $id */
    private function registerDirectory(string $directory): array
    {
        $ids = [];
        foreach (glob($directory . '/*.json') ?: [] as $path) {
            $fileName = basename($path);
            if (preg_match(self::SCHEMA_FILE_PATTERN, $fileName, $match) !== 1) {
                throw new RuntimeException("Schema file name must be <name>.v<major>.schema.json: {$fileName}");
            }
            $document = self::readJson($path);
            $schemaId = $document->{'$id'} ?? throw new RuntimeException("Schema without \$id: {$fileName}");
            $this->validator->resolver()?->registerRaw($document, $schemaId);
            $ids[$match['name']] = $schemaId;
        }

        return $ids;
    }

    public static function readJson(string $path): mixed
    {
        $contents = file_get_contents($path);
        if ($contents === false) {
            throw new RuntimeException("Cannot read {$path}");
        }
        try {
            return json_decode($contents, false, 512, JSON_THROW_ON_ERROR);
        } catch (JsonException $exception) {
            throw new RuntimeException("Cannot parse JSON file {$path}", 0, $exception);
        }
    }
}
