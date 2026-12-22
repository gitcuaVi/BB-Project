#!/bin/sh
# Đạt khi có bản sao lưu đã khôi phục thử thành công trong hai ngày gần nhất.
set -eu
[ -n "$(find "${BACKUP_DIR:?}" -mindepth 2 -maxdepth 2 -name VERIFIED -mmin -2880)" ] || {
    echo "no verified backup in the last two days" >&2
    exit 1
}
