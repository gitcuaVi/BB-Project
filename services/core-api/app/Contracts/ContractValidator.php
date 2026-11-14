<?php

declare(strict_types=1);

namespace App\Contracts;

use JsonException;
use Opis\JsonSchema\Validator;
use RuntimeException;

/**
 * Validate dữ liệu bằng chính schema trong contracts/json-schema (nguồn thật), giống validator
 * TypeScript và contracts/validators/php. Dùng cho request body và trong test cho response.
 */
final class ContractValidator
{
    private readonly Validator $validator;

    /** @var array<string, string> tên contract → của schema */
    private array $ids = [];

    public function __construct(private readonly string $contractsPath)
    {
        $this->validator = new Validator;
        $this->validator->setMaxErrors(1);
        $this->register($this->contractsPath.'/json-schema/shared');
        $this->ids = $this->register($this->contractsPath.'/json-schema');
    }

    /** @param  mixed  $data  dữ liệu đã decode thành object (stdClass), như JSON gốc */
    public function isValid(string $contract, mixed $data): bool
    {
        return $this->errorFor($contract, $data) === null;
    }

    /** Mô tả lỗi đầu tiên, hoặc null nếu hợp lệ. */
    public function errorFor(string $contract, mixed $data): ?string
    {
        $id = $this->ids[$contract] ?? throw new RuntimeException("Unknown contract {$contract}");
        $result = $this->validator->validate($data, $id);
        if ($result->isValid()) {
            return null;
        }
        $error = $result->error();

        return $error === null ? 'invalid' : implode('/', $error->data()->fullPath()).' '.$error->keyword();
    }

    /** JSON (chuỗi) → object để validate đúng ngữ nghĩa object/array của JSON. */
    public static function decode(string $json): mixed
    {
        try {
            return json_decode($json, false, 64, JSON_THROW_ON_ERROR);
        } catch (JsonException) {
            return null;
        }
    }

    /** @return array<string, string> */
    private function register(string $directory): array
    {
        $ids = [];
        foreach (glob($directory.'/*.schema.json') ?: [] as $path) {
            if (preg_match('/^(?<name>[a-z0-9-]+)\.v\d+\.schema\.json$/', basename($path), $match) !== 1) {
                throw new RuntimeException('Unexpected schema file name '.basename($path));
            }
            $contents = file_get_contents($path);
            if ($contents === false) {
                throw new RuntimeException("Cannot read schema {$path}");
            }
            $document = json_decode($contents, false, 512, JSON_THROW_ON_ERROR);
            $this->validator->resolver()?->registerRaw($document, $document->{'$id'});
            $ids[$match['name']] = $document->{'$id'};
        }
        if ($ids === []) {
            throw new RuntimeException("No contract schemas found in {$directory}");
        }

        return $ids;
    }
}
