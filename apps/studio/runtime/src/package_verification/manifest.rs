//! Typed `content-package-manifest` v1. Parsing enforces the schema rules; cross-field
//! consistency that the schema cannot express is checked separately in step 8.

use super::version::StudioVersion;
use live_quiz_connector_core::UtcTimestamp;
use serde::Deserialize;

const MAX_OPAQUE_ID_CHARS: usize = 256;
const MAX_TITLE_CHARS: usize = 200;
const MAX_CATEGORY_TITLE_CHARS: usize = 120;
const MAX_QUESTIONS: u32 = 500;
const MAX_TOTAL_SIZE_BYTES: u64 = 1 << 30;
const MAX_FILES: usize = 2000;
const MAX_FILE_SIZE_BYTES: u64 = 100 * 1024 * 1024;
const MAX_PATH_CHARS: usize = 200;
const MAX_KEY_ID_CHARS: usize = 64;
const SIGNATURE_VALUE_CHARS: usize = 86;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileRole {
    Questions,
    Image,
    Audio,
    Theme,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum MediaType {
    #[serde(rename = "application/json")]
    Json,
    #[serde(rename = "image/png")]
    Png,
    #[serde(rename = "image/jpeg")]
    Jpeg,
    #[serde(rename = "image/webp")]
    Webp,
    #[serde(rename = "audio/mpeg")]
    Mpeg,
    #[serde(rename = "audio/ogg")]
    Ogg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessTier {
    Free,
    Premium,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageFile {
    pub path: String,
    pub role: FileRole,
    #[serde(default, deserialize_with = "present_value")]
    pub asset_id: Option<String>,
    pub media_type: MediaType,
    pub size_bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Category {
    pub category_id: String,
    pub title: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageSignature {
    pub algorithm: String,
    pub key_id: String,
    pub canonicalization: String,
    pub value: String,
}

/// A manifest whose every field satisfies `content-package-manifest` v1.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageManifest {
    pub schema_version: u8,
    pub package_id: String,
    pub game_pack_id: String,
    pub game_pack_version: String,
    pub title: String,
    pub category: Category,
    pub published_at: UtcTimestamp,
    pub minimum_studio_version: String,
    pub content_schema_version: u8,
    pub question_count: u32,
    pub total_size_bytes: u64,
    pub files: Vec<PackageFile>,
    pub signature: PackageSignature,
    #[serde(default, deserialize_with = "present_value")]
    pub access_tier: Option<AccessTier>,
}

/// An optional field may be absent but never `null`: the schema types it as a string, and
/// reading `null` as absent would turn a signed `premium` slot into the `free` default.
pub(crate) fn present_value<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

impl PackageManifest {
    /// Parse UTF-8 JSON and apply the schema rules; `None` means `manifest_invalid`.
    pub(super) fn parse(bytes: &[u8]) -> Option<Self> {
        let manifest: Self = serde_json::from_slice(bytes).ok()?;
        manifest.satisfies_schema().then_some(manifest)
    }

    pub fn access_tier(&self) -> AccessTier {
        self.access_tier.unwrap_or(AccessTier::Free)
    }

    pub fn questions_file(&self) -> Option<&PackageFile> {
        self.files
            .iter()
            .find(|file| file.role == FileRole::Questions)
    }

    fn satisfies_schema(&self) -> bool {
        let questions_files = self
            .files
            .iter()
            .filter(|file| file.role == FileRole::Questions)
            .count();
        self.schema_version == 1
            && is_opaque_id(&self.package_id)
            && is_opaque_id(&self.game_pack_id)
            && StudioVersion::parse(&self.game_pack_version).is_some()
            && has_chars(&self.title, MAX_TITLE_CHARS)
            && is_opaque_id(&self.category.category_id)
            && has_chars(&self.category.title, MAX_CATEGORY_TITLE_CHARS)
            && StudioVersion::parse(&self.minimum_studio_version).is_some()
            && self.content_schema_version == 1
            && (1..=MAX_QUESTIONS).contains(&self.question_count)
            && (1..=MAX_TOTAL_SIZE_BYTES).contains(&self.total_size_bytes)
            && (1..=MAX_FILES).contains(&self.files.len())
            && questions_files == 1
            && self.files.iter().all(PackageFile::satisfies_schema)
            && self.signature.satisfies_schema()
    }
}

impl PackageFile {
    fn satisfies_schema(&self) -> bool {
        is_package_path(&self.path)
            && self.asset_id.as_deref().is_none_or(is_opaque_id)
            && (1..=MAX_FILE_SIZE_BYTES).contains(&self.size_bytes)
            && is_sha256_hex(&self.sha256)
            && self.role_matches_media_and_asset()
    }

    fn role_matches_media_and_asset(&self) -> bool {
        use MediaType::{Jpeg, Json, Mpeg, Ogg, Png, Webp};
        match self.role {
            FileRole::Questions => self.media_type == Json && self.asset_id.is_none(),
            FileRole::Image => {
                matches!(self.media_type, Png | Jpeg | Webp) && self.asset_id.is_some()
            }
            FileRole::Audio => matches!(self.media_type, Mpeg | Ogg) && self.asset_id.is_some(),
            FileRole::Theme => self.media_type == Json && self.asset_id.is_some(),
        }
    }
}

impl PackageSignature {
    fn satisfies_schema(&self) -> bool {
        self.algorithm == "ed25519"
            && self.canonicalization == "jcs-rfc8785"
            && is_key_id(&self.key_id)
            && self.value.len() == SIGNATURE_VALUE_CHARS
            && self
                .value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
    }
}

pub(crate) fn is_opaque_id(value: &str) -> bool {
    has_chars(value, MAX_OPAQUE_ID_CHARS)
}

/// JSON Schema `minLength: 1` / `maxLength` count Unicode code points.
fn has_chars(value: &str, max_chars: usize) -> bool {
    (1..=max_chars).contains(&value.chars().count())
}

pub(crate) fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// `^[a-z0-9]+(-[a-z0-9]+)*$`, at most 64 characters.
fn is_key_id(value: &str) -> bool {
    value.len() <= MAX_KEY_ID_CHARS && value.split('-').all(is_lower_alphanumeric)
}

/// `^[a-z0-9]+([._-][a-z0-9]+)*(/[a-z0-9]+([._-][a-z0-9]+)*)*$`, at most 200 characters.
fn is_package_path(value: &str) -> bool {
    value.len() <= MAX_PATH_CHARS
        && value
            .split('/')
            .all(|segment| segment.split(['.', '_', '-']).all(is_lower_alphanumeric))
}

fn is_lower_alphanumeric(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|byte| matches!(byte, b'a'..=b'z' | b'0'..=b'9'))
}
