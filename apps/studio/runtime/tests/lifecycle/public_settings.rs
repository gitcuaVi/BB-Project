use super::*;
use live_quiz_studio_runtime::public_settings::PublicSettings;

#[tokio::test]
async fn public_settings_persist_across_a_runtime_restart_with_the_engine_running()
-> support::TestResult {
    let directory = tempfile::tempdir()?;
    let root = directory.path();
    support::overlay_assets(root)?;
    let runtime = StudioRuntime::start(config(root)).await?;
    assert_eq!(
        runtime.public_settings()?,
        PublicSettings::new(100, 0, 720)?
    );
    let changed = PublicSettings::new(20, 0, 48)?;
    assert_eq!(runtime.save_public_settings(changed)?, changed);
    assert_eq!(runtime.save_public_settings(changed)?, changed);
    runtime.shutdown().await?;

    let runtime = StudioRuntime::start(config(root)).await?;
    assert_eq!(runtime.public_settings()?, changed);
    let export = root.join("exported-settings.json");
    runtime.export_public_settings(&export)?;
    let document: serde_json::Value = serde_json::from_slice(&std::fs::read(&export)?)?;
    assert_eq!(document["settings"]["audio_volume_percent"], 20);
    assert_eq!(runtime.reset_public_settings()?, PublicSettings::defaults());
    assert_eq!(runtime.public_settings()?, PublicSettings::defaults());
    runtime.shutdown().await?;
    Ok(())
}
