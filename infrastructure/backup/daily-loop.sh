#!/bin/sh
# Tiến trình chính của container sao lưu. Kiểm định kỳ thay vì hẹn giờ, vì máy cá nhân không bật liên
# tục: lần đầu máy chạy trong ngày là có bản sao lưu. Lỗi (ví dụ PostgreSQL chưa sẵn sàng) thử lại lần sau.
set -u
interval_seconds=300
scripts="$(cd "$(dirname "$0")" && pwd)"
# Đang sao lưu thì sh chờ xong rồi mới chạy trap, nên dừng container không cắt ngang bản sao lưu.
trap 'exit 0' INT TERM

while :; do
    sh "$scripts/daily.sh" || echo "daily backup failed; next check in $interval_seconds seconds" >&2
    sleep "$interval_seconds" &
    wait $!
done
