use super::*;
use crate::package_download::tests::{credentials, serve};
use axum::{Json, Router, extract::Query, http::HeaderMap, routing::get};
use std::{collections::BTreeMap, error::Error, path::Path};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn fixture(relative: &str) -> TestResult<serde_json::Value> {
    let prefix = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../contracts/fixtures");
    let fixture: serde_json::Value =
        serde_json::from_slice(&std::fs::read(prefix.join(relative))?)?;
    Ok(fixture["message"].clone())
}

#[test]
fn typed_pages_match_all_sync_contract_fixtures() -> TestResult {
    let fixtures =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../contracts/fixtures/sync-changes");
    for (folder, valid) in [("valid", true), ("invalid", false)] {
        for entry in std::fs::read_dir(fixtures.join(folder))? {
            let entry = entry?;
            let envelope: serde_json::Value =
                serde_json::from_slice(&std::fs::read(entry.path())?)?;
            let result = decode_page(&serde_json::to_vec(&envelope["message"])?);
            assert_eq!(result.is_ok(), valid, "{folder}/{:?}", entry.file_name());
        }
    }
    Ok(())
}

#[tokio::test]
async fn same_opaque_cursor_replays_ordered_changes_and_sends_studio_version() -> TestResult {
    let message = fixture("sync-changes/valid/all-change-types.json")?;
    let cursor = CatalogCursor::parse("opaque:+=&/có dấu")?;
    let router = Router::new().route(
        "/v1/sync/changes",
        get(
            move |headers: HeaderMap, Query(query): Query<BTreeMap<String, String>>| async move {
                assert!(headers.contains_key(header::AUTHORIZATION));
                assert_eq!(headers["studio-version"], "1.7.12");
                assert_eq!(
                    query.get("cursor").map(String::as_str),
                    Some("opaque:+=&/có dấu")
                );
                Json(message)
            },
        ),
    );
    let server = serve(router).await?;
    let client = PackageDownloadClient::for_origin(server.origin.clone())?;
    let version = StudioVersion::parse("1.7.12").ok_or("Studio version")?;
    let credentials = credentials()?;
    let page = client
        .read_catalog_page(&credentials, version, Some(&cursor))
        .await?;
    assert!(matches!(
        page.changes.as_slice(),
        [
            CatalogChange {
                package: PackageChange::Published(_),
                ..
            },
            CatalogChange {
                package: PackageChange::Deprecated(_),
                ..
            },
            CatalogChange {
                package: PackageChange::Revoked(_),
                ..
            },
        ]
    ));
    assert_eq!(
        client
            .read_catalog_page(&credentials, version, Some(&cursor))
            .await?,
        page
    );
    Ok(())
}

#[tokio::test]
async fn unauthorized_catalog_reports_only_valid_cloud_device_rejections() -> TestResult {
    let version = StudioVersion::parse("1.7.12").ok_or("Studio version")?;
    let token = credentials()?;
    for (code, category, expected) in [
        (
            "token_expired",
            "unauthorized",
            Some(DeviceAccessError::TokenExpired),
        ),
        (
            "device_revoked",
            "unauthorized",
            Some(DeviceAccessError::DeviceRevoked),
        ),
        (
            "invalid_token",
            "unauthorized",
            Some(DeviceAccessError::InvalidToken),
        ),
        ("token_expired", "conflict", None),
    ] {
        let mut message = fixture("cloud-api-error/valid/device-revoked.json")?;
        message["error"]["code"] = code.into();
        message["error"]["category"] = category.into();
        let router = Router::new().route(
            "/v1/sync/changes",
            get(move || async move { (StatusCode::UNAUTHORIZED, Json(message)) }),
        );
        let server = serve(router).await?;
        let client = PackageDownloadClient::for_origin(server.origin.clone())?;
        match client.read_catalog_page(&token, version, None).await {
            Err(CatalogError::DeviceAccess(actual)) => assert_eq!(Some(actual), expected),
            Err(CatalogError::Transport(DownloadError::HttpStatus(401))) => {
                assert_eq!(expected, None)
            }
            other => return Err(format!("unexpected catalog result: {other:?}").into()),
        }
    }
    Ok(())
}

#[tokio::test]
async fn gone_with_cloud_error_reports_cursor_expired() -> TestResult {
    let message = fixture("cloud-api-error/valid/sync-cursor-expired.json")?;
    let router = Router::new().route(
        "/v1/sync/changes",
        get(move || async move { (StatusCode::GONE, Json(message)) }),
    );
    let server = serve(router).await?;
    let client = PackageDownloadClient::for_origin(server.origin.clone())?;
    let version = StudioVersion::parse("1.7.12").ok_or("Studio version")?;
    let cursor = CatalogCursor::parse("expired")?;
    assert!(matches!(
        client
            .read_catalog_page(&credentials()?, version, Some(&cursor))
            .await,
        Err(CatalogError::CursorExpired)
    ));
    Ok(())
}

#[tokio::test]
async fn cursor_and_changes_rollback_together_and_retry_after_reopen() -> TestResult {
    let scenario: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../../contracts/fixtures/scenarios/catalog-sync/resume-after-interrupted-page.json"
    ))?;
    let first = scenario["steps"][0]["response"].clone();
    let second = scenario["steps"][1]["response"].clone();
    let router = Router::new().route(
        "/v1/sync/changes",
        get(
            move |Query(query): Query<BTreeMap<String, String>>| async move {
                match query.get("cursor").map(String::as_str) {
                    None => (StatusCode::OK, Json(first)),
                    Some("cursor-0001") => (StatusCode::OK, Json(second)),
                    _ => (StatusCode::BAD_REQUEST, Json(serde_json::Value::Null)),
                }
            },
        ),
    );
    let server = serve(router).await?;
    let client = PackageDownloadClient::for_origin(server.origin.clone())?;
    let version = StudioVersion::parse("1.7.12").ok_or("Studio version")?;
    let credentials = credentials()?;
    let directory = tempfile::tempdir()?;
    let database = directory.path().join("catalog.sqlite");
    let first = client
        .sync_catalog_page(&database, &credentials, version)
        .await?;
    assert_eq!(first.next_cursor.as_str(), "cursor-0001");
    let sql = rusqlite::Connection::open(&database)?;
    sql.execute_batch(
        "CREATE TRIGGER interrupt_page BEFORE UPDATE ON catalog_cursors
        BEGIN SELECT RAISE(ABORT, 'fixture interruption'); END;",
    )?;
    assert!(matches!(
        client
            .sync_catalog_page(&database, &credentials, version)
            .await,
        Err(CatalogError::Persistence(PersistenceError::Sqlite {
            operation: "checkpoint catalog page",
            ..
        }))
    ));
    let cursor: String =
        sql.query_row("SELECT cursor FROM catalog_cursors", [], |row| row.get(0))?;
    let count: u32 = sql.query_row(
        "SELECT count(*) FROM catalog_versions WHERE status=0",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(cursor, "cursor-0001");
    assert_eq!(count, 2);
    sql.execute_batch("DROP TRIGGER interrupt_page")?;
    drop(sql);
    let second = client
        .sync_catalog_page(&database, &credentials, version)
        .await?;
    assert_eq!(second.next_cursor.as_str(), "cursor-0002");
    let sql = rusqlite::Connection::open(&database)?;
    let statuses: (u32, u32) = sql.query_row(
        "SELECT count(*),sum(status) FROM catalog_versions",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    assert_eq!(statuses, (3, 1));
    Ok(())
}

#[tokio::test]
async fn expired_cursor_replays_from_start_without_resurrecting_revocation() -> TestResult {
    let expired = fixture("cloud-api-error/valid/sync-cursor-expired.json")?;
    let scenario: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../../contracts/fixtures/scenarios/catalog-sync/revoked-package-not-resurrected.json"
    ))?;
    let publish = scenario["steps"][0]["response"]["changes"][1].clone();
    let mut page = scenario["steps"][0]["response"].clone();
    page["changes"] = vec![publish].into();
    let router = Router::new().route(
        "/v1/sync/changes",
        get(
            move |Query(query): Query<BTreeMap<String, String>>| async move {
                if query.get("cursor").map(String::as_str) == Some("expired") {
                    (StatusCode::GONE, Json(expired))
                } else {
                    assert!(query.is_empty());
                    (StatusCode::OK, Json(page))
                }
            },
        ),
    );
    let server = serve(router).await?;
    let client = PackageDownloadClient::for_origin(server.origin.clone())?;
    let version = StudioVersion::parse("1.7.12").ok_or("Studio version")?;
    let credentials = credentials()?;
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("catalog.sqlite");
    let mut database = LocalDatabase::open(&path)?;
    let source = server.origin.origin().ascii_serialization();
    database.commit_catalog_page(CatalogCommit {
        source: CatalogSource {
            origin: &source,
            device_id: credentials.device_id(),
        },
        expected_cursor: None,
        next_cursor: "expired",
        changes: &[StoredChange {
            package_id: "pkg-household-objects-1.0.0",
            game_pack_id: "pack-household-objects",
            game_pack_version: "1.0.0",
            action: CatalogAction::Revoked,
        }],
    })?;
    client
        .sync_catalog_page(&path, &credentials, version)
        .await?;
    let sql = rusqlite::Connection::open(&path)?;
    let status: i64 = sql.query_row("SELECT status FROM catalog_versions", [], |row| row.get(0))?;
    assert_eq!(status, 2);
    assert_eq!(
        database
            .catalog_cursor(CatalogSource {
                origin: &source,
                device_id: credentials.device_id()
            })?
            .as_deref(),
        Some("cursor-0101")
    );
    assert!(matches!(
        database.catalog_cursor(CatalogSource {
            origin: "https://other.test",
            device_id: credentials.device_id()
        }),
        Err(PersistenceError::CatalogOriginMismatch)
    ));
    Ok(())
}
