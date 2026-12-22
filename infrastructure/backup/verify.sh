#!/bin/sh
# Kiểm một hệ thống vừa khôi phục: mọi file mà các version đã phát hành trỏ tới đều có và đúng SHA-256.
set -eu
: "${PGDATABASE:?}" "${PACKAGE_DIR:?}"

list=$(mktemp)
trap 'rm -f "$list"' EXIT
psql -XtA -v ON_ERROR_STOP=1 -c "
    select manifest_sha256 from published_versions
    union
    select sha256 from published_package_files" > "$list"

checked=0
while read -r sha256; do
    [ -n "$sha256" ] || continue
    path="$PACKAGE_DIR/packages/blobs/$(printf %.2s "$sha256")/$sha256"
    echo "$sha256  $path" | sha256sum -c >/dev/null 2>&1 || { echo "missing or damaged package file $sha256" >&2; exit 1; }
    checked=$((checked + 1))
done < "$list"
echo "verified $checked package files, $(psql -XtAc 'select count(*) from users') users, $(psql -XtAc 'select count(*) from published_versions') published versions"
