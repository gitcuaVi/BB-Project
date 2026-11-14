<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

/**
 * 12.01 Identity và devices. Token và activation code chỉ lưu SHA-256, không lưu plaintext.
 */
return new class extends Migration
{
    public function up(): void
    {
        Schema::create('devices', function (Blueprint $table) {
            $table->ulid('id')->primary();
            $table->foreignUlid('user_id')->constrained()->cascadeOnDelete();
            $table->string('device_name', 100);
            $table->string('os_platform', 16);
            $table->string('studio_version', 32);
            $table->timestamp('activated_at');
            $table->timestamp('last_seen_at')->nullable();
            $table->timestamp('revoked_at')->nullable();
            $table->index(['user_id', 'activated_at']);
        });

        Schema::create('activation_codes', function (Blueprint $table) {
            $table->ulid('id')->primary();
            $table->foreignUlid('user_id')->constrained()->cascadeOnDelete();
            $table->char('code_hash', 64)->unique();
            $table->timestamp('expires_at');
            $table->timestamp('used_at')->nullable();
            $table->foreignUlid('device_id')->nullable()->constrained()->nullOnDelete();
            $table->timestamp('created_at');
        });

        // Access và refresh token của cả người dùng lẫn thiết bị. `family_id` gom một chuỗi refresh:
        // dùng lại refresh token đã xoay vòng → thu hồi cả family.
        Schema::create('auth_tokens', function (Blueprint $table) {
            $table->ulid('id')->primary();
            $table->string('subject_type', 16);
            $table->string('subject_id', 26);
            $table->string('kind', 16);
            $table->char('token_hash', 64)->unique();
            $table->ulid('family_id')->index();
            $table->json('scopes');
            $table->timestamp('expires_at');
            $table->timestamp('revoked_at')->nullable();
            $table->ulid('replaced_by_id')->nullable();
            $table->timestamp('created_at');
            $table->index(['subject_type', 'subject_id']);
        });

        Schema::create('audit_logs', function (Blueprint $table) {
            $table->ulid('id')->primary();
            $table->timestamp('occurred_at')->index();
            $table->string('action', 64)->index();
            $table->string('actor_type', 16)->nullable();
            $table->string('actor_id', 26)->nullable();
            $table->string('subject_type', 32)->nullable();
            $table->string('subject_id', 64)->nullable();
            $table->string('request_id', 64)->nullable();
            // Không bao giờ chứa token, mật khẩu, activation code hay IP thô.
            $table->json('metadata');
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('audit_logs');
        Schema::dropIfExists('auth_tokens');
        Schema::dropIfExists('activation_codes');
        Schema::dropIfExists('devices');
    }
};
