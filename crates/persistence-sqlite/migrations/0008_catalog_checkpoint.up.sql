CREATE TABLE catalog_source (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    origin TEXT NOT NULL CHECK (length(origin) > 0)
) STRICT;

CREATE TABLE catalog_cursors (
    device_id TEXT PRIMARY KEY NOT NULL CHECK (length(device_id) BETWEEN 1 AND 256),
    source INTEGER NOT NULL DEFAULT 1 REFERENCES catalog_source(singleton) ON DELETE CASCADE CHECK (source = 1),
    cursor TEXT NOT NULL CHECK (length(cursor) BETWEEN 1 AND 512)
) STRICT;

CREATE TABLE catalog_versions (
    package_id TEXT PRIMARY KEY NOT NULL CHECK (length(package_id) BETWEEN 1 AND 256),
    source INTEGER NOT NULL DEFAULT 1 REFERENCES catalog_source(singleton) ON DELETE CASCADE CHECK (source = 1),
    game_pack_id TEXT NOT NULL CHECK (length(game_pack_id) BETWEEN 1 AND 256),
    game_pack_version TEXT NOT NULL CHECK (length(game_pack_version) BETWEEN 1 AND 64),
    status INTEGER NOT NULL CHECK (status IN (0, 1, 2)),
    manifest_sha256 TEXT CHECK (length(manifest_sha256) = 64 AND manifest_sha256 NOT GLOB '*[^0-9a-f]*'),
    manifest_size_bytes INTEGER CHECK (manifest_size_bytes BETWEEN 1 AND 1048576),
    minimum_studio_version TEXT,
    CHECK ((manifest_sha256 IS NULL) = (manifest_size_bytes IS NULL)
        AND (manifest_sha256 IS NULL) = (minimum_studio_version IS NULL)),
    CHECK (status <> 0 OR manifest_sha256 IS NOT NULL),
    UNIQUE (game_pack_id, game_pack_version)
) STRICT;
