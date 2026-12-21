# 08.04 — Settings và secrets

- [x] Kho secret trong Windows Credential Manager và thêm/cập nhật/thu hồi khóa. [08.04a](./04a-secret-vault.md)
- [x] Phân biệt public settings và secrets: schema settings công khai, lưu SQLite, không chứa secret. [08.04b](./04b-public-settings.md)
- [x] Log redaction cho log Studio và lỗi gửi từ host. [08.04c](./04c-log-redaction.md)
- [x] Export/reset settings không xuất secret. [08.04d](./04d-settings-export-reset.md)

Khóa OpenAI chỉ được lưu và thu hồi ở đây. Voice Runtime chưa đọc khóa này vì 10.03 vẫn bị chặn; việc nối khóa vào adapter thuộc 10.03. Token nền tảng dùng cùng kho khi connector tương ứng có quyền truy cập hợp lệ. Refresh token YouTube (`youtube_refresh_token`) do luồng kết nối của [09.01b](../../../crates/connector-youtube/plans/01b-studio-oauth-flow.md) ghi và xóa; `save_secret` và `revoke_secret` từ chối loại này nên WebView không ghi đè hay xóa được nó.

## Nghiệm thu

- Secret không xuất hiện trong localStorage, SQLite hoặc log.
- Secret đã lưu không bao giờ quay lại WebView; UI chỉ biết "đã cấu hình" hoặc "chưa cấu hình".

## Tài liệu liên quan

- [Studio plan](../PLAN.md)
- [Coding standards](../../../docs/standards/CODING_STANDARDS.md)
- [Voice Runtime plan](../../../crates/voice-runtime/PLAN.md)
- [ADR 0033 — Credential thiết bị](../../../docs/decisions/0033-studio-device-credential-vault.md)
- [ADR 0053 — Kho secret một chiều](../../../docs/decisions/0053-studio-write-only-secrets.md)
