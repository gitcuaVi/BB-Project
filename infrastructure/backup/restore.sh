#!/bin/sh
# Khôi phục một bản sao lưu vào database trống và thư mục trống. Script không bao giờ ghi đè dữ liệu
# đang có; muốn thay hệ thống đang chạy thì khôi phục sang chỗ mới rồi chuyển Core API sang đó.
#   restore.sh <thư mục bản sao lưu>     (biến môi trường như backup.sh)
set -eu
backup="${1:?usage: restore.sh <backup directory>}"
: "${PGDATABASE:?}" "${PACKAGE_DIR:?}"

(cd "$backup" && sha256sum -c SHA256SUMS >/dev/null) || { echo "backup is damaged: checksum mismatch" >&2; exit 1; }

tables=$(psql -XtAc "select count(*) from pg_tables where schemaname not in ('pg_catalog', 'information_schema')")
[ "$tables" = 0 ] || { echo "database $PGDATABASE is not empty ($tables tables); refusing to restore" >&2; exit 1; }
mkdir -p "$PACKAGE_DIR"
[ -z "$(ls -A "$PACKAGE_DIR")" ] || { echo "$PACKAGE_DIR is not empty; refusing to restore" >&2; exit 1; }

pg_restore --exit-on-error --single-transaction --no-owner --no-privileges --dbname="$PGDATABASE" "$backup/database.dump"
tar -xpf "$backup/packages.tar" -C "$PACKAGE_DIR"

sh "$(dirname "$0")/verify.sh"
