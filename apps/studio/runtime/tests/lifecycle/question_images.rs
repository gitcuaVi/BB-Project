use super::*;
use live_quiz_studio_runtime::StudioMode;

#[tokio::test]
async fn overlay_loads_the_image_of_the_pack_being_played() -> support::TestResult {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    support::overlay_assets(root)?;
    let profile = StudioMode::Simulator.data_dir(root);
    std::fs::create_dir(&profile)?;
    let mut store = support::seeded_database(&profile)?;
    store.select_installed_pack("package-1")?;
    drop(store);
    let database = rusqlite::Connection::open(profile.join("local.sqlite"))?;
    database.execute(
        "INSERT INTO package_assets (package_id,asset_id,sha256,media_type,content)
         VALUES ('package-1','asset-cat',?1,'image/png',x'89504E47')",
        ["a".repeat(64)],
    )?;
    drop(database);

    let runtime = StudioRuntime::start_in_mode(config(root), StudioMode::Simulator).await?;
    let client = reqwest::Client::builder().no_proxy().build()?;
    let image = || {
        client
            .get(format!("http://{}/assets/asset-cat", runtime.address()))
            .send()
    };
    assert_eq!(image().await?.status(), 404);

    let controls = runtime
        .simulator_sessions()
        .ok_or("missing Simulator controls")?;
    let session = controls
        .start()
        .await?
        .session_id
        .ok_or("missing session")?;
    let shown = image().await?;
    assert_eq!(shown.status(), 200);
    assert_eq!(shown.headers()["content-type"], "image/png");
    assert_eq!(shown.bytes().await?.as_ref(), b"\x89PNG");

    controls.abort(&session).await?;
    assert_eq!(image().await?.status(), 404);
    runtime.shutdown().await?;
    Ok(())
}
