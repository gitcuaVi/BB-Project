#!/bin/sh
# Sao lưu hằng ngày: làm gì đó chỉ khi hôm nay (UTC) chưa có bản nào trong BACKUP_DIR. Bản mới được
# khôi phục thử; đạt thì xóa các bản cũ hơn BACKUP_KEEP bản mới nhất. Biến khác như backup.sh.
# BACKUP_DIR phải dành riêng cho script này: bản sao lưu tạo tay nên để chỗ khác.
set -eu
: "${BACKUP_DIR:?}"
scripts="$(cd "$(dirname "$0")" && pwd)"
keep="${BACKUP_KEEP-14}"
case "$keep" in
    '' | 0* | *[!0-9]*) echo "BACKUP_KEEP must be a positive whole number" >&2; exit 1 ;;
esac

# $1: phần ngày của tên, có thể là mẫu glob
completed() {
    find "$BACKUP_DIR" -mindepth 1 -maxdepth 1 -type d -name "core-$1T[0-9][0-9][0-9][0-9][0-9][0-9]Z" | sort
}

mkdir -p "$BACKUP_DIR"
[ -z "$(completed "$(date -u +%Y%m%d)")" ] || exit 0

# Bản dở dang của lần trước bị ngắt giữa chừng (tắt máy).
find "$BACKUP_DIR" -mindepth 1 -maxdepth 1 -type d -name '.core-*.partial' -exec rm -rf {} +
backup=$(sh "$scripts/backup.sh")
echo "created $backup"
if ! sh "$scripts/drill.sh" "$backup"; then
    echo "restore drill failed for $backup; it is kept and no older backup is deleted" >&2
    exit 1
fi
touch "$backup/VERIFIED"

completed '[0-9][0-9][0-9][0-9][0-9][0-9][0-9][0-9]' | head -n "-$keep" | while IFS= read -r old; do
    rm -rf "$old"
    echo "deleted $old"
done
