<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Schema;

/**
 * 12.04 Studio sync: change feed append-only (sequence tăng dần là thứ tự áp dụng, cursor mã hóa
 * sequence) và trạng thái đã xác nhận của từng device.
 */
return new class extends Migration
{
    public function up(): void
    {
        Schema::create('catalog_changes', function (Blueprint $table) {
            $table->id('sequence');
            $table->string('change_type', 32);
            $table->foreignUlid('game_pack_id')->constrained()->restrictOnDelete();
            $table->foreignUlid('published_version_id')->constrained()->restrictOnDelete();
            $table->timestamp('changed_at', 3);
            // Một version chỉ nhận mỗi loại change một lần: ghi lại là no-op.
            $table->unique(['published_version_id', 'change_type']);
        });

        // Một dòng duy nhất, khóa FOR UPDATE khi ghi change: các transaction ghi feed tuần tự nên thứ tự
        // commit trùng thứ tự sequence, Studio đọc theo cursor không bao giờ bỏ sót change commit muộn.
        Schema::create('catalog_feed_locks', function (Blueprint $table) {
            $table->unsignedTinyInteger('id')->primary();
        });
        DB::table('catalog_feed_locks')->insert(['id' => 1]);

        Schema::create('device_sync_states', function (Blueprint $table) {
            $table->foreignUlid('device_id')->primary()->constrained()->cascadeOnDelete();
            $table->unsignedBigInteger('acknowledged_sequence')->default(0);
            $table->string('studio_version', 32);
            $table->timestamp('last_synced_at', 3);
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('device_sync_states');
        Schema::dropIfExists('catalog_feed_locks');
        Schema::dropIfExists('catalog_changes');
    }
};
