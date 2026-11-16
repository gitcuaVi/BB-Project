<?php

declare(strict_types=1);

namespace App\Http\Controllers\Api\V1;

use App\Contracts\ContractValidator;
use App\Entitlements\EntitlementAdministration;
use App\Entitlements\EntitlementAuditContext;
use App\Entitlements\EntitlementResolver;
use App\Entitlements\GrantKind;
use App\Entitlements\GrantTerms;
use App\Entitlements\Plan;
use App\Http\Controllers\Api\ContractRequests;
use App\Http\Controllers\Controller;
use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Http\Errors\RequestId;
use App\Http\Middleware\AuthenticateBearer;
use App\Models\User;
use Carbon\CarbonImmutable;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use LogicException;

/**
 * Quyền của tài khoản (account-entitlements-response) và thao tác admin đặt plan/grant
 * (users.manage). Mọi thay đổi idempotent và ghi audit.
 */
final class EntitlementController extends Controller
{
    use ContractRequests;

    public function __construct(
        private readonly ContractValidator $contracts,
        private readonly EntitlementResolver $resolver,
        private readonly EntitlementAdministration $administration,
    ) {}

    public function mine(Request $request): JsonResponse
    {
        return $this->respond(self::currentUser($request));
    }

    public function show(string $userId): JsonResponse
    {
        return $this->respond(self::user($userId));
    }

    public function setSubscription(Request $request, string $userId): JsonResponse
    {
        $body = $this->contractBody($request, $this->contracts, 'subscription-write-request');
        $user = self::user($userId);
        $plan = Plan::from($body->plan);
        $expiresAt = isset($body->expires_at) ? new CarbonImmutable($body->expires_at) : null;
        $this->administration->setSubscription($user, $plan, $expiresAt, self::auditContext($request));

        return $this->respond($user);
    }

    public function grant(Request $request, string $userId): JsonResponse
    {
        $body = $this->contractBody($request, $this->contracts, 'entitlement-grant-request');
        $user = self::user($userId);
        $expiresAt = isset($body->expires_at) ? new CarbonImmutable($body->expires_at) : null;
        $terms = new GrantTerms(GrantKind::from($body->kind), $body->item_id, $expiresAt);
        $this->administration->grant($user, $terms, self::auditContext($request));

        return $this->respond($user);
    }

    public function revokeGrant(Request $request, string $userId, string $kind, string $itemId): JsonResponse
    {
        $user = self::user($userId);
        $grantKind = GrantKind::tryFrom($kind) ?? throw new CloudApiException(CloudErrorCode::InvalidRequest, 'kind must be game_pack, theme or voice');
        $this->administration->revokeGrant($user, $grantKind, $itemId, self::auditContext($request));

        return $this->respond($user);
    }

    private function respond(User $user): JsonResponse
    {
        return new JsonResponse($this->resolver->resolve($user)->toContract());
    }

    private static function auditContext(Request $request): EntitlementAuditContext
    {
        return new EntitlementAuditContext(self::currentUser($request), RequestId::of($request));
    }

    private static function user(string $userId): User
    {
        return User::query()->whereKey($userId)->first() ?? throw new CloudApiException(CloudErrorCode::UserNotFound);
    }

    private static function currentUser(Request $request): User
    {
        $user = $request->attributes->get(AuthenticateBearer::USER);
        if (! $user instanceof User) {
            throw new LogicException('auth.bearer:user must run before this controller');
        }

        return $user;
    }
}
