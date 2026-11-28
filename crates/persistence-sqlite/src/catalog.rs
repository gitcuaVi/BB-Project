//! Ordered Cloud changes and the cursor that acknowledges their local commit.

use crate::{LocalDatabase, PersistenceError, package_cache::PackageCacheInput};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

const CATALOG_PAGE_SIZE: u32 = 25;

#[derive(Debug, Clone, Copy)]
pub struct CatalogSource<'a> {
    pub origin: &'a str,
    pub device_id: &'a str,
}

#[derive(Debug)]
pub struct CatalogCommit<'a> {
    pub source: CatalogSource<'a>,
    pub expected_cursor: Option<&'a str>,
    pub next_cursor: &'a str,
    pub changes: &'a [CatalogChange<'a>],
}

#[derive(Debug)]
pub struct CatalogChange<'a> {
    pub package_id: &'a str,
    pub game_pack_id: &'a str,
    pub game_pack_version: &'a str,
    pub action: CatalogAction<'a>,
}

#[derive(Debug)]
pub enum CatalogAction<'a> {
    Published {
        sha256: &'a str,
        size_bytes: u64,
        minimum_studio_version: &'a str,
    },
    Deprecated,
    Revoked,
}

#[derive(Debug)]
pub struct CatalogPublication {
    pub package_id: String,
    pub game_pack_id: String,
    pub game_pack_version: String,
    pub manifest_sha256: String,
    pub manifest_size_bytes: u64,
    pub minimum_studio_version: String,
}

#[derive(Debug)]
pub struct CatalogPackEntry {
    pub package_id: String,
    pub game_pack_id: String,
    pub game_pack_version: String,
    pub minimum_studio_version: String,
    pub is_deprecated: bool,
    pub is_installed: bool,
}

#[derive(Debug)]
pub struct CatalogPackPage {
    pub packs: Vec<CatalogPackEntry>,
    pub next_after: Option<String>,
}

impl LocalDatabase {
    pub fn catalog_pack_page(
        &mut self,
        origin: &str,
        after: Option<&str>,
    ) -> Result<CatalogPackPage, PersistenceError> {
        let transaction = self
            .connection
            .transaction()
            .map_err(|source| PersistenceError::sql("begin catalog pack page", source))?;
        check_origin(&transaction, origin)?;
        let mut statement = transaction
            .prepare(
                "SELECT c.package_id,c.game_pack_id,c.game_pack_version,c.minimum_studio_version,
                    c.status=1,coalesce(p.status IN ('ready','deprecated'),0)
             FROM catalog_versions c JOIN catalog_source s ON s.singleton=c.source
             LEFT JOIN content_packages p ON p.package_id=c.package_id
             WHERE s.origin=?1 AND c.status IN (0,1) AND c.manifest_sha256 IS NOT NULL
               AND (?2 IS NULL OR c.package_id>?2)
             ORDER BY c.package_id LIMIT ?3",
            )
            .map_err(|source| PersistenceError::sql("prepare catalog pack page", source))?;
        let mut packs = statement
            .query_map(params![origin, after, CATALOG_PAGE_SIZE + 1], |row| {
                Ok(CatalogPackEntry {
                    package_id: row.get(0)?,
                    game_pack_id: row.get(1)?,
                    game_pack_version: row.get(2)?,
                    minimum_studio_version: row.get(3)?,
                    is_deprecated: row.get(4)?,
                    is_installed: row.get(5)?,
                })
            })
            .and_then(Iterator::collect::<rusqlite::Result<Vec<_>>>)
            .map_err(|source| PersistenceError::sql("read catalog pack page", source))?;
        let next_after = if packs.len() > CATALOG_PAGE_SIZE as usize {
            packs.truncate(CATALOG_PAGE_SIZE as usize);
            packs.last().map(|pack| pack.package_id.clone())
        } else {
            None
        };
        Ok(CatalogPackPage { packs, next_after })
    }

    pub fn downloadable_catalog_package(
        &self,
        origin: &str,
        package_id: &str,
    ) -> Result<Option<CatalogPublication>, PersistenceError> {
        downloadable_package(&self.connection, origin, package_id)
    }

    pub fn catalog_cursor(
        &self,
        source: CatalogSource<'_>,
    ) -> Result<Option<String>, PersistenceError> {
        check_origin(&self.connection, source.origin)?;
        read_cursor(&self.connection, source.device_id)
    }

    /// The request cursor is compared again under the write transaction after the HTTP round trip.
    pub fn commit_catalog_page(&mut self, page: CatalogCommit<'_>) -> Result<(), PersistenceError> {
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|source| PersistenceError::sql("begin catalog page", source))?;
        check_origin(&transaction, page.source.origin)?;
        if read_cursor(&transaction, page.source.device_id)?.as_deref() != page.expected_cursor {
            return Err(PersistenceError::CatalogCursorChanged);
        }
        transaction.execute(
            "INSERT INTO catalog_source(singleton,origin) VALUES(1,?1) ON CONFLICT(singleton) DO NOTHING",
            [page.source.origin],
        ).map_err(|source| PersistenceError::sql("bind local catalog source", source))?;
        for change in page.changes {
            apply_change(&transaction, change)?;
        }
        transaction
            .execute(
                "INSERT INTO catalog_cursors(device_id,cursor) VALUES (?1,?2)
             ON CONFLICT(device_id) DO UPDATE SET cursor=excluded.cursor",
                params![page.source.device_id, page.next_cursor],
            )
            .map_err(|source| PersistenceError::sql("checkpoint catalog page", source))?;
        transaction
            .commit()
            .map_err(|source| PersistenceError::sql("commit catalog page", source))
    }
}

pub(crate) fn downloadable_package(
    connection: &Connection,
    origin: &str,
    package_id: &str,
) -> Result<Option<CatalogPublication>, PersistenceError> {
    check_origin(connection, origin)?;
    connection
        .query_row(
            "SELECT c.package_id,c.game_pack_id,c.game_pack_version,c.manifest_sha256,
                    c.manifest_size_bytes,c.minimum_studio_version
             FROM catalog_versions c JOIN catalog_source s ON s.singleton=1
             WHERE s.origin=?1 AND c.package_id=?2 AND c.status IN (0,1)
               AND c.manifest_sha256 IS NOT NULL",
            params![origin, package_id],
            |row| {
                Ok(CatalogPublication {
                    package_id: row.get(0)?,
                    game_pack_id: row.get(1)?,
                    game_pack_version: row.get(2)?,
                    manifest_sha256: row.get(3)?,
                    manifest_size_bytes: u64::from(row.get::<_, u32>(4)?),
                    minimum_studio_version: row.get(5)?,
                })
            },
        )
        .optional()
        .map_err(|source| PersistenceError::sql("read downloadable catalog package", source))
}

fn check_origin(connection: &Connection, requested: &str) -> Result<(), PersistenceError> {
    let origin: Option<String> = connection
        .query_row(
            "SELECT origin FROM catalog_source WHERE singleton=1",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|source| PersistenceError::sql("read local catalog source", source))?;
    if origin.is_some_and(|origin| origin != requested) {
        return Err(PersistenceError::CatalogOriginMismatch);
    }
    Ok(())
}

fn read_cursor(connection: &Connection, device: &str) -> Result<Option<String>, PersistenceError> {
    connection
        .query_row(
            "SELECT cursor FROM catalog_cursors WHERE device_id=?1",
            [device],
            |row| row.get(0),
        )
        .optional()
        .map_err(|source| PersistenceError::sql("read catalog cursor", source))
}

fn apply_change(
    connection: &Connection,
    change: &CatalogChange<'_>,
) -> Result<(), PersistenceError> {
    let (status, sha, size, minimum) = match change.action {
        CatalogAction::Published {
            sha256,
            size_bytes,
            minimum_studio_version,
        } => (
            0,
            Some(sha256),
            Some(i64::try_from(size_bytes).map_err(|_| PersistenceError::CatalogConflict)?),
            Some(minimum_studio_version),
        ),
        CatalogAction::Deprecated => (1, None, None, None),
        CatalogAction::Revoked => (2, None, None, None),
    };
    let parameters = params![
        change.package_id,
        change.game_pack_id,
        change.game_pack_version,
        status,
        sha,
        size,
        minimum
    ];
    // Existing local packs may predate the catalog. Check their immutable identity before binding a change.
    let cache_conflict: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM content_packages
            WHERE (package_id=?1 OR (game_pack_id=?2 AND game_pack_version=?3))
              AND (package_id<>?1 OR game_pack_id<>?2 OR game_pack_version<>?3
                   OR (?4 IS NOT NULL AND manifest_sha256<>?4)))",
            params![
                change.package_id,
                change.game_pack_id,
                change.game_pack_version,
                sha
            ],
            |row| row.get(0),
        )
        .map_err(|source| PersistenceError::sql("check cached package identity", source))?;
    if cache_conflict {
        return Err(PersistenceError::CatalogConflict);
    }
    let written = connection.execute(
        "INSERT INTO catalog_versions(package_id,game_pack_id,game_pack_version,status,manifest_sha256,manifest_size_bytes,minimum_studio_version)
         VALUES (?1,?2,?3,?4,?5,?6,?7)
         ON CONFLICT(package_id) DO UPDATE SET
            status=max(catalog_versions.status,excluded.status),
            manifest_sha256=coalesce(catalog_versions.manifest_sha256,excluded.manifest_sha256),
            manifest_size_bytes=coalesce(catalog_versions.manifest_size_bytes,excluded.manifest_size_bytes),
            minimum_studio_version=coalesce(catalog_versions.minimum_studio_version,excluded.minimum_studio_version)
         WHERE catalog_versions.game_pack_id=excluded.game_pack_id
           AND catalog_versions.game_pack_version=excluded.game_pack_version
           AND (catalog_versions.manifest_sha256 IS NULL OR excluded.manifest_sha256 IS NULL
             OR (catalog_versions.manifest_sha256=excluded.manifest_sha256
               AND catalog_versions.manifest_size_bytes=excluded.manifest_size_bytes
               AND catalog_versions.minimum_studio_version=excluded.minimum_studio_version))",
        parameters,
    ).map_err(|source| PersistenceError::sql("apply catalog package change", source))?;
    if written == 0 {
        return Err(PersistenceError::CatalogConflict);
    }
    connection
        .execute(
            "UPDATE content_packages SET status='revoked' WHERE package_id=?1 AND status<>'revoked'
           AND EXISTS(SELECT 1 FROM catalog_versions WHERE package_id=?1 AND status=2)",
            [change.package_id],
        )
        .map_err(|source| PersistenceError::sql("revoke cached package", source))?;
    connection
        .execute(
            "UPDATE app_settings SET selected_package_id=NULL WHERE selected_package_id=?1
           AND EXISTS(SELECT 1 FROM catalog_versions WHERE package_id=?1 AND status=2)",
            [change.package_id],
        )
        .map_err(|source| PersistenceError::sql("clear revoked package selection", source))?;
    Ok(())
}

pub(crate) fn check_package_install(
    connection: &Connection,
    package: &PackageCacheInput<'_>,
) -> Result<(), PersistenceError> {
    let conflict: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM catalog_versions
         WHERE (package_id=?1 OR (game_pack_id=?2 AND game_pack_version=?3))
           AND (status=2 OR package_id<>?1 OR game_pack_id<>?2 OR game_pack_version<>?3
                OR (manifest_sha256 IS NOT NULL AND manifest_sha256<>?4)))",
            params![
                package.package_id,
                package.game_pack_id,
                package.game_pack_version,
                package.manifest_sha256
            ],
            |row| row.get(0),
        )
        .map_err(|source| {
            PersistenceError::sql("check catalog before installing package", source)
        })?;
    if conflict {
        Err(PersistenceError::CachedPackageConflict)
    } else {
        Ok(())
    }
}
