<?php

declare(strict_types=1);

namespace Tests\Unit;

use App\Http\Errors\CloudErrorCode;
use PHPUnit\Framework\TestCase;

/** Mọi code PHP dùng phải có trong contract cloud-api-error với đúng category và HTTP status. */
final class CloudErrorCodeTest extends TestCase
{
    private const STATUSES_BY_CATEGORY = [
        'validation' => [400, 422],
        'unauthorized' => [401, 403],
        'not_found' => [404],
        'conflict' => [409, 410, 416],
        'unavailable' => [429, 503],
        'timeout' => [504],
        'internal' => [500],
    ];

    /** @return array<string, string> code => category theo schema */
    private static function contractCategories(): array
    {
        $path = dirname(__DIR__, 4).'/contracts/json-schema/cloud-api-error.v1.schema.json';
        $schema = json_decode((string) file_get_contents($path), true, 512, JSON_THROW_ON_ERROR);
        $categories = [];
        foreach ($schema['$defs']['cloud_error']['oneOf'] as $branch) {
            foreach ($branch['properties']['code']['enum'] as $code) {
                $categories[$code] = $branch['properties']['category']['const'];
            }
        }

        return $categories;
    }

    public function test_every_code_matches_the_contract_category_and_status(): void
    {
        $contract = self::contractCategories();
        foreach (CloudErrorCode::cases() as $code) {
            $this->assertArrayHasKey($code->value, $contract, "{$code->value} is not in cloud-api-error");
            $this->assertSame($contract[$code->value], $code->category(), $code->value);
            $this->assertContains($code->httpStatus(), self::STATUSES_BY_CATEGORY[$code->category()], $code->value);
        }
    }
}
