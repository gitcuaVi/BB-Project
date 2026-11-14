<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

/**
 * 12.03 Publish và versioning: mỗi dòng là một version immutable (một package_id). Byte của
 * manifest/questions/ảnh nằm trong blob store theo sha256; bảng file giữ danh sách file của
 * manifest để 12.04 phục vụ download theo sha256.
 */
return new class extends Migration
{
    public function up(): void
    {
        Schema::create('published_versions', function (Blueprint $table) {
            $table->ulid('id')->primary();
            $table->foreignUlid('game_pack_id')->constrained()->restrictOnDelete();
            $table->string('game_pack_version', 32);
            $table->unsignedInteger('version_major');
            $table->unsignedInteger('version_minor');
            $table->unsignedInteger('version_patch');
            $table->string('version_bump', 16);
            $table->string('republished_from_version', 32)->nullable();
            $table->string('status', 16)->default('available');
            $table->string('title', 200);
            $table->string('category_id', 256);
            $table->string('category_title', 120);
            $table->string('minimum_studio_version', 32);
            $table->unsignedInteger('question_count');
            $table->unsignedBigInteger('total_size_bytes');
            $table->char('manifest_sha256', 64);
            $table->unsignedInteger('manifest_size_bytes');
            $table->char('content_fingerprint', 64);
            $table->foreignUlid('published_by')->nullable()->constrained('users')->nullOnDelete();
            $table->timestamp('published_at', 3);
            $table->unique(['game_pack_id', 'game_pack_version']);
            $table->index(['game_pack_id', 'version_major', 'version_minor', 'version_patch'], 'published_versions_order_index');
        });

        Schema::create('published_package_files', function (Blueprint $table) {
            $table->id();
            $table->foreignUlid('published_version_id')->constrained()->cascadeOnDelete();
            $table->string('path', 200);
            $table->string('role', 16);
            $table->string('asset_id', 256)->nullable();
            $table->string('media_type', 64);
            $table->unsignedBigInteger('size_bytes');
            $table->char('sha256', 64)->index();
            $table->unique(['published_version_id', 'path']);
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('published_package_files');
        Schema::dropIfExists('published_versions');
    }
};
