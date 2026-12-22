# 15.02e — Gián đoạn đồng bộ package

- [x] Qua Core API, tải bản cũ của cùng game pack, tải dở bản mới và kiểm verifier từ chối file thiếu byte.
- [x] Kiểm bản cũ vẫn tải được đúng byte trong lúc bản mới chưa hợp lệ. Resume qua HTTP Range và kiểm bản mới hợp lệ sau khi ghép file.
- [x] Chạy lại luồng bằng Studio với cache SQLite và một phiên đã pin bản cũ (2026-12-22).

Phía Studio: test `a_failed_download_of_a_newer_version_keeps_the_pinned_older_one_playable` (`apps/studio/runtime/src/package_download/tests/offline.rs`) dùng Cloud giả, cache SQLite thật và Studio runtime thật. Bản 1.4.0 được cài, chọn và một phiên bắt đầu với nó. Trong lúc phiên chạy, Studio tải bản 1.5.0 của cùng game pack và Cloud chỉ gửi một nửa manifest: cài đặt báo lỗi tải. Bản cũ vẫn được liệt kê và chọn, preflight vẫn đạt, phiên chuẩn bị được vòng mới; sau khi khởi động lại, phiên vẫn ghim đúng bản 1.4.0. Bản mới không được ký nên chỉ thử được kiểu hỏng "manifest thiếu byte"; kiểu "file thiếu byte sau manifest hợp lệ" đã kiểm ở phía Core API và test resume của Studio (`catalog_install_resumes_after_reopen_and_caches_verified_package`).

Bài kiểm Core API dùng route download thật và `StudioPackageVerifier` tham chiếu. Bước Studio kiểm package local và phiên đã pin qua composition desktop.

Ngày 2026-11-26 chạy `php artisan test tests/Feature/Sync/PackageDownloadTest.php`, đạt 5 test và 171 assertion. Hai version của cùng pack xuất hiện trong change feed. Khi file bản mới bị thiếu, manifest và các file tải lại của bản cũ trùng đúng byte. Response 206 cung cấp phần còn thiếu, file ghép trùng byte với bản đầy đủ và verifier chấp nhận.

## Tài liệu liên quan

- [Kiểm thử hệ thống](../PLAN.md)
- [Studio sync phía Core API](../../services/core-api/plans/04-studio-sync.md)
- [Cloud Sync contract](../../contracts/plans/04-cloud-sync.md)
- [Studio Desktop](../../apps/studio/PLAN.md)
