<?php

declare(strict_types=1);

namespace App\Providers;

use App\Contracts\ContractValidator;
use Illuminate\Cache\RateLimiting\Limit;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\RateLimiter;
use Illuminate\Support\ServiceProvider;

class AppServiceProvider extends ServiceProvider
{
    public function register(): void
    {
        $this->app->singleton(ContractValidator::class, fn () => new ContractValidator((string) config('core.contracts_path')));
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
}
