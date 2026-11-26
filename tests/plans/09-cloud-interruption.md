# 15.02e — Gián đoạn đồng bộ package

- [x] Qua Core API, tải bản cũ của cùng game pack, tải dở bản mới và kiểm verifier từ chối file thiếu byte.
- [x] Kiểm bản cũ vẫn tải được đúng byte trong lúc bản mới chưa hợp lệ. Resume qua HTTP Range và kiểm bản mới hợp lệ sau khi ghép file.
- [ ] Chạy lại luồng bằng Studio với cache SQLite và một phiên đã pin bản cũ.

Bài kiểm Core API dùng route download thật và `StudioPackageVerifier` tham chiếu. Bước Studio kiểm package local và phiên đã pin qua composition desktop.

Ngày 2026-11-26 chạy `php artisan test tests/Feature/Sync/PackageDownloadTest.php`, đạt 5 test và 171 assertion. Hai version của cùng pack xuất hiện trong change feed. Khi file bản mới bị thiếu, manifest và các file tải lại của bản cũ trùng đúng byte. Response 206 cung cấp phần còn thiếu, file ghép trùng byte với bản đầy đủ và verifier chấp nhận.

## Tài liệu liên quan

- [Kiểm thử hệ thống](../PLAN.md)
- [Studio sync phía Core API](../../services/core-api/plans/04-studio-sync.md)
- [Cloud Sync contract](../../contracts/plans/04-cloud-sync.md)
- [Studio Desktop](../../apps/studio/PLAN.md)
