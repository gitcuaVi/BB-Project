<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

/**
 * 12.02 Catalog và authoring: bản nháp category/game pack/câu hỏi/asset. Version đã publish
 * (immutable) nằm ở bảng riêng của 12.03.
 */
return new class extends Migration
{
    public function up(): void
    {
        Schema::create('categories', function (Blueprint $table) {
            $table->ulid('id')->primary();
            $table->string('title', 120);
            $table->string('description', 500)->nullable();
            $table->timestamps();
        });

        Schema::create('game_packs', function (Blueprint $table) {
            $table->ulid('id')->primary();
            $table->foreignUlid('category_id')->constrained()->restrictOnDelete();
            $table->string('title', 200);
            $table->string('description', 1000)->nullable();
            $table->string('status', 16)->default('draft');
            $table->string('latest_published_version', 32)->nullable();
            $table->timestamps();
            $table->index(['category_id', 'updated_at']);
        });

        Schema::create('catalog_assets', function (Blueprint $table) {
            $table->ulid('id')->primary();
            $table->foreignUlid('game_pack_id')->constrained()->cascadeOnDelete();
            $table->string('media_type', 32);
            $table->unsignedInteger('size_bytes');
            $table->char('sha256', 64);
            $table->unsignedSmallInteger('width');
            $table->unsignedSmallInteger('height');
            $table->string('storage_path');
            $table->timestamp('created_at');
            // Upload lại cùng file trả về asset cũ (idempotent).
            $table->unique(['game_pack_id', 'sha256']);
        });

        Schema::create('questions', function (Blueprint $table) {
            $table->ulid('id')->primary();
            $table->foreignUlid('game_pack_id')->constrained()->cascadeOnDelete();
            $table->unsignedSmallInteger('position');
            $table->string('question_type', 32);
            // Các field của game-pack-content question (trừ question_id), đã qua validator.
            $table->json('content');
            $table->timestamps();
            $table->index(['game_pack_id', 'position']);
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('questions');
        Schema::dropIfExists('catalog_assets');
        Schema::dropIfExists('game_packs');
        Schema::dropIfExists('categories');
    }
};
