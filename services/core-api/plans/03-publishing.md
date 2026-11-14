# 12.03 — Publish và versioning

- [x] Immutable published version.
- [x] Semantic/content version.
- [x] Build package manifest.
- [x] Checksum và digital signature.
- [x] minimum_studio_version.
- [x] Rollback bằng republish version, không sửa bản cũ.

## Nghiệm thu

- Studio phát hiện package bị sửa.
- Một session luôn pin một version.

## Kết quả

- **Contract** (thêm trước khi code), tag `publishing` trong [cloud-admin.v1](../../../contracts/openapi/cloud-admin.v1.openapi.json):
    - `catalog-publish-request`, `catalog-published-version-response` (metadata + manifest đã ký), `catalog-published-version-list-response`.
    - Endpoint `POST /v1/catalog/game-packs/{id}/publish`, `GET .../versions`, `GET .../versions/{version}`, `POST .../versions/{version}/republish`.
    - Mã lỗi `game_pack_not_publishable` (409). Contract test bắt buộc metadata version lặp đúng manifest.
- **Quyền:** publish/republish cần `catalog.publish` (chỉ admin). Đọc version cần `catalog.read`. Audit: `catalog_version_published`, `catalog_version_republished`.
- **Immutable version** (`published_versions`, `published_package_files`):
    - Mỗi version có `package_id` riêng (ULID).
    - Model chặn mọi sửa/xóa, trừ `status` để 12.04 deprecate/revoke.
    - Byte manifest, questions và ảnh nằm trong blob store theo SHA-256 (`App\Publishing\PackageBlobStore`). Ghi lại là idempotent; đọc ra luôn kiểm checksum.
- **Version** (`App\Publishing\VersionBump`): server tự tính, client không chọn. So với version mới nhất theo `question_id`:
    - initial `1.0.0`.
    - major: xóa câu hỏi, đổi loại/đáp án/choices.
    - minor: chỉ thêm câu.
    - patch: mọi thay đổi khác, kể cả thứ tự, bật/tắt câu, ảnh, tiêu đề, `minimum_studio_version`.
    - Nội dung trùng version mới nhất thì trả lại version đó (200, publish idempotent). Version cấp dưới khóa game pack + unique `(game_pack_id, game_pack_version)`.
- **Package** (`App\Publishing\PackageBuilder`):
    - `questions.json` là JCS của `game-pack-content`, cộng `images/{asset_id}.{ext}` cho ảnh mà câu hỏi dùng.
    - Manifest và questions được kiểm bằng schema contract trước khi lưu. Package sai contract không bao giờ được phát hành.
    - Preview còn blocking issue, hoặc file ảnh mất/hỏng, thì trả `game_pack_not_publishable`.
- **Chữ ký** (`App\Publishing\PackageSigner`, `CanonicalJson`):
    - Ed25519 (ext-sodium) trên JCS (RFC 8785) của manifest bỏ `signature`, tự verify ngay sau khi ký.
    - Seed lấy từ `CORE_PACKAGE_SIGNING_SEED` (secret manager), tạo bằng `php artisan core:package-signing-key <key_id>`. Không nằm trong repo hay log.
    - Thiếu khóa thì publish trả `service_unavailable` và không ghi gì.
- **minimum_studio_version:**
    - Mặc định là `CORE_PACKAGE_MINIMUM_STUDIO_VERSION`. Request chỉ được nâng, thấp hơn thì `invalid_request`.
    - Rollback giữ mức của version nguồn nếu mức đó cao hơn.
- **Rollback:**
    - `republish` lấy đúng questions + ảnh (từ blob) của version cũ, phát hành thành version mới với `republished_from_version`.
    - Version cũ, version lỗi và bản nháp không đổi.
- **Nghiệm thu:** 76 test (31 mới). Pint và PHPStan level 8 sạch.
    - "Studio phát hiện package bị sửa": `tests/Support/StudioPackageVerifier` là bản PHP của quy tắc Studio. Nó được đối chiếu trước với cả 11 scenario `package-verification`, chứng minh JCS + chữ ký PHP tương thích với bản TypeScript.
        - Package Cloud phát hành được activate.
        - Sửa byte file: `file_checksum_mismatch`/`file_size_mismatch`.
        - Sửa manifest: `manifest_checksum_mismatch`. Sửa cả sync change: `signature_invalid`.
        - Khóa lạ: `signature_key_unknown`.
        - Studio cũ: `studio_version_too_old`.
    - "Một session luôn pin một version": sau khi publish version mới hoặc rollback, version cũ vẫn trả cùng `package_id`, cùng byte manifest/file và vẫn activate. Model từ chối sửa/xóa version.
- **Phụ thuộc mới:** `ext-sodium` (có sẵn trong PHP, không thêm package). Dùng cho Ed25519, vì Studio verify bằng cùng thuật toán.
- **Để lại cho 12.04:** endpoint Studio `GET /v1/packages/{package_id}/manifest|files/{sha256}`, change feed `package_published` và deprecate/revoke.

## Tài liệu liên quan

- [Cloud Core API plan](../PLAN.md)
- [Catalog authoring](./02-catalog-authoring.md)
- [Studio sync](./04-studio-sync.md)
- [Cloud Sync contract](../../../contracts/plans/04-cloud-sync.md)
