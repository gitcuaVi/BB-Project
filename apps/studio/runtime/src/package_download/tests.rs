use super::*;
use crate::package_verification::{PublishedPackage, StudioVersion, TrustedSigningKeys};
use axum::{Router, body::Body, http::HeaderMap, routing::get};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use install::{InstallError, InstallRequest};
use live_quiz_persistence_sqlite::{
    LocalDatabase, PersistenceError,
    catalog::{CatalogAction, CatalogChange, CatalogCommit, CatalogSource},
    package_cache::CachePackageOutcome,
};
use std::{collections::BTreeMap, error::Error, sync::Arc};
use tokio::{fs::OpenOptions, net::TcpListener, task::JoinHandle};

mod offline;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

struct Fixture {
    manifest: Vec<u8>,
    published: PublishedPackage,
    keys: TrustedSigningKeys,
    files: BTreeMap<String, Vec<u8>>,
}

impl Fixture {
    fn load() -> TestResult<Self> {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../contracts/fixtures/scenarios/package-verification/valid-package-activates.json"
        ))?;
        let text = |value: &serde_json::Value, key: &str| -> TestResult<String> {
            Ok(value[key].as_str().ok_or("invalid fixture")?.to_owned())
        };
        let change = &fixture["published_change"];
        let mut keys = TrustedSigningKeys::default();
        for (id, key) in fixture["trusted_public_keys"].as_object().ok_or("keys")? {
            keys.insert_base64url(id, key.as_str().ok_or("key")?)
                .map_err(|_| "key format")?;
        }
        Ok(Self {
            manifest: text(&fixture, "manifest_text")?.into_bytes(),
            published: PublishedPackage {
                package_id: text(change, "package_id")?,
                game_pack_id: text(change, "game_pack_id")?,
                game_pack_version: text(change, "game_pack_version")?,
                manifest_sha256: text(change, "manifest_sha256")?,
                manifest_size_bytes: change["manifest_size_bytes"]
                    .as_u64()
                    .ok_or("manifest size")?,
                minimum_studio_version: text(change, "minimum_studio_version")?,
            },
            keys,
            files: fixture["files"]
                .as_array()
                .ok_or("files")?
                .iter()
                .map(|file| {
                    Ok((
                        text(file, "path")?,
                        STANDARD.decode(text(file, "content_base64")?)?,
                    ))
                })
                .collect::<TestResult<_>>()?,
        })
    }

    fn context(&self) -> TestResult<VerificationContext<'_>> {
        Ok(VerificationContext {
            published: &self.published,
            trusted_keys: &self.keys,
            studio_version: StudioVersion::parse("2.0.0").ok_or("version")?,
        })
    }

    fn manifest_route(&self) -> Router {
        let bytes = self.manifest.clone();
        let tag = etag(&self.published.manifest_sha256);
        Router::new().route(
            "/v1/packages/{package_id}/manifest",
            get(move |headers: HeaderMap| async move {
                assert!(headers.contains_key(header::AUTHORIZATION));
                ([(header::ETAG, tag)], bytes)
            }),
        )
    }

    fn install_request(&self, data_dir: &std::path::Path) -> TestResult<InstallRequest> {
        Ok(InstallRequest {
            data_dir: data_dir.to_owned(),
            package_id: self.published.package_id.clone(),
            studio_version: self.context()?.studio_version,
            trusted_keys: self.keys.clone(),
        })
    }
}

fn commit_catalog_change(
    path: &std::path::Path,
    origin: &str,
    published: &PublishedPackage,
    revoke: bool,
) -> TestResult {
    LocalDatabase::open(path)?.commit_catalog_page(CatalogCommit {
        source: CatalogSource {
            origin,
            device_id: credentials()?.device_id(),
        },
        expected_cursor: revoke.then_some("published"),
        next_cursor: if revoke { "revoked" } else { "published" },
        changes: &[CatalogChange {
            package_id: &published.package_id,
            game_pack_id: &published.game_pack_id,
            game_pack_version: &published.game_pack_version,
            action: if revoke {
                CatalogAction::Revoked
            } else {
                CatalogAction::Published {
                    sha256: &published.manifest_sha256,
                    size_bytes: published.manifest_size_bytes,
                    minimum_studio_version: &published.minimum_studio_version,
                }
            },
        }],
    })?;
    Ok(())
}

pub(super) fn credentials() -> TestResult<DeviceCredentials> {
    let fixture: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../contracts/fixtures/device-token-response/valid/studio-scopes.json"
    ))?;
    Ok(DeviceCredentials::from_vault_bytes(&serde_json::to_vec(
        &fixture["message"],
    )?)?)
}

pub(super) struct Server {
    pub(super) origin: Url,
    task: JoinHandle<()>,
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub(super) async fn serve(router: Router) -> TestResult<Server> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let origin = Url::parse(&format!("http://{}", listener.local_addr()?))?;
    let task = tokio::spawn(async move {
        assert!(axum::serve(listener, router).await.is_ok());
    });
    Ok(Server { origin, task })
}

async fn open_scratch(path: &std::path::Path) -> io::Result<File> {
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)
        .await
}

fn expired_response() -> Body {
    Body::from(
        r#"{"schema_version":1,"request_id":"fixture-request","error":{"code":"token_expired","category":"unauthorized","is_retryable":false}}"#,
    )
}

#[tokio::test]
async fn catalog_install_resumes_after_reopen_and_caches_verified_package() -> TestResult {
    use std::sync::atomic::{AtomicBool, Ordering};
    let fixture = Fixture::load()?;
    let files = Arc::new(fixture.files.clone());
    let is_first = Arc::new(AtomicBool::new(true));
    let expire_first_range = Arc::new(AtomicBool::new(true));
    let resumed = Arc::new(AtomicBool::new(false));
    let ranged_response = resumed.clone();
    let router = fixture.manifest_route().route(
        "/v1/packages/{package_id}/files/{sha}",
        get(
            move |axum::extract::Path((_package, sha)): axum::extract::Path<(String, String)>,
                  headers: HeaderMap| async move {
                let file = files
                    .values()
                    .find(|bytes| crate::package_verification::sha256_hex(bytes) == sha);
                let Some(bytes) = file else {
                    return (StatusCode::NOT_FOUND, HeaderMap::new(), Body::empty());
                };
                let mut reply = HeaderMap::new();
                reply.insert(
                    header::ETAG,
                    header::HeaderValue::from_str(&etag(&sha))
                        .unwrap_or(header::HeaderValue::from_static("invalid")),
                );
                let half = bytes.len() / 2;
                if is_first.swap(false, Ordering::Relaxed) {
                    assert!(!headers.contains_key(header::RANGE));
                    let chunks = [Ok::<_, io::Error>(bytes[..half].to_vec())];
                    return (
                        StatusCode::OK,
                        reply,
                        Body::from_stream(futures_util::stream::iter(chunks)),
                    );
                }
                if headers.contains_key(header::RANGE) {
                    if expire_first_range.swap(false, Ordering::Relaxed) {
                        reply.insert(
                            header::CONTENT_TYPE,
                            header::HeaderValue::from_static("application/json"),
                        );
                        return (StatusCode::UNAUTHORIZED, reply, expired_response());
                    }
                    assert!(headers.get(header::AUTHORIZATION).is_some_and(|value| {
                        value == "Bearer fixture-rotated-access-token-0000000000000000000"
                    }));
                    ranged_response.store(true, Ordering::Relaxed);
                    assert_eq!(
                        headers[header::RANGE].to_str().ok(),
                        Some(format!("bytes={half}-").as_str())
                    );
                    assert_eq!(headers[header::IF_RANGE], reply[header::ETAG]);
                    let range = format!("bytes {half}-{}/{}", bytes.len() - 1, bytes.len());
                    if let Ok(range) = header::HeaderValue::from_str(&range) {
                        reply.insert(header::CONTENT_RANGE, range);
                    }
                    return (
                        StatusCode::PARTIAL_CONTENT,
                        reply,
                        Body::from(bytes[half..].to_vec()),
                    );
                }
                (StatusCode::OK, reply, Body::from(bytes.clone()))
            },
        ),
    );
    let server = serve(router).await?;
    let client = PackageDownloadClient::for_origin(server.origin.clone())?;
    let directory = tempfile::tempdir()?;
    let database_path = directory.path().join("local.sqlite");
    let request = || fixture.install_request(directory.path());
    assert!(matches!(
        client
            .install_catalog_package(credentials()?, request()?)
            .await,
        Err(InstallError::Unavailable)
    ));
    commit_catalog_change(
        &database_path,
        &server.origin.origin().ascii_serialization(),
        &fixture.published,
        false,
    )?;
    assert!(matches!(
        client
            .install_catalog_package(credentials()?, request()?)
            .await,
        Err(InstallError::Download(DownloadError::WrongSize))
    ));
    assert!(
        LocalDatabase::open(&database_path)?
            .installed_pack_page(None)?
            .packs
            .is_empty()
    );
    let stage = directory
        .path()
        .join("package-downloads")
        .join(&fixture.published.manifest_sha256);
    let manifest = verify_manifest(&fixture.manifest, fixture.context()?)?;
    let first_file = manifest.files.first().ok_or("fixture file")?;
    let part = crate::package_cache::staged_path(&stage, first_file);
    assert_eq!(
        tokio::fs::metadata(&part).await?.len(),
        first_file.size_bytes / 2
    );

    let reopened = PackageDownloadClient::for_origin(server.origin.clone())?;
    assert!(matches!(
        reopened
            .install_catalog_package(credentials()?, request()?)
            .await,
        Err(InstallError::Download(DownloadError::DeviceAccess(
            DeviceAccessError::TokenExpired
        )))
    ));
    assert_eq!(
        tokio::fs::metadata(part).await?.len(),
        first_file.size_bytes / 2
    );
    let mut rotated: serde_json::Value = serde_json::from_slice(&credentials()?.to_vault_bytes()?)?;
    rotated["access_token"] = "fixture-rotated-access-token-0000000000000000000".into();
    let rotated = Arc::new(DeviceCredentials::from_vault_bytes(&serde_json::to_vec(
        &rotated,
    )?)?);
    let report = reopened
        .install_catalog_package(rotated, request()?)
        .await?;
    assert!(resumed.load(Ordering::Relaxed));
    assert_eq!(report.cache, CachePackageOutcome::Cached);
    report.cleanup?;
    assert!(!stage.exists());
    let pack = LocalDatabase::open(&database_path)?
        .select_installed_pack(&fixture.published.package_id)?;
    assert_eq!(pack.version, fixture.published.game_pack_version);
    let page = catalog::browser::cached_catalog_page(
        &database_path,
        &server.origin.origin().ascii_serialization(),
        fixture.context()?.studio_version,
        None,
    )?;
    assert!(
        matches!(page.packs.as_slice(), [pack] if pack.is_installed && pack.package_id == fixture.published.package_id)
    );
    let report = reopened
        .install_catalog_package(credentials()?, request()?)
        .await?;
    assert_eq!(report.cache, CachePackageOutcome::AlreadyCached);
    report.cleanup?;
    Ok(())
}

#[tokio::test]
async fn catalog_revocation_during_transfer_prevents_commit_and_retry() -> TestResult {
    use std::sync::{
        OnceLock,
        atomic::{AtomicBool, Ordering},
    };
    let fixture = Fixture::load()?;
    let directory = tempfile::tempdir()?;
    let database_path = directory.path().join("local.sqlite");
    let write_path = database_path.clone();
    let origin = Arc::new(OnceLock::<String>::new());
    let write_origin = origin.clone();
    let revoked = Arc::new(AtomicBool::new(false));
    let publication = fixture.published.clone();
    let files = Arc::new(fixture.files.clone());
    let router = fixture.manifest_route().route(
        "/v1/packages/{package_id}/files/{sha}",
        get(move |axum::extract::Path((_id, sha)): axum::extract::Path<(String, String)>| async move {
            if !revoked.swap(true, Ordering::Relaxed) {
                let result = tokio::task::spawn_blocking(move || {
                    write_origin.get().is_some_and(|origin| commit_catalog_change(&write_path, origin, &publication, true).is_ok())
                }).await;
                assert!(matches!(result, Ok(true)));
            }
            let bytes = files.values().find(|bytes| crate::package_verification::sha256_hex(bytes) == sha).cloned().unwrap_or_default();
            ([(header::ETAG, etag(&sha))], bytes)
        }),
    );
    let server = serve(router).await?;
    let url = server.origin.origin().ascii_serialization();
    assert!(origin.set(url.clone()).is_ok());
    commit_catalog_change(&database_path, &url, &fixture.published, false)?;
    let client = PackageDownloadClient::for_origin(server.origin.clone())?;
    let request = || fixture.install_request(directory.path());
    assert!(matches!(
        client
            .install_catalog_package(credentials()?, request()?)
            .await,
        Err(InstallError::Cache(
            crate::package_cache::PackageCacheError::Persistence(
                PersistenceError::CachedPackageConflict
            )
        ))
    ));
    assert!(
        LocalDatabase::open(&database_path)?
            .installed_pack_page(None)?
            .packs
            .is_empty()
    );
    assert!(matches!(
        client
            .install_catalog_package(credentials()?, request()?)
            .await,
        Err(InstallError::Unavailable)
    ));
    Ok(())
}

#[tokio::test]
async fn corrupted_staged_asset_rolls_back_cache_transaction() -> TestResult {
    let fixture = Fixture::load()?;
    let server = serve(fixture.manifest_route()).await?;
    let client = PackageDownloadClient::for_origin(server.origin.clone())?;
    let downloaded = client
        .download_manifest(&credentials()?, fixture.context()?)
        .await?;
    let directory = tempfile::tempdir()?;
    let database_path = directory.path().join("local.sqlite");
    let origin = server.origin.origin().ascii_serialization();
    commit_catalog_change(&database_path, &origin, &fixture.published, false)?;
    let mut database = LocalDatabase::open(&database_path)?;
    let stage = directory.path();
    for file in &downloaded.manifest().files {
        let mut bytes = fixture.files.get(&file.path).ok_or("fixture file")?.clone();
        if file.asset_id.is_some() {
            let first_byte = bytes.first_mut().ok_or("empty fixture asset")?;
            *first_byte ^= 1;
        }
        std::fs::write(crate::package_cache::staged_path(stage, file), bytes)?;
    }
    let cache = |database: &mut LocalDatabase| {
        crate::package_cache::cache_staged_package(
            database,
            &origin,
            &downloaded,
            &fixture.published.manifest_sha256,
            stage,
        )
    };
    assert!(matches!(
        cache(&mut database),
        Err(crate::package_cache::PackageCacheError::Persistence(
            PersistenceError::InvalidCachedPackage
        ))
    ));
    assert!(database.installed_pack_page(None)?.packs.is_empty());
    for file in downloaded
        .manifest()
        .files
        .iter()
        .filter(|file| file.asset_id.is_some())
    {
        std::fs::write(
            crate::package_cache::staged_path(stage, file),
            fixture.files.get(&file.path).ok_or("fixture asset")?,
        )?;
    }
    assert_eq!(cache(&mut database)?, CachePackageOutcome::Cached);
    Ok(())
}

#[tokio::test]
async fn unsigned_manifest_does_not_authorize_file_downloads() -> TestResult {
    let mut fixture = Fixture::load()?;
    fixture.keys = TrustedSigningKeys::default();
    let server = serve(fixture.manifest_route()).await?;
    let client = PackageDownloadClient::for_origin(server.origin.clone())?;
    assert!(matches!(
        client
            .download_manifest(&credentials()?, fixture.context()?)
            .await,
        Err(DownloadError::Verification(
            RejectReason::SignatureKeyUnknown
        ))
    ));
    Ok(())
}

#[tokio::test]
async fn invalid_range_preserves_prefix_and_full_response_replaces_it() -> TestResult {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let fixture = Fixture::load()?;
    let parsed = verify_manifest(&fixture.manifest, fixture.context()?)?;
    let asset = parsed.files.first().ok_or("fixture asset")?;
    let expected = fixture.files[&asset.path].clone();
    let response = expected.clone();
    let tag = etag(&asset.sha256);
    let counter = Arc::new(AtomicUsize::new(0));
    let called = counter.clone();
    let router = fixture.manifest_route().route(
        "/v1/packages/{id}/files/{sha}",
        get(move |headers: HeaderMap| async move {
            let mut output = HeaderMap::new();
            if let Ok(tag) = header::HeaderValue::from_str(&tag) {
                output.insert(header::ETAG, tag);
            }
            let sequence = called.fetch_add(1, Ordering::Relaxed);
            if sequence == 0 {
                assert_eq!(headers[header::RANGE], "bytes=1-");
                output.insert(
                    header::CONTENT_RANGE,
                    header::HeaderValue::from_static("bytes 0-0/1"),
                );
                return (StatusCode::PARTIAL_CONTENT, output, vec![b'x']);
            }
            let mut body = response;
            if sequence == 2 {
                body[0] ^= 1;
            }
            (StatusCode::OK, output, body)
        }),
    );
    let server = serve(router).await?;
    let client = PackageDownloadClient::for_origin(server.origin.clone())?;
    let credentials = credentials()?;
    let downloaded = client
        .download_manifest(&credentials, fixture.context()?)
        .await?;
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("asset.part");
    tokio::fs::write(&path, b"x").await?;
    let mut scratch = open_scratch(&path).await?;
    assert!(matches!(
        client
            .download_file(&credentials, &downloaded, &asset.path, &mut scratch)
            .await,
        Err(DownloadError::InvalidHeaders)
    ));
    assert_eq!(tokio::fs::read(&path).await?, b"x");
    client
        .download_file(&credentials, &downloaded, &asset.path, &mut scratch)
        .await?;
    assert_eq!(tokio::fs::read(&path).await?, expected);
    client
        .download_file(&credentials, &downloaded, &asset.path, &mut scratch)
        .await?;
    assert_eq!(counter.load(Ordering::Relaxed), 2);
    drop(scratch);
    tokio::fs::write(&path, b"x").await?;
    let mut scratch = open_scratch(&path).await?;
    assert!(matches!(
        client
            .download_file(&credentials, &downloaded, &asset.path, &mut scratch)
            .await,
        Err(DownloadError::WrongChecksum)
    ));
    assert_eq!(tokio::fs::metadata(&path).await?.len(), 0);
    Ok(())
}

#[tokio::test]
async fn redirect_to_another_origin_never_forwards_bearer() -> TestResult {
    use std::sync::atomic::{AtomicBool, Ordering};
    let fixture = Fixture::load()?;
    let parsed = verify_manifest(&fixture.manifest, fixture.context()?)?;
    let asset = parsed.files.first().ok_or("fixture asset")?;
    let expected = fixture.files[&asset.path].clone();
    let bytes = expected.clone();
    let tag = etag(&asset.sha256);
    let reject_next = Arc::new(AtomicBool::new(false));
    let rejection = reject_next.clone();
    let cdn = serve(Router::new().route(
        "/signed-file",
        get(move |headers: HeaderMap| async move {
            assert!(!headers.contains_key(header::AUTHORIZATION));
            if rejection.load(Ordering::Relaxed) {
                return (
                    StatusCode::UNAUTHORIZED,
                    [(header::CONTENT_TYPE, "application/json".to_owned())],
                    expired_response(),
                );
            }
            (StatusCode::OK, [(header::ETAG, tag)], Body::from(bytes))
        }),
    ))
    .await?;
    let location = cdn
        .origin
        .join("/signed-file?fixture=ephemeral")?
        .to_string();
    let cloud = serve(fixture.manifest_route().route(
        "/v1/packages/{id}/files/{sha}",
        get(move |headers: HeaderMap| async move {
            assert!(headers.contains_key(header::AUTHORIZATION));
            (StatusCode::FOUND, [(header::LOCATION, location)])
        }),
    ))
    .await?;
    let client = PackageDownloadClient::for_origin(cloud.origin.clone())?;
    let credentials = credentials()?;
    let downloaded = client
        .download_manifest(&credentials, fixture.context()?)
        .await?;
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("asset.part");
    let mut scratch = open_scratch(&path).await?;
    client
        .download_file(&credentials, &downloaded, &asset.path, &mut scratch)
        .await?;
    assert_eq!(tokio::fs::read(&path).await?, expected);
    reject_next.store(true, Ordering::Relaxed);
    scratch.set_len(0).await?;
    assert!(matches!(
        client
            .download_file(&credentials, &downloaded, &asset.path, &mut scratch)
            .await,
        Err(DownloadError::HttpStatus(401))
    ));
    Ok(())
}
