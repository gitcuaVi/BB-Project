use super::*;
use live_quiz_persistence_sqlite::{
    PersistenceError,
    catalog::{CatalogAction, CatalogChange, CatalogCommit, CatalogSource},
};

#[test]
fn browser_paginates_the_committed_origin_and_hides_revoked_or_unpublished_entries()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("catalog.sqlite");
    let mut database = LocalDatabase::open(&path)?;
    let origin = "https://catalog.test.invalid";
    let source = CatalogSource {
        origin,
        device_id: "fixture-device",
    };
    let studio = StudioVersion::parse("1.10.0").ok_or("Studio version")?;
    let package_ids: Vec<_> = (0..28)
        .map(|index| format!("fixture-package-{index:02}"))
        .collect();
    let sha256 = "a".repeat(64);
    let published: Vec<_> = package_ids
        .iter()
        .enumerate()
        .skip(1)
        .map(|(index, id)| CatalogChange {
            package_id: id,
            game_pack_id: id,
            game_pack_version: "1.0.0",
            action: CatalogAction::Published {
                sha256: &sha256,
                size_bytes: 500,
                minimum_studio_version: if index == 27 { "1.11.0" } else { "1.9.0" },
            },
        })
        .collect();
    database.commit_catalog_page(CatalogCommit {
        source,
        expected_cursor: None,
        next_cursor: "published",
        changes: &published,
    })?;
    let lifecycle = [
        CatalogAction::Deprecated,
        CatalogAction::Revoked,
        CatalogAction::Deprecated,
    ]
    .into_iter()
    .zip(&package_ids)
    .map(|(action, id)| CatalogChange {
        package_id: id,
        game_pack_id: id,
        game_pack_version: "1.0.0",
        action,
    })
    .collect::<Vec<_>>();
    database.commit_catalog_page(CatalogCommit {
        source,
        expected_cursor: Some("published"),
        next_cursor: "lifecycle",
        changes: &lifecycle,
    })?;
    drop(database);

    let page = cached_catalog_page(&path, origin, studio, None)?;
    assert_eq!(page.packs.len(), 25);
    let first = page.packs.first().ok_or("first package")?;
    assert_eq!(first.package_id, package_ids[2]);
    assert!(first.is_deprecated);
    assert!(!first.requires_studio_update);
    assert!(!first.is_installed);
    assert_eq!(page.next_after.as_deref(), Some(package_ids[26].as_str()));
    let second = cached_catalog_page(&path, origin, studio, page.next_after.as_deref())?;
    assert!(second.next_after.is_none());
    assert!(
        matches!(second.packs.as_slice(), [pack] if pack.package_id == package_ids[27] && pack.requires_studio_update)
    );
    assert!(matches!(
        cached_catalog_page(&path, "https://other.test.invalid", studio, None),
        Err(CatalogError::Persistence(
            PersistenceError::CatalogOriginMismatch
        ))
    ));
    assert!(matches!(
        cached_catalog_page(&path, origin, studio, Some("")),
        Err(CatalogError::InvalidCursor)
    ));
    Ok(())
}
