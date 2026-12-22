use super::{TestResult, seed_session};
use crate::LocalDatabase;

fn database_with_assets() -> Result<LocalDatabase, Box<dyn std::error::Error>> {
    let database = LocalDatabase::in_memory()?;
    seed_session(&database)?;
    database.connection.execute_batch(
        "INSERT INTO content_packages (package_id,game_pack_id,game_pack_version,manifest_json,manifest_sha256,status)
         VALUES ('package-2','pack-2','1.0.0','{}','aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa','ready');
         INSERT INTO package_assets (package_id,asset_id,sha256,media_type,content) VALUES
         ('package-1','cat','aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa','image/png',x'0102'),
         ('package-1','sound','aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa','audio/mpeg',x'03'),
         ('package-2','cat','aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa','image/webp',x'04'),
         ('package-2','dog','aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa','image/webp',x'05');",
    )?;
    Ok(database)
}

#[test]
fn reads_only_images_of_the_package_being_played() -> TestResult {
    let database = database_with_assets()?;
    let image = database.open_session_image("cat")?.ok_or("cat image")?;
    assert_eq!(image.media_type, "image/png");
    assert_eq!(image.content, [1, 2]);
    for unavailable in ["sound", "dog", "unknown", ""] {
        assert_eq!(database.open_session_image(unavailable)?, None);
    }
    Ok(())
}

#[test]
fn a_finished_session_exposes_no_images() -> TestResult {
    let database = database_with_assets()?;
    database
        .connection
        .execute("UPDATE live_sessions SET session_state='paused'", [])?;
    assert!(database.open_session_image("cat")?.is_some());
    database.connection.execute(
        "UPDATE live_sessions SET session_state='aborted', ended_at='2026-11-15T01:00:00.000Z'",
        [],
    )?;
    assert_eq!(database.open_session_image("cat")?, None);
    Ok(())
}
