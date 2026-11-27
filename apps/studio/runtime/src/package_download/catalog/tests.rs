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
