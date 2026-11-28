//! Native installation of an exact Cloud catalog package into the local cache.

use super::{DownloadError, PackageDownloadClient};
use crate::{
    device_activation::DeviceCredentials,
    package_cache::{PackageCacheError, cache_staged_package, staged_path},
    package_verification::{
        PublishedPackage, StudioVersion, TrustedSigningKeys, VerificationContext,
    },
};
use live_quiz_persistence_sqlite::{
    LocalDatabase, PersistenceError, package_cache::CachePackageOutcome,
};
use std::{
    collections::HashSet,
    fmt,
    fs::{self, File, Metadata, OpenOptions},
    io,
    path::{Path, PathBuf},
    sync::Arc,
};
use tokio::{
    sync::oneshot,
    task::{JoinError, spawn_blocking},
};

#[derive(Debug, Clone)]
pub struct InstallRequest {
    pub data_dir: PathBuf,
    pub package_id: String,
    pub studio_version: StudioVersion,
    pub trusted_keys: TrustedSigningKeys,
}

#[derive(Debug)]
pub struct InstallReport {
    pub cache: CachePackageOutcome,
    pub cleanup: Result<(), DownloadError>,
}

#[derive(Debug)]
pub enum InstallError {
    Unavailable,
    Busy,
    Cancelled,
    Download(DownloadError),
    Persistence(PersistenceError),
    Cache(PackageCacheError),
    Worker(JoinError),
}

impl fmt::Display for InstallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => f.write_str("package is unavailable in the synced catalog"),
            Self::Busy => f.write_str("another package installation is in progress"),
            Self::Cancelled => f.write_str("package installation cancelled"),
            Self::Download(error) => error.fmt(f),
            Self::Persistence(error) => error.fmt(f),
            Self::Cache(error) => error.fmt(f),
            Self::Worker(error) => write!(f, "package install worker failed: {error}"),
        }
    }
}

impl std::error::Error for InstallError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unavailable | Self::Busy | Self::Cancelled => None,
            Self::Download(error) => Some(error),
            Self::Persistence(error) => Some(error),
            Self::Cache(error) => Some(error),
            Self::Worker(error) => Some(error),
        }
    }
}

impl PackageDownloadClient {
    /// The native caller supplies the credential and trust configuration for this Cloud origin.
    /// Dropping this future stops installation at the next safe file boundary.
    pub async fn install_catalog_package(
        &self,
        credentials: impl Into<Arc<DeviceCredentials>>,
        request: InstallRequest,
    ) -> Result<InstallReport, InstallError> {
        let client = self.clone();
        let credentials = credentials.into();
        let (_caller, mut cancellation) = oneshot::channel();
        tokio::spawn(async move {
            client
                .install(&credentials, request, &mut cancellation)
                .await
        })
        .await
        .map_err(InstallError::Worker)?
    }

    async fn install(
        &self,
        credentials: &DeviceCredentials,
        request: InstallRequest,
        cancellation: &mut oneshot::Receiver<()>,
    ) -> Result<InstallReport, InstallError> {
        let origin = self.origin.origin().ascii_serialization();
        let database_path = request.data_dir.join("local.sqlite");
        let read_path = database_path.clone();
        let read_origin = origin.clone();
        let root = request.data_dir.join("package-downloads");
        let (published, lease) = spawn_blocking(move || {
            let entry = LocalDatabase::open(read_path)
                .and_then(|db| db.downloadable_catalog_package(&read_origin, &request.package_id))
                .map_err(InstallError::Persistence)?
                .ok_or(InstallError::Unavailable)?;
            let lease = StagingLease::acquire(root)?;
            Ok((
                PublishedPackage {
                    package_id: entry.package_id,
                    game_pack_id: entry.game_pack_id,
                    game_pack_version: entry.game_pack_version,
                    manifest_sha256: entry.manifest_sha256,
                    manifest_size_bytes: entry.manifest_size_bytes,
                    minimum_studio_version: entry.minimum_studio_version,
                },
                lease,
            ))
        })
        .await
        .map_err(InstallError::Worker)??;

        require_caller(cancellation)?;
        let downloaded = self
            .download_manifest(
                credentials,
                VerificationContext {
                    published: &published,
                    trusted_keys: &request.trusted_keys,
                    studio_version: request.studio_version,
                },
            )
            .await
            .map_err(InstallError::Download)?;
        // The downloader has validated the digest before it is used as a directory name.
        let stage = lease.root.join(&published.manifest_sha256);
        let prepare = stage.clone();
        spawn_blocking(move || ensure_directory(&prepare))
            .await
            .map_err(InstallError::Worker)?
            .map_err(InstallError::Download)?;

        let mut paths = HashSet::new();
        for file in &downloaded.manifest().files {
            require_caller(cancellation)?;
            let path = staged_path(&stage, file);
            if paths.insert(path.clone()) {
                let scratch = spawn_blocking(move || open_staged_file(&path))
                    .await
                    .map_err(InstallError::Worker)?
                    .map_err(InstallError::Download)?;
                self.download_file(
                    credentials,
                    &downloaded,
                    &file.path,
                    &mut tokio::fs::File::from_std(scratch),
                )
                .await
                .map_err(InstallError::Download)?;
            }
        }

        require_caller(cancellation)?;
        spawn_blocking(move || {
            let _lease = lease;
            let mut database =
                LocalDatabase::open(database_path).map_err(InstallError::Persistence)?;
            let cache = cache_staged_package(
                &mut database,
                &origin,
                &downloaded,
                &published.manifest_sha256,
                &stage,
            )
            .map_err(InstallError::Cache)?;
            Ok(InstallReport {
                cache,
                cleanup: remove_staged_files(&stage, paths),
            })
        })
        .await
        .map_err(InstallError::Worker)?
    }
}

fn require_caller(cancellation: &mut oneshot::Receiver<()>) -> Result<(), InstallError> {
    match cancellation.try_recv() {
        Err(oneshot::error::TryRecvError::Empty) => Ok(()),
        _ => Err(InstallError::Cancelled),
    }
}

struct StagingLease {
    root: PathBuf,
    _file: File,
}

impl StagingLease {
    fn acquire(root: PathBuf) -> Result<Self, InstallError> {
        ensure_directory(&root).map_err(InstallError::Download)?;
        let file = open_staged_file(&root.join("install.guard")).map_err(InstallError::Download)?;
        match fs2::FileExt::try_lock_exclusive(&file) {
            Ok(()) => Ok(Self { root, _file: file }),
            Err(source) if source.raw_os_error() == fs2::lock_contended_error().raw_os_error() => {
                Err(InstallError::Busy)
            }
            Err(source) => Err(InstallError::Download(scratch_error(
                "lock package staging directory",
            )(source))),
        }
    }
}

fn scratch_error(operation: &'static str) -> impl FnOnce(io::Error) -> DownloadError {
    move |source| DownloadError::Scratch { operation, source }
}

fn is_redirected(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    metadata.file_type().is_symlink()
}

fn ensure_directory(path: &Path) -> Result<(), DownloadError> {
    let failure = scratch_error("prepare package staging directory");
    match fs::create_dir(path) {
        Ok(()) => Ok(()),
        Err(source) if source.kind() == io::ErrorKind::AlreadyExists => {
            let metadata = fs::symlink_metadata(path)
                .map_err(scratch_error("inspect package staging directory"))?;
            if metadata.is_dir() && !is_redirected(&metadata) {
                Ok(())
            } else {
                Err(failure(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "expected an ordinary directory",
                )))
            }
        }
        Err(source) => Err(failure(source)),
    }
}

fn open_staged_file(path: &Path) -> Result<File, DownloadError> {
    let failure = scratch_error("open package staging file");
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() && !is_redirected(&metadata) => (),
        Ok(_) => {
            return Err(failure(io::Error::new(
                io::ErrorKind::InvalidData,
                "expected an ordinary file",
            )));
        }
        Err(source) if source.kind() == io::ErrorKind::NotFound => (),
        Err(source) => return Err(failure(source)),
    }
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
        .map_err(failure)
}

fn remove_staged_files(stage: &Path, paths: HashSet<PathBuf>) -> Result<(), DownloadError> {
    for path in paths {
        fs::remove_file(path).map_err(scratch_error("remove cached package staging file"))?;
    }
    fs::remove_dir(stage).map_err(scratch_error("remove cached package staging directory"))
}
