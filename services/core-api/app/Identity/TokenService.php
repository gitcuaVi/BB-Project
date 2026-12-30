<?php

declare(strict_types=1);

namespace App\Identity;

use App\Http\Errors\CloudApiException;
use App\Http\Errors\CloudErrorCode;
use App\Models\AuthToken;
use App\Models\Device;
use App\Models\User;
use DateTimeImmutable;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Str;

/**
 * Phát, xác thực, xoay vòng và thu hồi bearer token. Token là chuỗi ngẫu nhiên 256 bit, DB chỉ
 * lưu SHA-256. Refresh token xoay vòng theo `family_id`: dùng lại refresh token đã xoay (dấu hiệu
 * bị đánh cắp) → thu hồi toàn bộ family.
 *
 * Xoay vòng và thu hồi đều khóa dòng chủ token (user hoặc device) trước khi chạm vào token. Nếu
 * không, lệnh thu hồi không thấy cặp token mà một lần xoay vòng đang chạy chưa kịp commit.
 */
final class TokenService
{
    public function __construct(private readonly AuditLogger $audit) {}

    /** @param  list<string>  $scopes */
    public function issue(TokenSubject $subject, string $subjectId, array $scopes, int $accessTtlSeconds, int $refreshTtlDays, ?string $familyId = null): IssuedTokens
    {
        $familyId ??= (string) Str::ulid();
        $now = now()->toImmutable();
        $access = self::randomToken('at');
        $refresh = self::randomToken('rt');
        $refreshExpiresAt = $now->modify("+{$refreshTtlDays} days");

        $this->store($subject, $subjectId, AuthToken::KIND_ACCESS, $access, $familyId, $scopes, $now->modify("+{$accessTtlSeconds} seconds"));
        $this->store($subject, $subjectId, AuthToken::KIND_REFRESH, $refresh, $familyId, $scopes, $refreshExpiresAt);

        return new IssuedTokens($access, $accessTtlSeconds, $refresh, $refreshExpiresAt, $scopes);
    }

    /** Access token hợp lệ (chưa hết hạn, chưa thu hồi) của đúng loại subject. */
    public function authenticate(string $plainToken, TokenSubject $subject): AuthToken
    {
        $token = $this->find($plainToken, AuthToken::KIND_ACCESS, $subject);
        if ($token->revoked_at !== null) {
            throw new CloudApiException(CloudErrorCode::InvalidToken);
        }
        if ($token->expires_at <= now()) {
            throw new CloudApiException(CloudErrorCode::TokenExpired);
        }

        return $token;
    }

    /**
     * Đổi refresh token lấy cặp mới. Trả về [token cũ, cặp mới]; caller kiểm tra subject còn hợp lệ.
     *
     * @return array{AuthToken, IssuedTokens}
     */
    public function rotate(string $plainRefreshToken, TokenSubject $subject, int $accessTtlSeconds, int $refreshTtlDays, ?string $requestId): array
    {
        $outcome = DB::transaction(function () use ($plainRefreshToken, $subject, $accessTtlSeconds, $refreshTtlDays, $requestId) {
            self::lockSubject($subject, $this->find($plainRefreshToken, AuthToken::KIND_REFRESH, $subject)->subject_id);
            // Đọc lại sau khi có khóa: token có thể vừa bị xoay hoặc thu hồi.
            $old = $this->find($plainRefreshToken, AuthToken::KIND_REFRESH, $subject);
            if ($old->revoked_at !== null || $old->replaced_by_id !== null) {
                // Trả về thay vì throw: việc thu hồi family phải được commit, không bị rollback.
                $this->revokeFamily($old);
                $this->audit->record('refresh_token_reused', $subject, $old->subject_id, $subject->value, $old->subject_id, $requestId, ['family_id' => $old->family_id]);

                return null;
            }
            if ($old->expires_at <= now()) {
                throw new CloudApiException(CloudErrorCode::TokenExpired);
            }
            // Access token cũ của family hết hiệu lực ngay khi xoay vòng.
            AuthToken::query()->where('family_id', $old->family_id)->where('kind', AuthToken::KIND_ACCESS)->whereNull('revoked_at')->update(['revoked_at' => now()]);
            $issued = $this->issue($subject, $old->subject_id, $old->scopes, $accessTtlSeconds, $refreshTtlDays, $old->family_id);
            $replacement = AuthToken::query()->where('token_hash', self::hash($issued->refreshToken))->value('id');
            $old->forceFill(['revoked_at' => now(), 'replaced_by_id' => $replacement])->save();

            return [$old, $issued];
        });

        return $outcome ?? throw new CloudApiException(CloudErrorCode::InvalidToken);
    }

    /** Subject của một refresh token (kể cả đã thu hồi), không thay đổi gì; null nếu không tồn tại. */
    public function refreshTokenSubjectId(string $plainRefreshToken, TokenSubject $subject): ?string
    {
        return AuthToken::query()
            ->where('token_hash', self::hash($plainRefreshToken))
            ->where('kind', AuthToken::KIND_REFRESH)
            ->where('subject_type', $subject->value)
            ->value('subject_id');
    }

    /** Thu hồi mọi token cùng family với $token (đăng xuất, hoặc refresh token bị dùng lại). */
    public function revokeFamily(AuthToken $token): void
    {
        DB::transaction(function () use ($token): void {
            self::lockSubject($token->subject_type, $token->subject_id);
            AuthToken::query()->where('family_id', $token->family_id)->whereNull('revoked_at')->update(['revoked_at' => now()]);
        });
    }

    /** Thu hồi mọi token của một subject (ví dụ device bị revoke). */
    public function revokeSubject(TokenSubject $subject, string $subjectId): void
    {
        DB::transaction(function () use ($subject, $subjectId): void {
            self::lockSubject($subject, $subjectId);
            AuthToken::query()->where('subject_type', $subject->value)->where('subject_id', $subjectId)->whereNull('revoked_at')->update(['revoked_at' => now()]);
        });
    }

    private static function lockSubject(TokenSubject $subject, string $subjectId): void
    {
        $owner = match ($subject) {
            TokenSubject::User => User::query(),
            TokenSubject::Device => Device::query(),
        };
        $owner->whereKey($subjectId)->lockForUpdate()->first();
    }

    public static function hash(string $plainToken): string
    {
        return hash('sha256', $plainToken);
    }

    /** Ký tự thuộc contract `bearer_token` (`[A-Za-z0-9._~+/=-]`); 32 byte ngẫu nhiên. */
    private static function randomToken(string $kind): string
    {
        return "lqs_{$kind}_".rtrim(strtr(base64_encode(random_bytes(32)), '+/', '-_'), '=');
    }

    /** @param  list<string>  $scopes */
    private function store(TokenSubject $subject, string $subjectId, string $kind, string $plainToken, string $familyId, array $scopes, DateTimeImmutable $expiresAt): void
    {
        AuthToken::create([
            'subject_type' => $subject,
            'subject_id' => $subjectId,
            'kind' => $kind,
            'token_hash' => self::hash($plainToken),
            'family_id' => $familyId,
            'scopes' => $scopes,
            'expires_at' => $expiresAt,
            'created_at' => now(),
        ]);
    }

    private function find(string $plainToken, string $kind, TokenSubject $subject): AuthToken
    {
        return AuthToken::query()->where('token_hash', self::hash($plainToken))->where('kind', $kind)->where('subject_type', $subject->value)->first()
            ?? throw new CloudApiException(CloudErrorCode::InvalidToken);
    }
}
