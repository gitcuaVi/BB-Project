#!/bin/sh
# Test cho các script sao lưu, chạy trên một PostgreSQL dùng một lần (không cần Core API):
#   docker run --rm -v "$PWD/infrastructure/backup:/scripts:ro" postgres:17-alpine sh /scripts/test.sh
set -eu
scripts="$(cd "$(dirname "$0")" && pwd)"
work=$(mktemp -d)
chown postgres "$work"
export PGHOST="$work" PGUSER=postgres
su postgres -c "initdb -D $work/data -A trust >/dev/null && pg_ctl -D $work/data -w -o \"-k $work -c listen_addresses='' -c fsync=off\" -l $work/log start >/dev/null"
trap 'su postgres -c "pg_ctl -D $work/data -m immediate stop >/dev/null"; rm -rf "$work"' EXIT

fail() { echo "FAIL: $1" >&2; exit 1; }
rejects() { if "$@" >"$work/output" 2>&1; then fail "expected failure: $*"; fi; }

export PGDATABASE=core BACKUP_DIR="$work/backups" PACKAGE_DIR="$work/packages"
createdb --maintenance-db=postgres core
sha256=$(printf 'manifest' | sha256sum | cut -c1-64)
blob="packages/blobs/$(printf %.2s "$sha256")/$sha256"
mkdir -p "$PACKAGE_DIR/$(dirname "$blob")"
printf 'manifest' > "$PACKAGE_DIR/$blob"
psql -Xq -v ON_ERROR_STOP=1 -c "
    create table users (id int); insert into users values (1), (2);
    create table published_versions (manifest_sha256 char(64)); insert into published_versions values ('$sha256');
    create table published_package_files (sha256 char(64))"

backup=$(sh "$scripts/backup.sh")
[ "$(ls -A "$BACKUP_DIR")" = "$(basename "$backup")" ] || fail "backup left a partial directory"
[ "$(stat -c %a "$backup/database.dump")" = 600 ] || fail "backup is readable by other users"

sh "$scripts/drill.sh" "$backup" | grep -q 'verified 1 package files, 2 users, 1 published versions' || fail "drill did not restore everything"
[ "$(psql -XtAc "select count(*) from pg_database where datname like 'restore_drill_%'")" = 0 ] || fail "drill left its database"

rejects env PACKAGE_DIR="$work/new" sh "$scripts/restore.sh" "$backup"
grep -q 'is not empty' "$work/output" || fail "restore into a used database must say why"
[ "$(psql -XtAc 'select count(*) from users')" = 2 ] || fail "refused restore changed data"

createdb target
rejects env PGDATABASE=target sh "$scripts/restore.sh" "$backup"
grep -q 'packages is not empty' "$work/output" || fail "restore into used package storage must say why"
PGDATABASE=target PACKAGE_DIR="$work/restored" sh "$scripts/restore.sh" "$backup" >/dev/null
cmp "$PACKAGE_DIR/$blob" "$work/restored/$blob" || fail "restored file differs"

printf 'tampered' > "$work/restored/$blob"
rejects env PGDATABASE=target PACKAGE_DIR="$work/restored" sh "$scripts/verify.sh"

printf 'x' >> "$backup/database.dump"
rejects sh "$scripts/drill.sh" "$backup"
grep -q 'checksum mismatch' "$work/output" || fail "damaged backup must be reported"
[ "$(psql -XtAc "select count(*) from pg_database where datname like 'restore_drill_%'")" = 0 ] || fail "failed drill left its database"

rejects env PGDATABASE=missing sh "$scripts/backup.sh"
[ "$(ls -A "$BACKUP_DIR")" = "$(basename "$backup")" ] || fail "failed backup left files behind"
# --- Sao lưu hằng ngày
export BACKUP_DIR="$work/daily" BACKUP_KEEP=2
today="core-$(date -u +%Y%m%d)T"
backups() { find "$BACKUP_DIR" -mindepth 1 -maxdepth 1 -name 'core-2*' | wc -l; }
mkdir -p "$BACKUP_DIR/core-20200101T000000Z" "$BACKUP_DIR/core-20200102T000000Z" "$BACKUP_DIR/core-20200103T000000Z" \
    "$BACKUP_DIR/.core-20200104T000000Z.partial" "$BACKUP_DIR/core-ghi-chu"

for keep in 0 -1 x ''; do
    rejects env BACKUP_KEEP="$keep" sh "$scripts/daily.sh"
done
rejects env PGDATABASE=missing sh "$scripts/daily.sh"
[ "$(backups)" = 3 ] || fail "failed daily backup must not delete older ones"
rejects sh "$scripts/daily-health.sh"

sh "$scripts/daily.sh" >/dev/null
[ "$(backups)" = 2 ] || fail "daily backup must keep only the newest BACKUP_KEEP"
[ -d "$BACKUP_DIR/core-20200103T000000Z" ] || fail "daily backup deleted a newer backup before an older one"
[ -f "$(echo "$BACKUP_DIR/$today"*)/VERIFIED" ] || fail "daily backup was not drilled"
[ -d "$BACKUP_DIR/core-ghi-chu" ] || fail "daily backup deleted a directory it did not create"
[ ! -e "$BACKUP_DIR/.core-20200104T000000Z.partial" ] || fail "interrupted backup was left behind"
sh "$scripts/daily-health.sh"
[ -z "$(sh "$scripts/daily.sh")" ] || fail "second run on the same day must do nothing"

# Hệ thống nguồn thiếu file: vẫn giữ bản sao lưu, báo lỗi, không xóa bản cũ, không tạo thêm bản mỗi lần thử.
rm -rf "$BACKUP_DIR/$today"*
mkdir -p "$BACKUP_DIR/core-20200102T000000Z"
mv "$PACKAGE_DIR/$blob" "$work/blob"
rejects sh "$scripts/daily.sh"
grep -q 'restore drill failed' "$work/output" || fail "failed drill must be reported"
[ "$(backups)" = 3 ] || fail "failed drill must keep every backup"
rejects sh "$scripts/daily-health.sh"
sh "$scripts/daily.sh"
[ "$(backups)" = 3 ] || fail "failed drill must not be repeated on the same day"
mv "$work/blob" "$PACKAGE_DIR/$blob"

# Vòng lặp tự làm khi tới hạn và dừng ngay khi container bị dừng.
rm -rf "$BACKUP_DIR/$today"*
sh "$scripts/daily-loop.sh" >/dev/null 2>&1 &
loop=$!
waited=0
until sh "$scripts/daily-health.sh"; do
    waited=$((waited + 1)); [ "$waited" -lt 30 ] || fail "loop did not create a backup"; sleep 1
done
kill -TERM "$loop"
stopped=$(date +%s)
wait "$loop" || fail "loop must stop cleanly"
[ $(($(date +%s) - stopped)) -lt 5 ] || fail "loop did not stop promptly"

echo "backup tests passed"
