//! Content package verification before activation (Cloud Sync v1).
//!
//! The ten checks run in the fixed order of the contracts README so Rust, TypeScript and PHP
//! report the same first failure. Nothing is activated unless every check passes.

mod canonical_json;
mod content;
mod manifest;
mod version;

pub use manifest::{AccessTier, FileRole, MediaType, PackageFile, PackageManifest};
pub(crate) use manifest::{is_opaque_id, is_sha256_hex, present_value};
pub use version::StudioVersion;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use content::GamePackContent;
use live_quiz_domain::Question;
use ring::signature::{ED25519, UnparsedPublicKey};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fmt;

const ED25519_PUBLIC_KEY_BYTES: usize = 32;
const ED25519_SIGNATURE_BYTES: usize = 64;

/// The first failed check. `as_str` is the contract reason code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RejectReason {
    ManifestSizeMismatch,
    ManifestChecksumMismatch,
    ManifestInvalid,
    SignatureKeyUnknown,
    SignatureInvalid,
    PackageIdentityMismatch,
    StudioVersionTooOld,
    FileMissing,
    FileSizeMismatch,
    FileChecksumMismatch,
    ContentInvalid,
}

impl RejectReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ManifestSizeMismatch => "manifest_size_mismatch",
            Self::ManifestChecksumMismatch => "manifest_checksum_mismatch",
            Self::ManifestInvalid => "manifest_invalid",
            Self::SignatureKeyUnknown => "signature_key_unknown",
            Self::SignatureInvalid => "signature_invalid",
            Self::PackageIdentityMismatch => "package_identity_mismatch",
            Self::StudioVersionTooOld => "studio_version_too_old",
            Self::FileMissing => "file_missing",
            Self::FileSizeMismatch => "file_size_mismatch",
            Self::FileChecksumMismatch => "file_checksum_mismatch",
            Self::ContentInvalid => "content_invalid",
        }
    }
}

impl fmt::Display for RejectReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::error::Error for RejectReason {}

/// Fields of the `package_published` sync change the download must match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedPackage {
    pub package_id: String,
    pub game_pack_id: String,
    pub game_pack_version: String,
    pub manifest_sha256: String,
    pub manifest_size_bytes: u64,
    pub minimum_studio_version: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidPublicKey;

/// Ed25519 public keys bundled with Studio, by `key_id`. Never fetched from Cloud.
#[derive(Debug, Clone, Default)]
pub struct TrustedSigningKeys(BTreeMap<String, [u8; ED25519_PUBLIC_KEY_BYTES]>);

impl TrustedSigningKeys {
    /// Add a 32-byte key written as unpadded base64url.
    pub fn insert_base64url(&mut self, key_id: &str, key: &str) -> Result<(), InvalidPublicKey> {
        let bytes = URL_SAFE_NO_PAD.decode(key).map_err(|_| InvalidPublicKey)?;
        let key = bytes.try_into().map_err(|_| InvalidPublicKey)?;
        self.0.insert(key_id.to_owned(), key);
        Ok(())
    }

    fn get(&self, key_id: &str) -> Option<&[u8; ED25519_PUBLIC_KEY_BYTES]> {
        self.0.get(key_id)
    }
}

/// Downloaded bytes by manifest `path`.
pub trait PackageFiles {
    fn file(&self, path: &str) -> Option<&[u8]>;
}

impl PackageFiles for BTreeMap<String, Vec<u8>> {
    fn file(&self, path: &str) -> Option<&[u8]> {
        self.get(path).map(Vec::as_slice)
    }
}

/// A package that passed every check. Questions carry answers: native runtime only.
#[derive(Debug, Clone)]
pub struct VerifiedPackage {
    manifest: PackageManifest,
    questions: Vec<Question>,
}

impl VerifiedPackage {
    pub fn manifest(&self) -> &PackageManifest {
        &self.manifest
    }

    pub fn questions(&self) -> &[Question] {
        &self.questions
    }
}

#[derive(Debug, Clone, Copy)]
pub struct VerificationContext<'a> {
    pub published: &'a PublishedPackage,
    pub trusted_keys: &'a TrustedSigningKeys,
    pub studio_version: StudioVersion,
}

pub fn verify_package(
    manifest_bytes: &[u8],
    files: &impl PackageFiles,
    context: VerificationContext<'_>,
) -> Result<VerifiedPackage, RejectReason> {
    let manifest = verify_manifest(manifest_bytes, context)?;
    verify_files(&manifest, files)?;
    let questions = verify_content(&manifest, files)?;
    Ok(VerifiedPackage {
        manifest,
        questions,
    })
}

pub(crate) fn verify_manifest(
    manifest_bytes: &[u8],
    context: VerificationContext<'_>,
) -> Result<PackageManifest, RejectReason> {
    let published = context.published;
    if u64::try_from(manifest_bytes.len()).ok() != Some(published.manifest_size_bytes) {
        return Err(RejectReason::ManifestSizeMismatch);
    }
    if sha256_hex(manifest_bytes) != published.manifest_sha256 {
        return Err(RejectReason::ManifestChecksumMismatch);
    }
    let manifest = PackageManifest::parse(manifest_bytes).ok_or(RejectReason::ManifestInvalid)?;
    let public_key = context
        .trusted_keys
        .get(&manifest.signature.key_id)
        .ok_or(RejectReason::SignatureKeyUnknown)?;
    verify_signature(manifest_bytes, &manifest, public_key)?;
    if !has_published_identity(&manifest, published) {
        return Err(RejectReason::PackageIdentityMismatch);
    }
    let minimum = StudioVersion::parse(&manifest.minimum_studio_version)
        .ok_or(RejectReason::ManifestInvalid)?;
    if context.studio_version < minimum {
        return Err(RejectReason::StudioVersionTooOld);
    }
    if !is_consistent(&manifest) {
        return Err(RejectReason::ManifestInvalid);
    }
    Ok(manifest)
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// Step 5: Ed25519 over JCS of the manifest without `signature`.
fn verify_signature(
    manifest_bytes: &[u8],
    manifest: &PackageManifest,
    public_key: &[u8; ED25519_PUBLIC_KEY_BYTES],
) -> Result<(), RejectReason> {
    let mut unsigned: serde_json::Value =
        serde_json::from_slice(manifest_bytes).map_err(|_| RejectReason::ManifestInvalid)?;
    let members = unsigned
        .as_object_mut()
        .ok_or(RejectReason::ManifestInvalid)?;
    members.remove("signature");
    let signing_input =
        canonical_json::canonicalize(&unsigned).map_err(|_| RejectReason::SignatureInvalid)?;
    let signature = URL_SAFE_NO_PAD
        .decode(&manifest.signature.value)
        .ok()
        .filter(|bytes| bytes.len() == ED25519_SIGNATURE_BYTES)
        .ok_or(RejectReason::SignatureInvalid)?;
    UnparsedPublicKey::new(&ED25519, public_key)
        .verify(signing_input.as_bytes(), &signature)
        .map_err(|_| RejectReason::SignatureInvalid)
}

/// Step 6.
fn has_published_identity(manifest: &PackageManifest, published: &PublishedPackage) -> bool {
    manifest.package_id == published.package_id
        && manifest.game_pack_id == published.game_pack_id
        && manifest.game_pack_version == published.game_pack_version
        && manifest.minimum_studio_version == published.minimum_studio_version
}

/// Step 8: unique paths and asset IDs, and a total that matches the files.
fn is_consistent(manifest: &PackageManifest) -> bool {
    let mut paths = HashSet::new();
    let mut asset_ids = HashSet::new();
    let unique = manifest.files.iter().all(|file| {
        paths.insert(file.path.as_str())
            && file
                .asset_id
                .as_deref()
                .is_none_or(|asset_id| asset_ids.insert(asset_id))
    });
    let total = manifest
        .files
        .iter()
        .try_fold(0u64, |sum, file| sum.checked_add(file.size_bytes));
    unique && total == Some(manifest.total_size_bytes)
}

/// Step 9: every file present with the declared size and SHA-256.
fn verify_files(manifest: &PackageManifest, files: &impl PackageFiles) -> Result<(), RejectReason> {
    for file in &manifest.files {
        let bytes = files.file(&file.path).ok_or(RejectReason::FileMissing)?;
        if u64::try_from(bytes.len()).ok() != Some(file.size_bytes) {
            return Err(RejectReason::FileSizeMismatch);
        }
        if sha256_hex(bytes) != file.sha256 {
            return Err(RejectReason::FileChecksumMismatch);
        }
    }
    Ok(())
}

/// Step 10: the questions file belongs to this pack version and references only its images.
fn verify_content(
    manifest: &PackageManifest,
    files: &impl PackageFiles,
) -> Result<Vec<Question>, RejectReason> {
    let bytes = manifest
        .questions_file()
        .and_then(|file| files.file(&file.path))
        .ok_or(RejectReason::ContentInvalid)?;
    verify_questions(manifest, bytes)
}

pub(crate) fn verify_questions(
    manifest: &PackageManifest,
    bytes: &[u8],
) -> Result<Vec<Question>, RejectReason> {
    let content = GamePackContent::parse(bytes).ok_or(RejectReason::ContentInvalid)?;
    let image_assets: HashSet<&str> = manifest
        .files
        .iter()
        .filter(|file| file.role == FileRole::Image)
        .filter_map(|file| file.asset_id.as_deref())
        .collect();
    let matches_manifest = content.game_pack_id == manifest.game_pack_id
        && content.game_pack_version == manifest.game_pack_version
        && u32::try_from(content.questions.len()).ok() == Some(manifest.question_count)
        && content.questions.iter().all(|question| {
            question
                .image_asset_id()
                .is_none_or(|asset| image_assets.contains(asset.as_str()))
        });
    if matches_manifest {
        Ok(content.questions)
    } else {
        Err(RejectReason::ContentInvalid)
    }
}

#[cfg(test)]
mod tests;
