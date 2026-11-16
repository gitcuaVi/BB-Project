<?php

use App\Http\Controllers\Api\V1\AccountController;
use App\Http\Controllers\Api\V1\Catalog\CategoryController;
use App\Http\Controllers\Api\V1\Catalog\GamePackController;
use App\Http\Controllers\Api\V1\Catalog\PublishingController;
use App\Http\Controllers\Api\V1\Catalog\QuestionController;
use App\Http\Controllers\Api\V1\DeviceAuthController;
use App\Http\Controllers\Api\V1\EntitlementController;
use App\Http\Controllers\Api\V1\ReportController;
use App\Http\Controllers\Api\V1\Studio\EntitlementSnapshotController;
use App\Http\Controllers\Api\V1\Studio\PackageController;
use App\Http\Controllers\Api\V1\Studio\SessionSummaryController;
use App\Http\Controllers\Api\V1\Studio\SyncController;
use App\Http\Controllers\Api\V1\UserAuthController;
use Illuminate\Support\Facades\Route;

/*
 * Đường dẫn khớp contracts/openapi/cloud-core.v1 (Studio) và cloud-admin.v1 (tài khoản).
 * Không có prefix `/api` vì contract đã cố định `/v1/...`.
 */
Route::prefix('v1')->group(function (): void {
    // Studio: device auth.
    Route::post('devices/activate', [DeviceAuthController::class, 'activate'])->middleware('throttle:core-device-activation');
    Route::post('auth/token/refresh', [DeviceAuthController::class, 'refresh'])->middleware('throttle:core-token-refresh');
    Route::post('auth/token/revoke', [DeviceAuthController::class, 'revoke'])->middleware('auth.bearer:device');

    // Studio: đồng bộ catalog và tải package.
    Route::get('sync/changes', [SyncController::class, 'changes'])->middleware('auth.bearer:device,studio.sync.read');
    Route::middleware('auth.bearer:device,studio.package.download')->prefix('packages/{packageId}')->group(function (): void {
        Route::get('manifest', [PackageController::class, 'manifest']);
        Route::get('files/{sha256}', [PackageController::class, 'file']);
    });

    Route::post('session-summaries', [SessionSummaryController::class, 'store'])->middleware('auth.bearer:device,studio.summary.write');
    Route::get('entitlements/snapshot', [EntitlementSnapshotController::class, 'show'])->middleware('auth.bearer:device,studio.sync.read');

    // Tài khoản người dùng.
    Route::post('auth/login', [UserAuthController::class, 'login'])->middleware('throttle:core-login');
    Route::post('auth/user-token/refresh', [UserAuthController::class, 'refresh'])->middleware('throttle:core-token-refresh');
    Route::post('auth/user-token/revoke', [UserAuthController::class, 'revoke'])->middleware('auth.bearer:user');

    // Catalog authoring: đọc cần catalog.read, ghi cần catalog.write.
    Route::middleware('auth.bearer:user,catalog.read')->prefix('catalog')->group(function (): void {
        Route::get('categories', [CategoryController::class, 'index']);
        Route::get('game-packs', [GamePackController::class, 'index']);
        Route::get('game-packs/{gamePackId}', [GamePackController::class, 'show']);
        Route::get('game-packs/{gamePackId}/questions', [QuestionController::class, 'index']);
        Route::get('game-packs/{gamePackId}/preview', [GamePackController::class, 'preview']);
        Route::get('game-packs/{gamePackId}/versions', [PublishingController::class, 'index']);
        Route::get('game-packs/{gamePackId}/versions/{gamePackVersion}', [PublishingController::class, 'show']);
    });
    Route::middleware('auth.bearer:user,catalog.write')->prefix('catalog')->group(function (): void {
        Route::post('categories', [CategoryController::class, 'store']);
        Route::put('categories/{categoryId}', [CategoryController::class, 'update']);
        Route::post('game-packs', [GamePackController::class, 'store']);
        Route::put('game-packs/{gamePackId}', [GamePackController::class, 'update']);
        Route::post('game-packs/{gamePackId}/archive', [GamePackController::class, 'archive']);
        Route::post('game-packs/{gamePackId}/questions', [QuestionController::class, 'store']);
        Route::post('game-packs/{gamePackId}/assets', [GamePackController::class, 'uploadAsset']);
        Route::put('questions/{questionId}', [QuestionController::class, 'update']);
        Route::delete('questions/{questionId}', [QuestionController::class, 'destroy']);
    });

    // Publish/rollback tạo version phát hành cho mọi Studio: chỉ catalog.publish (admin).
    Route::middleware('auth.bearer:user,catalog.publish')->prefix('catalog')->group(function (): void {
        Route::post('game-packs/{gamePackId}/publish', [PublishingController::class, 'publish']);
        Route::post('game-packs/{gamePackId}/versions/{gamePackVersion}/republish', [PublishingController::class, 'republish']);
        Route::post('game-packs/{gamePackId}/versions/{gamePackVersion}/deprecate', [PublishingController::class, 'deprecate']);
        Route::post('game-packs/{gamePackId}/versions/{gamePackVersion}/revoke', [PublishingController::class, 'revoke']);
    });

    Route::get('reports/sessions', [ReportController::class, 'sessions'])->middleware('auth.bearer:user,reports.read');

    // Entitlement: mỗi người xem quyền của mình; đặt plan/grant chỉ users.manage (admin).
    Route::get('me/entitlements', [EntitlementController::class, 'mine'])->middleware('auth.bearer:user,account.read');
    Route::middleware('auth.bearer:user,users.manage')->prefix('admin/users/{userId}')->group(function (): void {
        Route::get('entitlements', [EntitlementController::class, 'show']);
        Route::put('subscription', [EntitlementController::class, 'setSubscription']);
        Route::post('grants', [EntitlementController::class, 'grant']);
        Route::delete('grants/{kind}/{itemId}', [EntitlementController::class, 'revokeGrant']);
    });

    Route::middleware('auth.bearer:user,devices.manage')->group(function (): void {
        Route::post('me/activation-codes', [AccountController::class, 'createActivationCode'])->middleware('throttle:core-activation-code');
        Route::get('me/devices', [AccountController::class, 'listDevices']);
        Route::post('me/devices/{deviceId}/revoke', [AccountController::class, 'revokeDevice']);
    });
});
