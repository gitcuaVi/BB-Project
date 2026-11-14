<?php

declare(strict_types=1);

namespace Tests\Feature\Identity;

use App\Contracts\ContractValidator;
use App\Identity\Role;
use App\Models\User;
use Database\Factories\UserFactory;
use Illuminate\Foundation\Testing\RefreshDatabase;
use Illuminate\Testing\TestResponse;
use Symfony\Component\HttpFoundation\Response as HttpResponse;
use Tests\TestCase;

/** Helper chung: mọi response đều được kiểm bằng schema của contract. */
abstract class IdentityTestCase extends TestCase
{
    use RefreshDatabase;

    /** @param  TestResponse<HttpResponse>  $response */
    protected function assertContract(TestResponse $response, string $contract): void
    {
        $validator = $this->app->make(ContractValidator::class);
        $data = ContractValidator::decode((string) $response->getContent());
        $error = $validator->errorFor($contract, $data);
        $this->assertNull($error, "Response does not match {$contract}: {$error}\n".$response->getContent());
    }

    /** @param  TestResponse<HttpResponse>  $response */
    protected function assertCloudError(TestResponse $response, int $status, string $code): void
    {
        $response->assertStatus($status);
        $this->assertContract($response, 'cloud-api-error');
        $this->assertSame($code, $response->json('error.code'));
    }

    protected function user(Role $role = Role::Streamer): User
    {
        return User::factory()->role($role)->create();
    }

    protected function loginAs(User $user): string
    {
        $response = $this->postJson('/v1/auth/login', ['schema_version' => 1, 'email' => $user->email, 'password' => UserFactory::PASSWORD]);
        $response->assertOk();

        return (string) $response->json('access_token');
    }

    protected function activationCodeFor(User $user): string
    {
        $response = $this->withToken($this->loginAs($user))->postJson('/v1/me/activation-codes');
        $response->assertCreated();
        $this->assertContract($response, 'activation-code-response');

        return (string) $response->json('activation_code');
    }

    /** @return array<string, mixed> */
    protected function activateDevice(string $code, string $studioVersion = '1.2.0'): array
    {
        $response = $this->postJson('/v1/devices/activate', [
            'schema_version' => 1,
            'activation_code' => $code,
            'device_name' => 'Máy live phòng khách',
            'studio_version' => $studioVersion,
            'os_platform' => 'windows',
        ]);
        $response->assertCreated();
        $this->assertContract($response, 'device-token-response');

        return $response->json();
    }

    /** Route giả lập endpoint sync (12.04) để kiểm tra middleware device. */
    protected function registerProtectedSyncRoute(): void
    {
        $this->app['router']->middleware('auth.bearer:device,studio.sync.read')->get('/v1/_test/sync', fn () => response()->json(['ok' => true]));
    }
}
