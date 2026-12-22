//! Installs a signed sample question pack into the Studio **Simulator** profile, so a developer
//! can start a test session and play rounds locally without running the Cloud.
//!
//! The pack goes through the same verification and cache as a pack downloaded from the Cloud
//! (`verify_and_cache_package`): manifest hash, Ed25519 signature over the JCS manifest, file
//! hashes and question rules. It is the contract fixture `valid-package-activates`, trusted only
//! by the public key that ships inside that fixture. Nothing here changes which keys the Studio
//! app trusts, and the Live profile is never touched.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use live_quiz_persistence_sqlite::{
    LocalDatabase, PersistenceError, package_cache::CachePackageOutcome,
};
use live_quiz_studio_runtime::{
    StudioMode,
    package_cache::{PackageCacheError, verify_and_cache_package},
    package_verification::{
        PublishedPackage, StudioVersion, TrustedSigningKeys, VerificationContext,
    },
};
use std::{
    collections::BTreeMap,
    fmt,
    fs::OpenOptions,
    path::{Path, PathBuf},
};

const SAMPLE_PACK: &str = include_str!(
    "../../../contracts/fixtures/scenarios/package-verification/valid-package-activates.json"
);

/// What was installed, for the person running the tool.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledSample {
    pub database: PathBuf,
    pub package_id: String,
    pub title: String,
    pub version: String,
    pub was_already_installed: bool,
}

#[derive(Debug)]
pub enum DevPackError {
    /// The Studio is running on this profile and holds its database.
    StudioRunning,
    Io(std::io::Error),
    /// The embedded sample does not have the expected shape.
    Sample(&'static str),
    Verification(PackageCacheError),
    Storage(PersistenceError),
}

impl fmt::Display for DevPackError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StudioRunning => out
                .write_str("Studio đang chạy với hồ sơ Simulator. Hãy thoát Studio rồi chạy lại."),
            Self::Io(error) => write!(out, "không truy cập được thư mục dữ liệu: {error}"),
            Self::Sample(field) => write!(out, "bộ câu hỏi mẫu không hợp lệ: {field}"),
            Self::Verification(error) => {
                write!(out, "bộ câu hỏi mẫu không qua kiểm tra: {error:?}")
            }
            Self::Storage(error) => write!(out, "không ghi được cơ sở dữ liệu: {error}"),
        }
    }
}

impl std::error::Error for DevPackError {}

impl From<std::io::Error> for DevPackError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<PersistenceError> for DevPackError {
    fn from(error: PersistenceError) -> Self {
        Self::Storage(error)
    }
}

/// The Studio data root on Windows: `%LOCALAPPDATA%\com.livequizstudio.desktop`.
pub fn default_data_root() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .map(|base| PathBuf::from(base).join("com.livequizstudio.desktop"))
}

/// Verifies the sample pack, caches it in the Simulator profile under `data_root` and selects
/// it. Running it again keeps the cached pack and selects it again.
pub fn install_sample_pack(data_root: &Path) -> Result<InstalledSample, DevPackError> {
    let data_dir = StudioMode::Simulator.data_dir(data_root);
    std::fs::create_dir_all(&data_dir)?;
    // The same lease the Studio runtime takes, so the tool never writes under a running Studio.
    let lease = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(data_dir.join("runtime.guard"))?;
    if fs2::FileExt::try_lock_exclusive(&lease).is_err() {
        return Err(DevPackError::StudioRunning);
    }
    let sample = Sample::parse(SAMPLE_PACK)?;
    let database_path = data_dir.join("local.sqlite");
    let mut database = LocalDatabase::open(&database_path)?;
    let outcome = sample.cache(&mut database)?;
    let selected = database.select_installed_pack(&sample.published.package_id)?;
    Ok(InstalledSample {
        database: database_path,
        package_id: selected.package_id,
        title: selected.title,
        version: selected.version,
        was_already_installed: outcome == CachePackageOutcome::AlreadyCached,
    })
}

struct Sample {
    manifest: String,
    files: BTreeMap<String, Vec<u8>>,
    published: PublishedPackage,
    keys: TrustedSigningKeys,
    studio_version: StudioVersion,
}

fn text(value: &serde_json::Value, key: &'static str) -> Result<String, DevPackError> {
    value[key]
        .as_str()
        .map(str::to_owned)
        .ok_or(DevPackError::Sample(key))
}

impl Sample {
    fn parse(source: &str) -> Result<Self, DevPackError> {
        let fixture: serde_json::Value =
            serde_json::from_str(source).map_err(|_| DevPackError::Sample("json"))?;
        let change = &fixture["published_change"];
        let mut keys = TrustedSigningKeys::default();
        let public_keys = fixture["trusted_public_keys"]
            .as_object()
            .ok_or(DevPackError::Sample("trusted_public_keys"))?;
        for (id, key) in public_keys {
            let key = key
                .as_str()
                .ok_or(DevPackError::Sample("trusted_public_keys"))?;
            keys.insert_base64url(id, key)
                .map_err(|_| DevPackError::Sample("trusted_public_keys"))?;
        }
        let files = fixture["files"]
            .as_array()
            .ok_or(DevPackError::Sample("files"))?
            .iter()
            .map(|file| {
                let content = STANDARD
                    .decode(text(file, "content_base64")?)
                    .map_err(|_| DevPackError::Sample("content_base64"))?;
                Ok((text(file, "path")?, content))
            })
            .collect::<Result<_, DevPackError>>()?;
        Ok(Self {
            manifest: text(&fixture, "manifest_text")?,
            files,
            keys,
            studio_version: StudioVersion::parse(&text(&fixture, "studio_version")?)
                .ok_or(DevPackError::Sample("studio_version"))?,
            published: PublishedPackage {
                package_id: text(change, "package_id")?,
                game_pack_id: text(change, "game_pack_id")?,
                game_pack_version: text(change, "game_pack_version")?,
                manifest_sha256: text(change, "manifest_sha256")?,
                manifest_size_bytes: change["manifest_size_bytes"]
                    .as_u64()
                    .ok_or(DevPackError::Sample("manifest_size_bytes"))?,
                minimum_studio_version: text(change, "minimum_studio_version")?,
            },
        })
    }

    fn cache(&self, database: &mut LocalDatabase) -> Result<CachePackageOutcome, DevPackError> {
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
        .map_err(DevPackError::Verification)
    }
}
