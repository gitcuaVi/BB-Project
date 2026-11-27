UPDATE content_packages SET status = 'downloading'
WHERE status = 'ready' AND EXISTS (
    SELECT 1 FROM package_assets AS asset WHERE asset.package_id = content_packages.package_id
);
DROP TABLE package_assets;
