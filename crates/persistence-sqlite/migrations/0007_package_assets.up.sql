CREATE TABLE package_assets (
    package_id TEXT NOT NULL REFERENCES content_packages(package_id) ON DELETE CASCADE,
    asset_id TEXT NOT NULL CHECK (length(asset_id) BETWEEN 1 AND 256),
    sha256 TEXT NOT NULL CHECK (length(sha256) = 64 AND sha256 NOT GLOB '*[^0-9a-f]*'),
    media_type TEXT NOT NULL CHECK (media_type IN (
        'image/png', 'image/jpeg', 'image/webp', 'audio/mpeg', 'audio/ogg', 'application/json'
    )),
    content BLOB NOT NULL CHECK (length(content) BETWEEN 1 AND 104857600),
    PRIMARY KEY (package_id, asset_id)
) STRICT;
