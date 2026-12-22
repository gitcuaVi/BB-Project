use super::*;
use crate::{
    RuntimeConfig, StudioRuntime,
    preflight::{CheckStatus, PreflightReport, VoiceAvailability},
};
use axum::{Json, extract::Path as RoutePath};
use live_quiz_game_engine::SessionEngine;
use serde_json::{Value, json};

#[tokio::test]
async fn synced_signed_pack_starts_a_round_after_cloud_stops_and_studio_restarts() -> TestResult {
    let fixture = Fixture::load()?;
    let package = &fixture.published;
    let page = json!({
        "schema_version": 1,
        "next_cursor": "offline-catalog-checkpoint",
        "has_more": false,
        "server_time": "2026-11-10T08:00:05.000Z",
        "changes": [{
            "change_id": "offline-package-published",
            "change_type": "package_published",
            "changed_at": "2026-11-10T08:00:01.000Z",
            "package_id": package.package_id,
            "game_pack_id": package.game_pack_id,
            "game_pack_version": package.game_pack_version,
            "manifest_sha256": package.manifest_sha256,
            "manifest_size_bytes": package.manifest_size_bytes,
            "minimum_studio_version": package.minimum_studio_version,
        }],
    });
    let files: BTreeMap<_, _> = fixture
        .files
        .values()
        .map(|bytes| {
            (
                crate::package_verification::sha256_hex(bytes),
                bytes.clone(),
            )
        })
        .collect();
    let router = fixture
        .manifest_route()
        .route("/v1/sync/changes", get(move || async move { Json(page) }))
        .route(
            "/v1/packages/{id}/files/{sha}",
            get(
                move |RoutePath((_id, sha)): RoutePath<(String, String)>| async move {
                    match files.get(&sha) {
                        Some(bytes) => {
                            (StatusCode::OK, [(header::ETAG, etag(&sha))], bytes.clone())
                        }
                        None => (
                            StatusCode::NOT_FOUND,
                            [(header::ETAG, etag(&sha))],
                            Vec::new(),
                        ),
                    }
                },
            ),
        );
    let mut cloud = serve(router).await?;
    let client = PackageDownloadClient::for_origin(cloud.origin.clone())?;
    let directory = tempfile::tempdir()?;
    let database_path = directory.path().join("local.sqlite");
    let device = credentials()?;
    let request = fixture.install_request(directory.path())?;
    let page = client
        .sync_catalog_page(&database_path, &device, request.studio_version)
        .await?;
    assert_eq!(page.changes.len(), 1);
    let installed = client.install_catalog_package(device, request).await?;
    assert_eq!(installed.cache, CachePackageOutcome::Cached);
    installed.cleanup?;

    let overlay_dist = directory.path().join("overlay");
    std::fs::create_dir(&overlay_dist)?;
    std::fs::write(
        overlay_dist.join("index.html"),
        live_quiz_local_api::OVERLAY_CSP,
    )?;
    let config = || RuntimeConfig {
        data_dir: directory.path().to_owned(),
        overlay_dist: overlay_dist.clone(),
        preferred_port: None,
        voice: crate::VoiceSelection::ClipsOnly,
    };
    let mut runtime = StudioRuntime::start(config()).await?;
    let selection = runtime.select_pack(&package.package_id)?;
    runtime.shutdown().await?;
    cloud.task.abort();
    assert!(matches!((&mut cloud.task).await, Err(error) if error.is_cancelled()));

    let mut offline = StudioRuntime::start(config()).await?;
    assert_eq!(
        offline.pack_picker_page(None)?.selected.as_ref(),
        Some(&selection)
    );
    assert_eq!(offline.preflight().game_pack, CheckStatus::Passed);
    offline.update_preflight(PreflightReport {
        connector: CheckStatus::Passed,
        voice: VoiceAvailability::FallbackOnly,
        ..offline.preflight()
    });
    let local = Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()?;
    let mut start = command(
        "offline-session",
        "start_session",
        json!({
            "game_pack_id": selection.game_pack_id,
            "game_pack_version": selection.version,
        }),
    );
    assert_eq!(
        submit(&local, &offline, &start).await?["outcome"],
        "accepted"
    );
    start = command("offline-round", "prepare_round", json!({}));
    start["session_id"] = json!("offline-session");
    assert_eq!(
        submit(&local, &offline, &start).await?["outcome"],
        "accepted"
    );
    offline.shutdown().await?;

    let (engine, _) = SessionEngine::restore(LocalDatabase::open(database_path)?)?;
    let session = engine
        .session_view()
        .ok_or("offline session missing after restore")?;
    assert_eq!(session.game_pack.package_id().as_str(), package.package_id);
    assert_eq!(
        session.game_pack.version().as_str(),
        package.game_pack_version
    );
    assert_eq!(session.round_sequence.get(), 1);
    Ok(())
}

fn command(id: &str, kind: &str, payload: Value) -> Value {
    json!({
        "schema_version": 1,
        "command_id": id,
        "command_type": kind,
        "actor": {"role": "control", "client_id": "offline-fixture"},
        "issued_at": "2026-11-14T12:00:00.000Z",
        "payload": payload,
    })
}

async fn submit(client: &Client, runtime: &StudioRuntime, command: &Value) -> TestResult<Value> {
    let response = client
        .post(format!("http://{}/control/commands", runtime.address()))
        .bearer_auth(runtime.control_token().expose())
        .header(header::CONTENT_TYPE, "application/json")
        .body(command.to_string())
        .send()
        .await?
        .error_for_status()?;
    Ok(serde_json::from_str(&response.text().await?)?)
}

/// 15.02e on the Studio side: a newer version of the same game pack fails to download halfway.
/// The older cached version, the selection and a session already pinned to it all stay usable,
/// during the failure and after a restart.
#[tokio::test]
async fn a_failed_download_of_a_newer_version_keeps_the_pinned_older_one_playable() -> TestResult {
    let fixture = Fixture::load()?;
    let old = fixture.published.clone();
    // A newer version that only exists in the catalog: its manifest never arrives whole.
    let newer_manifest = b"{\"newer\":\"manifest that the Cloud stops sending halfway\"}".to_vec();
    let newer = PublishedPackage {
        package_id: "pkg-household-objects-1.5.0".to_owned(),
        game_pack_version: "1.5.0".to_owned(),
        manifest_sha256: crate::package_verification::sha256_hex(&newer_manifest),
        manifest_size_bytes: u64::try_from(newer_manifest.len())?,
        ..old.clone()
    };
    let old_manifest = fixture.manifest.clone();
    let (old_id, old_tag) = (old.package_id.clone(), etag(&old.manifest_sha256));
    let newer_tag = etag(&newer.manifest_sha256);
    let half = newer_manifest[..newer_manifest.len() / 2].to_vec();
    let files: BTreeMap<_, _> = fixture
        .files
        .values()
        .map(|bytes| {
            (
                crate::package_verification::sha256_hex(bytes),
                bytes.clone(),
            )
        })
        .collect();
    let router = Router::new()
        .route(
            "/v1/packages/{id}/manifest",
            get(move |RoutePath(id): RoutePath<String>| async move {
                if id == old_id {
                    ([(header::ETAG, old_tag)], old_manifest)
                } else {
                    ([(header::ETAG, newer_tag)], half)
                }
            }),
        )
        .route(
            "/v1/packages/{id}/files/{sha}",
            get(
                move |RoutePath((_id, sha)): RoutePath<(String, String)>| async move {
                    let bytes = files.get(&sha).cloned().unwrap_or_default();
                    (StatusCode::OK, [(header::ETAG, etag(&sha))], bytes)
                },
            ),
        );
    let cloud = serve(router).await?;
    let origin = cloud.origin.origin().ascii_serialization();
    let client = PackageDownloadClient::for_origin(cloud.origin.clone())?;
    let directory = tempfile::tempdir()?;
    let database_path = directory.path().join("local.sqlite");
    for package in [&old, &newer] {
        let cursor = format!("published-{}", package.game_pack_version);
        let previous = (package.package_id == newer.package_id)
            .then(|| format!("published-{}", old.game_pack_version));
        LocalDatabase::open(&database_path)?.commit_catalog_page(CatalogCommit {
            source: CatalogSource {
                origin: &origin,
                device_id: credentials()?.device_id(),
            },
            expected_cursor: previous.as_deref(),
            next_cursor: &cursor,
            changes: &[CatalogChange {
                package_id: &package.package_id,
                game_pack_id: &package.game_pack_id,
                game_pack_version: &package.game_pack_version,
                action: CatalogAction::Published {
                    sha256: &package.manifest_sha256,
                    size_bytes: package.manifest_size_bytes,
                    minimum_studio_version: &package.minimum_studio_version,
                },
            }],
        })?;
    }
    let installed = client
        .install_catalog_package(credentials()?, fixture.install_request(directory.path())?)
        .await?;
    assert_eq!(installed.cache, CachePackageOutcome::Cached);

    let overlay_dist = directory.path().join("overlay");
    std::fs::create_dir(&overlay_dist)?;
    std::fs::write(
        overlay_dist.join("index.html"),
        live_quiz_local_api::OVERLAY_CSP,
    )?;
    let config = || RuntimeConfig {
        data_dir: directory.path().to_owned(),
        overlay_dist: overlay_dist.clone(),
        preferred_port: None,
        voice: crate::VoiceSelection::ClipsOnly,
    };
    let mut runtime = StudioRuntime::start(config()).await?;
    let selection = runtime.select_pack(&old.package_id)?;
    runtime.update_preflight(PreflightReport {
        connector: CheckStatus::Passed,
        voice: VoiceAvailability::FallbackOnly,
        ..runtime.preflight()
    });
    let local = Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(5))
        .build()?;
    let start = command(
        "pinned-session",
        "start_session",
        json!({"game_pack_id": selection.game_pack_id, "game_pack_version": selection.version}),
    );
    assert_eq!(
        submit(&local, &runtime, &start).await?["outcome"],
        "accepted"
    );

    // The newer version is fetched while the session runs, and its manifest is cut short.
    let mut newer_request = fixture.install_request(directory.path())?;
    newer_request.package_id = newer.package_id.clone();
    assert!(matches!(
        client
            .install_catalog_package(credentials()?, newer_request)
            .await,
        Err(InstallError::Download(_))
    ));

    // Nothing about the older version moved: still listed, still selected, still playable.
    let picker = runtime.pack_picker_page(None)?;
    assert_eq!(picker.selected.as_ref(), Some(&selection));
    assert!(
        picker
            .packs
            .iter()
            .all(|pack| pack.package_id != newer.package_id)
    );
    assert_eq!(runtime.preflight().game_pack, CheckStatus::Passed);
    let mut prepare = command("pinned-round", "prepare_round", json!({}));
    prepare["session_id"] = json!("pinned-session");
    assert_eq!(
        submit(&local, &runtime, &prepare).await?["outcome"],
        "accepted"
    );
    runtime.shutdown().await?;
    drop(cloud);

    let (engine, _) = SessionEngine::restore(LocalDatabase::open(&database_path)?)?;
    let session = engine
        .session_view()
        .ok_or("pinned session missing after restart")?;
    assert_eq!(session.game_pack.package_id().as_str(), old.package_id);
    assert_eq!(session.game_pack.version().as_str(), old.game_pack_version);
    assert_eq!(session.round_sequence.get(), 1);
    Ok(())
}
