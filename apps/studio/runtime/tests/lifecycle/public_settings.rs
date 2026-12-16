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
    runtime.shutdown().await?;
    Ok(())
}
