#!/bin/sh
# Sao lưu Core API: database rồi tới file bộ câu hỏi, vào một thư mục mới kèm checksum.
# Kết nối lấy từ biến chuẩn của PostgreSQL: PGHOST, PGPORT, PGUSER, PGPASSWORD, PGDATABASE.
#   BACKUP_DIR   nơi chứa các bản sao lưu
#   PACKAGE_DIR  storage/app/private của Core API
set -eu
umask 077
: "${PGDATABASE:?}" "${BACKUP_DIR:?}" "${PACKAGE_DIR:?}"

name="core-$(date -u +%Y%m%dT%H%M%SZ)"
partial="$BACKUP_DIR/.$name.partial"
target="$BACKUP_DIR/$name"
[ ! -e "$target" ] || { echo "backup $target already exists" >&2; exit 1; }
mkdir -p "$partial"
trap 'rm -rf "$partial"' EXIT
# sh không chạy trap EXIT khi chết vì tín hiệu; chuyển tín hiệu thành exit để luôn dọn.
trap 'exit 1' HUP INT PIPE TERM

# Database trước: file chỉ được thêm, không sửa, nên file chép sau luôn đủ cho dữ liệu đã dump.
pg_dump --format=custom --no-owner --no-privileges --file="$partial/database.dump"
tar -cf "$partial/packages.tar" -C "$PACKAGE_DIR" .
(cd "$partial" && sha256sum database.dump packages.tar > SHA256SUMS)

# Đổi tên sau cùng: thư mục không có đuôi .partial luôn là bản hoàn chỉnh.
mv "$partial" "$target"
trap - EXIT
echo "$target"
