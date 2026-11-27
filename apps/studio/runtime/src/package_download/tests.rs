use super::*;
use crate::package_verification::{PublishedPackage, StudioVersion, TrustedSigningKeys};
use axum::{Router, body::Body, http::HeaderMap, routing::get};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::{collections::BTreeMap, error::Error, sync::Arc};
use tokio::{fs::OpenOptions, net::TcpListener, task::JoinHandle};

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

#[tokio::test]
async fn short_download_resumes_after_reopen_and_verified_package_can_be_cached() -> TestResult {
    use std::sync::atomic::{AtomicBool, Ordering};
    let fixture = Fixture::load()?;
    let credentials = credentials()?;
    let files = Arc::new(fixture.files.clone());
    let is_first = Arc::new(AtomicBool::new(true));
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
    let downloaded = client
        .download_manifest(&credentials, fixture.context()?)
        .await?;
    let directory = tempfile::tempdir()?;
    let mut complete = BTreeMap::new();
    for (index, asset) in downloaded.manifest().files.iter().enumerate() {
        let path = directory.path().join(index.to_string());
        let mut scratch = open_scratch(&path).await?;
        if index == 0 {
            assert!(matches!(
                client
                    .download_file(&credentials, &downloaded, &asset.path, &mut scratch)
                    .await,
                Err(DownloadError::WrongSize)
            ));
            drop(scratch);
            assert_eq!(
                tokio::fs::metadata(&path).await?.len(),
                asset.size_bytes / 2
            );
            scratch = open_scratch(&path).await?;
        }
        client
            .download_file(&credentials, &downloaded, &asset.path, &mut scratch)
            .await?;
        complete.insert(asset.path.clone(), tokio::fs::read(&path).await?);
    }
    let mut database = live_quiz_persistence_sqlite::LocalDatabase::in_memory()?;
    let cached = crate::package_cache::verify_and_cache_package(
        &mut database,
        downloaded.bytes(),
        &complete,
        fixture.context()?,
    )?;
    assert_eq!(
        cached,
        live_quiz_persistence_sqlite::package_cache::CachePackageOutcome::Cached
    );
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
    let fixture = Fixture::load()?;
    let parsed = verify_manifest(&fixture.manifest, fixture.context()?)?;
    let asset = parsed.files.first().ok_or("fixture asset")?;
    let expected = fixture.files[&asset.path].clone();
    let bytes = expected.clone();
    let tag = etag(&asset.sha256);
    let cdn = serve(Router::new().route(
        "/signed-file",
        get(move |headers: HeaderMap| async move {
            assert!(!headers.contains_key(header::AUTHORIZATION));
            ([(header::ETAG, tag)], bytes)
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
    Ok(())
}
