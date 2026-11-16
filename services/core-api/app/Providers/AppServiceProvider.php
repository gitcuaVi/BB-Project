<?php

declare(strict_types=1);

namespace App\Providers;

use App\Catalog\PreviewBuilder;
use App\Contracts\ContractValidator;
use App\Entitlements\Billing\BillingProvider;
use App\Entitlements\Billing\ManualBillingProvider;
use App\Entitlements\EntitlementResolver;
use App\Entitlements\SnapshotIssuer;
use App\Publishing\PackageBlobStore;
use App\Publishing\PackageBuilder;
use App\Publishing\PackageSigner;
use App\Publishing\Publisher;
use App\Summaries\SessionReport;
use App\Sync\ChangeFeed;
use Illuminate\Cache\RateLimiting\Limit;
use Illuminate\Contracts\Foundation\Application;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\RateLimiter;
use Illuminate\Support\Facades\Storage;
use Illuminate\Support\ServiceProvider;
use InvalidArgumentException;

class AppServiceProvider extends ServiceProvider
{
    public function register(): void
    {
        $this->app->singleton(ContractValidator::class, fn () => new ContractValidator((string) config('core.contracts_path')));
        // Khóa ký đọc từ config mỗi lần resolve; không giữ singleton chứa secret lâu hơn cần thiết.
        $this->app->bind(PackageSigner::class, fn () => new PackageSigner(self::optionalString('core.packages.signing_key_id'), self::optionalString('core.packages.signing_seed')));
        $this->app->bind(PackageBlobStore::class, fn () => new PackageBlobStore(Storage::disk((string) config('core.packages.disk'))));
        $this->app->bind(Publisher::class, fn (Application $app) => new Publisher(
            $app->make(PreviewBuilder::class),
            $app->make(PackageBuilder::class),
            $app->make(PackageBlobStore::class),
            $app->make(ChangeFeed::class),
            (string) config('core.packages.minimum_studio_version'),
        ));
        $this->app->bind(SessionReport::class, fn () => new SessionReport((int) config('core.summaries.retention_days')));
        $this->app->bind(BillingProvider::class, fn () => match (config('core.entitlements.billing_provider')) {
            'manual' => new ManualBillingProvider,
            default => throw new InvalidArgumentException('Unknown core.entitlements.billing_provider'),
        });
        $this->app->bind(SnapshotIssuer::class, fn (Application $app) => new SnapshotIssuer(
            $app->make(EntitlementResolver::class),
            $app->make(PackageSigner::class),
            (int) config('core.entitlements.snapshot_grace_hours'),
        ));
    }

    public function boot(): void
    {
        $limits = config('core.rate_limits');
        // Login khóa theo email + IP để brute force một tài khoản không làm khóa người khác.
        RateLimiter::for('core-login', function (Request $request) use ($limits) {
            $email = mb_strtolower(trim((string) (json_decode($request->getContent(), true)['email'] ?? '')));

            return Limit::perMinute((int) $limits['login'])->by(hash('sha256', $email.'|'.$request->ip()));
        });
        RateLimiter::for('core-device-activation', fn (Request $request) => Limit::perMinute((int) $limits['device_activation'])->by((string) $request->ip()));
        RateLimiter::for('core-token-refresh', fn (Request $request) => Limit::perMinute((int) $limits['token_refresh'])->by((string) $request->ip()));
        RateLimiter::for('core-activation-code', fn (Request $request) => Limit::perMinute((int) $limits['activation_code'])->by((string) $request->ip()));
    }

    private static function optionalString(string $key): ?string
    {
        $value = config($key);

        return is_string($value) && $value !== '' ? $value : null;
    }
}
