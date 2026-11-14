<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

/**
 * 12.05 Session summaries.
 * - session_summary_receipts: khóa idempotency (session_id + checksum nội dung + lần nhận đầu).
 *   Không chứa số liệu hay dữ liệu cá nhân; giữ lại sau retention để retry muộn vẫn là duplicate.
 * - session_summaries: số liệu tổng hợp để báo cáo; bị xóa khi quá retention.
 */
return new class extends Migration
{
    public function up(): void
    {
        Schema::create('session_summary_receipts', function (Blueprint $table) {
            $table->string('session_id', 256)->primary();
            $table->char('content_sha256', 64);
            $table->timestamp('received_at', 3);
        });

        Schema::create('session_summaries', function (Blueprint $table) {
            $table->string('session_id', 256)->primary();
            $table->foreign('session_id')->references('session_id')->on('session_summary_receipts')->cascadeOnDelete();
            $table->foreignUlid('device_id')->constrained()->cascadeOnDelete();
            $table->foreignUlid('user_id')->constrained()->cascadeOnDelete();
            $table->string('game_pack_id', 256);
            $table->string('game_pack_version', 32);
            $table->string('package_id', 256);
            $table->string('studio_version', 32);
            $table->string('final_session_state', 16);
            $table->timestamp('started_at', 3);
            $table->timestamp('ended_at', 3);
            $table->json('platforms');
            $table->unsignedInteger('participants_count');
            $table->unsignedBigInteger('answers_count');
            $table->unsignedBigInteger('correct_answers_count');
            $table->unsignedInteger('rounds_count');
            $table->unsignedInteger('scored_rounds_count');
            $table->json('rounds');
            $table->timestamp('received_at', 3)->index();
            $table->index(['started_at', 'game_pack_id']);
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('session_summaries');
        Schema::dropIfExists('session_summary_receipts');
    }
};
