<?php

declare(strict_types=1);

namespace Tests\Feature;

use Tests\TestCase;

/**
 * Tiêu chí module 12 "API theo OpenAPI contract": mọi operation trong cloud-core.v1 và
 * cloud-admin.v1 có route Laravel tương ứng, và không có route /v1 nào ngoài contract.
 */
final class OpenApiRouteCoverageTest extends TestCase
{
    /** @return list<string> "METHOD /path/{}" của contract */
    private static function contractOperations(): array
    {
        $operations = [];
        foreach (['cloud-core.v1', 'cloud-admin.v1'] as $name) {
            $path = config('core.contracts_path')."/openapi/{$name}.openapi.json";
            $document = json_decode((string) file_get_contents($path), true, 512, JSON_THROW_ON_ERROR);
            foreach ($document['paths'] as $uri => $methods) {
                foreach (array_keys($methods) as $method) {
                    if (in_array($method, ['get', 'post', 'put', 'patch', 'delete'], true)) {
                        $operations[] = strtoupper($method).' '.self::normalize($uri);
                    }
                }
            }
        }
        sort($operations);

        return array_values(array_unique($operations));
    }

    /** @return list<string> */
    private function routeOperations(): array
    {
        $operations = [];
        foreach ($this->app['router']->getRoutes()->getRoutes() as $route) {
            if (! str_starts_with($route->uri(), 'v1/') || str_starts_with($route->uri(), 'v1/_test')) {
                continue;
            }
            foreach (array_diff($route->methods(), ['HEAD']) as $method) {
                $operations[] = $method.' '.self::normalize('/'.$route->uri());
            }
        }
        sort($operations);

        return array_values(array_unique($operations));
    }

    private static function normalize(string $uri): string
    {
        return (string) preg_replace('/\{[^}]+\}/', '{}', $uri);
    }

    public function test_every_contract_operation_has_a_route_and_no_route_is_outside_the_contract(): void
    {
        $contract = self::contractOperations();
        $routes = $this->routeOperations();
        $this->assertSame([], array_values(array_diff($contract, $routes)), 'operations without a route');
        $this->assertSame([], array_values(array_diff($routes, $contract)), 'routes outside the contract');
    }
}
