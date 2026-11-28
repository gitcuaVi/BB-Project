//! Verify and activate a downloaded package on the local persistence worker.

use crate::{
    package_download::DownloadedManifest,
    package_verification::{
        MediaType, PackageFile, PackageManifest, RejectReason, VerificationContext, sha256_hex,
        verify_package, verify_questions,
    },
};
use live_quiz_domain::Question;
use live_quiz_persistence_sqlite::{
    LocalDatabase, PersistenceError,
    package_cache::{CachePackageOutcome, PackageAsset, PackageAssetContent, PackageCacheInput},
};
use std::{
    collections::BTreeMap,
    fmt,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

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
                content: PackageAssetContent::Bytes(bytes),
            });
        }
    }

    database
        .cache_package(cache_input(
            manifest,
            manifest_bytes,
            &context.published.manifest_sha256,
            verified.questions(),
            &assets,
        )?)
        .map_err(PackageCacheError::Persistence)
}

pub(crate) fn staged_path(stage: &Path, file: &PackageFile) -> PathBuf {
    stage.join(format!("{}-{}.part", file.sha256, file.size_bytes))
}

pub(crate) fn cache_staged_package(
    database: &mut LocalDatabase,
    origin: &str,
    downloaded: &DownloadedManifest,
    manifest_sha256: &str,
    stage: &Path,
) -> Result<CachePackageOutcome, PackageCacheError> {
    let manifest = downloaded.manifest();
    let file = manifest
        .questions_file()
        .ok_or(PackageCacheError::Verification(
            RejectReason::ContentInvalid,
        ))?;
    let questions = read_staged_questions(stage, file, manifest)?;
    let paths: Vec<_> = manifest
        .files
        .iter()
        .map(|file| staged_path(stage, file))
        .collect();
    let assets: Vec<_> = manifest
        .files
        .iter()
        .zip(&paths)
        .filter_map(|(file, path)| {
            Some(PackageAsset {
                asset_id: file.asset_id.as_deref()?,
                sha256: &file.sha256,
                media_type: mime(file.media_type),
                content: PackageAssetContent::Staged {
                    path,
                    size_bytes: file.size_bytes,
                },
            })
        })
        .collect();
    database
        .cache_catalog_package(
            origin,
            cache_input(
                manifest,
                downloaded.bytes(),
                manifest_sha256,
                &questions,
                &assets,
            )?,
        )
        .map_err(PackageCacheError::Persistence)
}

fn read_staged_questions(
    stage: &Path,
    file: &PackageFile,
    manifest: &PackageManifest,
) -> Result<Vec<Question>, PackageCacheError> {
    let mut bytes = Vec::new();
    File::open(staged_path(stage, file))
        .and_then(|input| input.take(file.size_bytes + 1).read_to_end(&mut bytes))
        .map_err(|source| {
            PackageCacheError::Persistence(PersistenceError::Io {
                operation: "read staged package questions",
                source,
            })
        })?;
    if bytes.len() as u64 != file.size_bytes {
        return Err(PackageCacheError::Verification(
            RejectReason::FileSizeMismatch,
        ));
    }
    if sha256_hex(&bytes) != file.sha256 {
        return Err(PackageCacheError::Verification(
            RejectReason::FileChecksumMismatch,
        ));
    }
    verify_questions(manifest, &bytes).map_err(PackageCacheError::Verification)
}

fn cache_input<'a>(
    manifest: &'a PackageManifest,
    manifest_bytes: &'a [u8],
    manifest_sha256: &'a str,
    questions: &'a [Question],
    assets: &'a [PackageAsset<'a>],
) -> Result<PackageCacheInput<'a>, PackageCacheError> {
    let manifest_json = std::str::from_utf8(manifest_bytes)
        .map_err(|_| PackageCacheError::Verification(RejectReason::ManifestInvalid))?;
    Ok(PackageCacheInput {
        package_id: &manifest.package_id,
        game_pack_id: &manifest.game_pack_id,
        game_pack_version: &manifest.game_pack_version,
        manifest_json,
        manifest_sha256,
        title: &manifest.title,
        category_id: &manifest.category.category_id,
        questions,
        assets,
    })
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
