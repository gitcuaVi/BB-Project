<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

/**
 * 12.06 Entitlements: plan theo tài khoản (nguồn từ BillingProvider), grant lẻ, và access_tier của
 * game pack/version (version giữ tier tại thời điểm publish).
 */
return new class extends Migration
{
    public function up(): void
    {
        Schema::create('subscriptions', function (Blueprint $table) {
            $table->foreignUlid('user_id')->primary()->constrained()->cascadeOnDelete();
            $table->string('plan', 16);
            $table->string('source', 16);
            $table->timestamp('expires_at', 3)->nullable();
            $table->timestamp('updated_at', 3);
        });

        Schema::create('entitlement_grants', function (Blueprint $table) {
            $table->id();
            $table->foreignUlid('user_id')->constrained()->cascadeOnDelete();
            $table->string('kind', 16);
            $table->string('item_id', 256);
            $table->timestamp('expires_at', 3)->nullable();
            $table->timestamp('updated_at', 3);
            $table->unique(['user_id', 'kind', 'item_id']);
        });

        Schema::table('game_packs', function (Blueprint $table) {
            $table->string('access_tier', 16)->default('free');
        });
        Schema::table('published_versions', function (Blueprint $table) {
            $table->string('access_tier', 16)->default('free');
        });
    }

    public function down(): void
    {
        Schema::table('published_versions', fn (Blueprint $table) => $table->dropColumn('access_tier'));
        Schema::table('game_packs', fn (Blueprint $table) => $table->dropColumn('access_tier'));
        Schema::dropIfExists('entitlement_grants');
        Schema::dropIfExists('subscriptions');
    }
};
