#!/bin/sh
# Diễn tập khôi phục: khôi phục bản sao lưu vào database tạm trên cùng server rồi xóa database tạm.
# Không đụng tới database đang chạy.  drill.sh <thư mục bản sao lưu>
set -eu
backup="${1:?usage: drill.sh <backup directory>}"
scripts="$(cd "$(dirname "$0")" && pwd)"
database="restore_drill_$(date -u +%Y%m%d%H%M%S)_$$"
packages=$(mktemp -d)

createdb --maintenance-db="${PGDATABASE:?}" "$database"
cleanup() {
    dropdb --maintenance-db="$PGDATABASE" "$database"
    rm -rf "$packages"
}
trap cleanup EXIT
# sh không chạy trap EXIT khi chết vì tín hiệu; chuyển tín hiệu thành exit để luôn dọn.
trap 'exit 1' HUP INT PIPE TERM

(PGDATABASE="$database" PACKAGE_DIR="$packages" sh "$scripts/restore.sh" "$backup")
echo "restore drill passed"
