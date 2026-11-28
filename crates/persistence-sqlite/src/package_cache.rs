//! Transactional storage for packages verified by the embedding application.

use crate::{LocalDatabase, PersistenceError};
use live_quiz_domain::Question;
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};
use sha2::{Digest, Sha256};
use std::{borrow::Cow, fs::File, io::Read, path::Path};

const MAX_PACKAGE_FILE_BYTES: u64 = 100 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CachePackageOutcome {
    Cached,
    AlreadyCached,
}

enum ExistingPackage {
    Missing,
    Complete,
    MissingAssets,
}

pub struct PackageAsset<'a> {
    pub asset_id: &'a str,
    pub sha256: &'a str,
    pub media_type: &'a str,
    pub content: PackageAssetContent<'a>,
}

pub enum PackageAssetContent<'a> {
    Bytes(&'a [u8]),
    Staged { path: &'a Path, size_bytes: u64 },
}

impl std::fmt::Debug for PackageAssetContent<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let size_bytes = match self {
            Self::Bytes(bytes) => bytes.len() as u64,
            Self::Staged { size_bytes, .. } => *size_bytes,
        };
        f.debug_struct("PackageAssetContent")
            .field("size_bytes", &size_bytes)
            .finish_non_exhaustive()
    }
}

impl<'a> PackageAsset<'a> {
    fn read_content(&self) -> Result<Cow<'a, [u8]>, PersistenceError> {
        match self.content {
            PackageAssetContent::Bytes(bytes) => Ok(Cow::Borrowed(bytes)),
            PackageAssetContent::Staged { path, size_bytes } => {
                if size_bytes > MAX_PACKAGE_FILE_BYTES {
                    return Err(PersistenceError::InvalidCachedPackage);
                }
                let mut bytes = Vec::new();
                File::open(path)
                    .and_then(|file| file.take(size_bytes + 1).read_to_end(&mut bytes))
                    .map_err(|source| PersistenceError::Io {
                        operation: "read staged package asset",
                        source,
                    })?;
                if bytes.len() as u64 != size_bytes
                    || format!("{:x}", Sha256::digest(&bytes)) != self.sha256
                {
                    return Err(PersistenceError::InvalidCachedPackage);
                }
                Ok(Cow::Owned(bytes))
            }
        }
    }
}

impl std::fmt::Debug for PackageAsset<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PackageAsset")
            .field("asset_id", &self.asset_id)
            .field("sha256", &self.sha256)
            .field("media_type", &self.media_type)
            .finish_non_exhaustive()
    }
}

pub struct PackageCacheInput<'a> {
    pub package_id: &'a str,
    pub game_pack_id: &'a str,
    pub game_pack_version: &'a str,
    pub manifest_json: &'a str,
    pub manifest_sha256: &'a str,
    pub title: &'a str,
    pub category_id: &'a str,
    pub questions: &'a [Question],
    pub assets: &'a [PackageAsset<'a>],
}

impl std::fmt::Debug for PackageCacheInput<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PackageCacheInput")
            .field("package_id", &self.package_id)
            .field("game_pack_version", &self.game_pack_version)
            .finish_non_exhaustive()
    }
}

impl LocalDatabase {
    /// The caller verifies signatures and content before this blocking storage operation.
    pub fn cache_package(
        &mut self,
        package: PackageCacheInput<'_>,
    ) -> Result<CachePackageOutcome, PersistenceError> {
        self.cache_package_inner(package, None)
    }

    /// Recheck that the catalog still authorizes this exact manifest under the cache write lock.
    pub fn cache_catalog_package(
        &mut self,
        origin: &str,
        package: PackageCacheInput<'_>,
    ) -> Result<CachePackageOutcome, PersistenceError> {
        self.cache_package_inner(package, Some(origin))
    }

    fn cache_package_inner(
        &mut self,
        package: PackageCacheInput<'_>,
        catalog_origin: Option<&str>,
    ) -> Result<CachePackageOutcome, PersistenceError> {
        if !(1..=500).contains(&package.questions.len()) || package.assets.len() >= 2000 {
            return Err(PersistenceError::InvalidCachedPackage);
        }
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|source| PersistenceError::sql("begin package cache write", source))?;
        crate::catalog::check_package_install(&transaction, &package)?;
        if let Some(origin) = catalog_origin {
            let publication =
                crate::catalog::downloadable_package(&transaction, origin, package.package_id)?;
            if publication.is_none_or(|entry| entry.manifest_sha256 != package.manifest_sha256) {
                return Err(PersistenceError::GamePackUnavailable);
            }
        }
        match existing_package(&transaction, &package)? {
            ExistingPackage::Complete => return Ok(CachePackageOutcome::AlreadyCached),
            ExistingPackage::MissingAssets => {
                write_assets(&transaction, package.package_id, package.assets)?;
                transaction.execute(
                    "UPDATE content_packages SET status='ready' WHERE package_id=?1 AND status='downloading'",
                    [package.package_id],
                ).map_err(|source| PersistenceError::sql("restore package readiness", source))?;
            }
            ExistingPackage::Missing => write_package(&transaction, &package)?,
        }

        transaction
            .commit()
            .map_err(|source| PersistenceError::sql("commit verified package", source))?;
        Ok(CachePackageOutcome::Cached)
    }
}

fn write_package(
    transaction: &Transaction<'_>,
    package: &PackageCacheInput<'_>,
) -> Result<(), PersistenceError> {
    transaction
        .execute(
            "INSERT INTO content_packages
                (package_id,game_pack_id,game_pack_version,manifest_json,manifest_sha256,status)
             VALUES (?1,?2,?3,?4,?5,'ready')",
            params![
                package.package_id,
                package.game_pack_id,
                package.game_pack_version,
                package.manifest_json,
                package.manifest_sha256
            ],
        )
        .map_err(|source| PersistenceError::sql("cache signed package manifest", source))?;
    transaction
        .execute(
            "INSERT INTO game_packs (package_id,title,category_id) VALUES (?1,?2,?3)",
            params![package.package_id, package.title, package.category_id],
        )
        .map_err(|source| PersistenceError::sql("cache game pack metadata", source))?;
    write_questions(transaction, package.package_id, package.questions)?;
    write_assets(transaction, package.package_id, package.assets)
}

fn existing_package(
    transaction: &Transaction<'_>,
    package: &PackageCacheInput<'_>,
) -> Result<ExistingPackage, PersistenceError> {
    let questions = u32::try_from(package.questions.len())
        .map_err(|_| PersistenceError::InvalidCachedPackage)?;
    let assets =
        u32::try_from(package.assets.len()).map_err(|_| PersistenceError::InvalidCachedPackage)?;
    let existing = transaction.query_row(
        "SELECT p.package_id=?1 AND p.game_pack_id=?2 AND p.game_pack_version=?3
                AND p.manifest_json=?4 AND p.manifest_sha256=?5
                AND EXISTS(SELECT 1 FROM game_packs g WHERE g.package_id=p.package_id AND g.title=?6 AND g.category_id=?7)
                AND (SELECT count(*) FROM questions q WHERE q.package_id=p.package_id)=?8,
                p.status, (SELECT count(*) FROM package_assets a WHERE a.package_id=p.package_id)
         FROM content_packages p
         WHERE p.package_id=?1 OR (p.game_pack_id=?2 AND p.game_pack_version=?3)",
        params![package.package_id, package.game_pack_id, package.game_pack_version,
            package.manifest_json, package.manifest_sha256, package.title, package.category_id,
            questions],
        |row| Ok((row.get::<_, bool>(0)?, row.get::<_, String>(1)?, row.get::<_, u32>(2)?)),
    ).optional().map_err(|source| PersistenceError::sql("check existing cached package", source))?;
    match existing
        .as_ref()
        .map(|(same, status, assets)| (*same, status.as_str(), *assets))
    {
        None => Ok(ExistingPackage::Missing),
        Some((true, "ready" | "deprecated", count)) if count == assets => {
            Ok(ExistingPackage::Complete)
        }
        // Rolling back migration 7 discards assets and disables ready packages that used them.
        Some((true, "downloading" | "deprecated", 0)) if assets > 0 => {
            Ok(ExistingPackage::MissingAssets)
        }
        _ => Err(PersistenceError::CachedPackageConflict),
    }
}

fn write_questions(
    transaction: &Transaction<'_>,
    package_id: &str,
    questions: &[Question],
) -> Result<(), PersistenceError> {
    let mut insert = transaction.prepare(
        "INSERT INTO questions (package_id,question_id,position,question_json) VALUES (?1,?2,?3,?4)",
    ).map_err(|source| PersistenceError::sql("prepare package question storage", source))?;
    for (offset, question) in questions.iter().enumerate() {
        let position =
            u32::try_from(offset + 1).map_err(|_| PersistenceError::InvalidCachedPackage)?;
        let question_json =
            serde_json::to_string(question).map_err(|source| PersistenceError::Serialization {
                operation: "encode verified package question",
                source,
            })?;
        insert
            .execute(params![
                package_id,
                question.id().as_str(),
                position,
                question_json
            ])
            .map_err(|source| PersistenceError::sql("cache verified question", source))?;
    }
    Ok(())
}

fn write_assets(
    transaction: &Transaction<'_>,
    package_id: &str,
    assets: &[PackageAsset<'_>],
) -> Result<(), PersistenceError> {
    let mut insert = transaction.prepare(
        "INSERT INTO package_assets (package_id,asset_id,sha256,media_type,content) VALUES (?1,?2,?3,?4,?5)",
    ).map_err(|source| PersistenceError::sql("prepare package asset storage", source))?;
    for asset in assets {
        let bytes = asset.read_content()?;
        insert
            .execute(params![
                package_id,
                asset.asset_id,
                asset.sha256,
                asset.media_type,
                bytes.as_ref()
            ])
            .map_err(|source| PersistenceError::sql("cache verified package asset", source))?;
    }
    Ok(())
}
