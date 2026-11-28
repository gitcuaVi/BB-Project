use base64::{Engine as _, engine::general_purpose::STANDARD};
use live_quiz_game_engine::{GamePackId, PackVersion, SessionStore};
use live_quiz_persistence_sqlite::{
    LocalDatabase, PersistenceError, package_cache::CachePackageOutcome,
};
use live_quiz_studio_runtime::{
    package_cache::{PackageCacheError, verify_and_cache_package},
    package_verification::{
        PublishedPackage, RejectReason, StudioVersion, TrustedSigningKeys, VerificationContext,
    },
};
use std::{collections::BTreeMap, error::Error};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

#[test]
fn catalog_revocation_blocks_late_install_and_existing_cache() -> TestResult {
    use live_quiz_persistence_sqlite::catalog::{
        CatalogAction, CatalogChange, CatalogCommit, CatalogSource,
    };
    let fixture = Fixture::valid()?;
    let source = CatalogSource {
        origin: "https://catalog.test",
        device_id: "device-1",
    };
    let revoked = [CatalogChange {
        package_id: &fixture.published.package_id,
        game_pack_id: &fixture.published.game_pack_id,
        game_pack_version: &fixture.published.game_pack_version,
        action: CatalogAction::Revoked,
    }];
    for is_already_cached in [false, true] {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("catalog.sqlite");
        let mut database = LocalDatabase::open(&path)?;
        if is_already_cached {
            assert_eq!(fixture.cache(&mut database)?, CachePackageOutcome::Cached);
        }
        database.commit_catalog_page(CatalogCommit {
            source,
            expected_cursor: None,
            next_cursor: "revoked",
            changes: &revoked,
        })?;
        drop(database);
        let mut database = LocalDatabase::open(&path)?;
        assert!(matches!(
            database.commit_catalog_page(CatalogCommit {
                source,
                expected_cursor: None,
                next_cursor: "stale",
                changes: &[]
            }),
            Err(PersistenceError::CatalogCursorChanged)
        ));
        assert!(matches!(
            fixture.cache(&mut database),
            Err(PackageCacheError::Persistence(
                PersistenceError::CachedPackageConflict
            ))
        ));
        assert!(matches!(
            database.load_ready_game_pack(
                &GamePackId::new(&fixture.published.game_pack_id)?,
                &PackVersion::new(&fixture.published.game_pack_version)?,
            ),
            Err(PersistenceError::GamePackUnavailable)
        ));
        assert_eq!(database.catalog_cursor(source)?.as_deref(), Some("revoked"));
        database.delete_all_local_data()?;
        assert_eq!(database.catalog_cursor(source)?, None);
        assert_eq!(fixture.cache(&mut database)?, CachePackageOutcome::Cached);
    }
    Ok(())
}

struct Fixture {
    manifest: String,
    files: BTreeMap<String, Vec<u8>>,
    published: PublishedPackage,
    keys: TrustedSigningKeys,
    studio_version: StudioVersion,
}

impl Fixture {
    fn valid() -> TestResult<Self> {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../contracts/fixtures/scenarios/package-verification/valid-package-activates.json"
        ))?;
        let change = &fixture["published_change"];
        let field = |value: &serde_json::Value, key| -> TestResult<String> {
            Ok(value[key]
                .as_str()
                .ok_or("invalid string fixture field")?
                .to_owned())
        };
        let mut keys = TrustedSigningKeys::default();
        for (id, key) in fixture["trusted_public_keys"]
            .as_object()
            .ok_or("public keys")?
        {
            keys.insert_base64url(id, key.as_str().ok_or("invalid key")?)
                .map_err(|_| "invalid test key")?;
        }
        let files = fixture["files"]
            .as_array()
            .ok_or("fixture files")?
            .iter()
            .map(|file| {
                Ok((
                    field(file, "path")?,
                    STANDARD.decode(field(file, "content_base64")?)?,
                ))
            })
            .collect::<TestResult<_>>()?;
        Ok(Self {
            manifest: field(&fixture, "manifest_text")?,
            files,
            keys,
            studio_version: StudioVersion::parse(&field(&fixture, "studio_version")?)
                .ok_or("studio version")?,
            published: PublishedPackage {
                package_id: field(change, "package_id")?,
                game_pack_id: field(change, "game_pack_id")?,
                game_pack_version: field(change, "game_pack_version")?,
                manifest_sha256: field(change, "manifest_sha256")?,
                manifest_size_bytes: change["manifest_size_bytes"]
                    .as_u64()
                    .ok_or("manifest size")?,
                minimum_studio_version: field(change, "minimum_studio_version")?,
            },
        })
    }

    fn cache(
        &self,
        database: &mut LocalDatabase,
    ) -> Result<CachePackageOutcome, PackageCacheError> {
        verify_and_cache_package(
            database,
            self.manifest.as_bytes(),
            &self.files,
            VerificationContext {
                published: &self.published,
                trusted_keys: &self.keys,
                studio_version: self.studio_version,
            },
        )
    }
}

#[test]
fn verified_pack_is_readable_by_engine_and_retry_preserves_identity() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("cache.sqlite");
    let fixture = Fixture::valid()?;
    let mut database = LocalDatabase::open(&path)?;
    assert_eq!(fixture.cache(&mut database)?, CachePackageOutcome::Cached);
    drop(database);

    let mut database = LocalDatabase::open(&path)?;
    let pack = database.load_ready_game_pack(
        &GamePackId::new(&fixture.published.game_pack_id)?,
        &PackVersion::new(&fixture.published.game_pack_version)?,
    )?;
    assert_eq!(pack.package_id().as_str(), fixture.published.package_id);
    assert!(pack.total_questions_count() > 0);
    assert_eq!(
        fixture.cache(&mut database)?,
        CachePackageOutcome::AlreadyCached
    );

    let connection = rusqlite::Connection::open(&path)?;
    let stored_manifest: String =
        connection.query_row("SELECT manifest_json FROM content_packages", [], |row| {
            row.get(0)
        })?;
    assert_eq!(stored_manifest, fixture.manifest);
    let asset: Vec<u8> =
        connection.query_row("SELECT content FROM package_assets", [], |row| row.get(0))?;
    assert!(fixture.files.values().any(|bytes| bytes == &asset));
    database.migrate_to(6)?;
    database.migrate_to(live_quiz_persistence_sqlite::LATEST_SCHEMA_VERSION)?;
    assert!(matches!(
        database.load_ready_game_pack(
            &GamePackId::new(&fixture.published.game_pack_id)?,
            &PackVersion::new(&fixture.published.game_pack_version)?,
        ),
        Err(PersistenceError::GamePackUnavailable)
    ));
    assert_eq!(fixture.cache(&mut database)?, CachePackageOutcome::Cached);
    connection.execute("UPDATE content_packages SET status='revoked'", [])?;
    assert!(matches!(
        fixture.cache(&mut database),
        Err(PackageCacheError::Persistence(
            PersistenceError::CachedPackageConflict
        ))
    ));
    let status: String =
        connection.query_row("SELECT status FROM content_packages", [], |row| row.get(0))?;
    assert_eq!(status, "revoked");
    Ok(())
}

#[test]
fn failed_verification_or_asset_insert_never_publishes_metadata() -> TestResult {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("cache.sqlite");
    let mut database = LocalDatabase::open(&path)?;
    let mut broken = Fixture::valid()?;
    broken.files.clear();
    assert!(matches!(
        broken.cache(&mut database),
        Err(PackageCacheError::Verification(RejectReason::FileMissing))
    ));

    let connection = rusqlite::Connection::open(&path)?;
    connection.execute_batch(
        "CREATE TRIGGER interrupt_asset BEFORE INSERT ON package_assets
        BEGIN SELECT RAISE(ABORT, 'fixture rollback'); END;",
    )?;
    let fixture = Fixture::valid()?;
    assert!(matches!(
        fixture.cache(&mut database),
        Err(PackageCacheError::Persistence(PersistenceError::Sqlite {
            operation: "cache verified package asset",
            ..
        }))
    ));
    for table in [
        "content_packages",
        "game_packs",
        "questions",
        "package_assets",
    ] {
        let count: u32 =
            connection.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                row.get(0)
            })?;
        assert_eq!(count, 0, "unexpected partial rows in {table}");
    }
    connection.execute_batch("DROP TRIGGER interrupt_asset")?;
    assert_eq!(fixture.cache(&mut database)?, CachePackageOutcome::Cached);
    Ok(())
}
