# 08.04c — Log redaction

- [x] Bộ lọc áp dụng cho `StudioLog` và đường ghi lỗi dự phòng của host, che token, khóa API và header Authorization.
- [x] Kiểm: khóa OpenAI, token và URL Browser Source không xuất hiện trong log.

Mọi dòng log của host đi qua `StudioLog::write`, nên bộ lọc `redact` ở runtime là điểm chặn duy nhất. Bộ lọc che giá trị của `access_token`, `refresh_token`, `token`, `api_key`, `password`, `secret`, `activation_code` và `preview` (URL Overlay xem trước), dạng `key=value`, `key: value` và JSON. Nó che toàn bộ giá trị của header `Authorization`, các token đứng sau `Bearer` và khóa dạng `sk-…`. Ký tự điều khiển bị thay bằng khoảng trắng để một thông điệp không giả được dòng log mới.

Bộ lọc dựa trên tên khóa và dạng chuỗi, không nhận ra secret tùy ý nằm trong văn bản tự do. Vì vậy quy tắc vẫn là không đưa giá trị secret vào thông điệp lỗi; bộ lọc là lớp bảo vệ thứ hai. Raw chat không được ghi ở mức log này (AGENTS.md: chỉ debug opt-in).

Bài kiểm runtime bao quát từng dạng, văn bản thường không bị đổi và văn bản tiếng Việt quanh secret nguyên vẹn. Bài kiểm host ghi qua `StudioLog` thật và đọc lại tệp.

## Tài liệu liên quan

- [08.04 — Settings và secrets](./04-settings-secrets.md)
- [08.04a — Kho secret](./04a-secret-vault.md)
