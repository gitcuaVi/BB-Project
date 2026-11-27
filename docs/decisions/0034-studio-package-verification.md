# 0034 — Xác minh content package trong Studio runtime

## Bối cảnh

Studio chỉ được activate game pack khi manifest khớp sync change, chữ ký Ed25519 hợp lệ và mọi file khớp size và SHA-256. Contract đã cố định 10 bước và reason cho từng bước. Rust phải trả cùng reason với reference TypeScript và bộ kiểm PHP của Core API trên cùng scenario.

## Quyết định

Bộ xác minh nằm trong `apps/studio/runtime` (`package_verification`), vì đồng bộ package là trách nhiệm của Studio. Domain chỉ cung cấp `Question` để kiểm từng câu hỏi. Manifest và nội dung được parse bằng kiểu Rust có ràng buộc tương đương schema, không dùng `jsonschema` trong runtime.

Chữ ký dùng `ring` 0.17. Crate này đã có trong lockfile qua rustls, nên không thêm package mới. JCS tự viết cho tập con chỉ có số nguyên: sắp key theo UTF-16 code unit, escape chuỗi giống `JSON.stringify`, từ chối số thực. Contract đã yêu cầu manifest chỉ dùng số nguyên.

## Phương án đã cân nhắc

`ed25519-dalek` thêm nhiều crate mới vào cây dependency, trong khi `ring` đã có sẵn. Crate JCS đầy đủ phải tái hiện định dạng số thực của ECMAScript, phần mà manifest không dùng. Dùng `jsonschema` trong runtime trái với quy tắc chỉ dùng nó cho tool kiểm contract, và vẫn cần code riêng cho các ràng buộc chéo của bước 8 và 10.

## Hệ quả

Parse có kiểu phải được giữ khớp schema bằng test chạy trên toàn bộ fixture `content-package-manifest` và `game-pack-content`. Thêm ràng buộc vào schema thì phải cập nhật kiểu Rust trong cùng commit. Field tùy chọn của manifest (`asset_id`, `access_tier`) từ chối `null` như schema, để `null` không biến gói premium thành free.

Rust chặt hơn reference ở bốn chỗ, đều trả `manifest_invalid` hoặc `signature_invalid` thay vì activate: số nguyên viết dạng `3.0`, key JSON trùng, BOM UTF-8 đầu file và phần đuôi base64url không canonical của chữ ký. Field tùy chọn của `QuestionRecord` trong Domain vẫn nhận `null`; sửa phần này thuộc Domain kèm fixture chung cho cả ba ngôn ngữ.

Danh sách public key production và việc ghi package vào SQLite thuộc work package đồng bộ tiếp theo.

## Trạng thái

Chấp nhận cho 08.02e.

## Tài liệu liên quan

- [08.02e — Xác minh content package](../../apps/studio/plans/02e-package-verification.md)
- [Cloud Sync contract](../../contracts/plans/04-cloud-sync.md)
- [Contracts README — Cloud Sync v1](../../contracts/README.md#cloud-sync-v1)
