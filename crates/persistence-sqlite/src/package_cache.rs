//! Transactional storage for packages verified by the embedding application.

use crate::{LocalDatabase, PersistenceError};
use live_quiz_domain::Question;
use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params};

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
    pub bytes: &'a [u8],
}

impl std::fmt::Debug for PackageAsset<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PackageAsset")
            .field("asset_id", &self.asset_id)
            .field("sha256", &self.sha256)
            .field("media_type", &self.media_type)
            .field("size", &self.bytes.len())
            .finish()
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
        if !(1..=500).contains(&package.questions.len()) || package.assets.len() >= 2000 {
            return Err(PersistenceError::InvalidCachedPackage);
        }
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|source| PersistenceError::sql("begin package cache write", source))?;
        crate::catalog::check_package_install(&transaction, &package)?;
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
        insert
            .execute(params![
                package_id,
                asset.asset_id,
                asset.sha256,
                asset.media_type,
                asset.bytes
            ])
            .map_err(|source| PersistenceError::sql("cache verified package asset", source))?;
    }
    Ok(())
}
