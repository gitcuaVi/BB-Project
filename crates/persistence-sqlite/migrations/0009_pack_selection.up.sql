ALTER TABLE app_settings ADD COLUMN selected_package_id TEXT REFERENCES content_packages(package_id) ON DELETE SET NULL;
