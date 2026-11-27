//! Verify and activate a downloaded package on the local persistence worker.

use crate::package_verification::{MediaType, RejectReason, VerificationContext, verify_package};
use live_quiz_persistence_sqlite::{
    LocalDatabase, PersistenceError,
    package_cache::{CachePackageOutcome, PackageAsset, PackageCacheInput},
};
use std::{collections::BTreeMap, fmt};

#[derive(Debug)]
pub enum PackageCacheError {
    Verification(RejectReason),
    Persistence(PersistenceError),
}

impl fmt::Display for PackageCacheError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Verification(reason) => write!(f, "reject downloaded package: {reason}"),
            Self::Persistence(error) => write!(f, "cache verified package: {error}"),
        }
    }
}

impl std::error::Error for PackageCacheError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Verification(reason) => Some(reason),
            Self::Persistence(error) => Some(error),
        }
    }
}

/// The same immutable byte buffers are used for verification and persistence.
/// Run this blocking operation outside the async executor.
pub fn verify_and_cache_package(
    database: &mut LocalDatabase,
    manifest_bytes: &[u8],
    files: &BTreeMap<String, Vec<u8>>,
    context: VerificationContext<'_>,
) -> Result<CachePackageOutcome, PackageCacheError> {
    let verified =
        verify_package(manifest_bytes, files, context).map_err(PackageCacheError::Verification)?;
    let manifest = verified.manifest();
    let manifest_json = std::str::from_utf8(manifest_bytes)
        .map_err(|_| PackageCacheError::Verification(RejectReason::ManifestInvalid))?;
    let mut assets = Vec::new();
    for file in &manifest.files {
        if let Some(asset_id) = &file.asset_id {
            let bytes = files
                .get(&file.path)
                .ok_or(PackageCacheError::Verification(RejectReason::FileMissing))?;
            assets.push(PackageAsset {
                asset_id,
                sha256: &file.sha256,
                media_type: mime(file.media_type),
                bytes,
            });
        }
    }

    database
        .cache_package(PackageCacheInput {
            package_id: &manifest.package_id,
            game_pack_id: &manifest.game_pack_id,
            game_pack_version: &manifest.game_pack_version,
            manifest_json,
            manifest_sha256: &context.published.manifest_sha256,
            title: &manifest.title,
            category_id: &manifest.category.category_id,
            questions: verified.questions(),
            assets: &assets,
        })
        .map_err(PackageCacheError::Persistence)
}

fn mime(media_type: MediaType) -> &'static str {
    match media_type {
        MediaType::Json => "application/json",
        MediaType::Png => "image/png",
        MediaType::Jpeg => "image/jpeg",
        MediaType::Webp => "image/webp",
        MediaType::Mpeg => "audio/mpeg",
        MediaType::Ogg => "audio/ogg",
    }
}
