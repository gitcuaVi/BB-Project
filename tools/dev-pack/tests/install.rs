use live_quiz_dev_pack::{DevPackError, install_sample_pack};
use live_quiz_persistence_sqlite::LocalDatabase;
use std::{error::Error, fs::OpenOptions};

type TestResult = Result<(), Box<dyn Error>>;

#[test]
fn installs_and_selects_the_sample_pack_in_the_simulator_profile_only() -> TestResult {
    let root = tempfile::tempdir()?;
    let installed = install_sample_pack(root.path())?;
    assert!(!installed.was_already_installed);
    assert_eq!(installed.package_id, "pkg-household-objects-1.4.0");
    assert_eq!(installed.title, "Đồ vật trong nhà");
    assert_eq!(
        installed.database,
        root.path().join("simulator").join("local.sqlite")
    );
    // The Live profile is never created or written.
    assert!(!root.path().join("local.sqlite").exists());

    let mut database = LocalDatabase::open(&installed.database)?;
    let selected = database.selected_pack()?.ok_or("nothing selected")?;
    assert_eq!(selected.package_id, installed.package_id);
    let page = database.installed_pack_page(None)?;
    assert_eq!(page.packs.len(), 1);
    Ok(())
}

#[test]
fn running_twice_keeps_one_pack_and_selects_it_again() -> TestResult {
    let root = tempfile::tempdir()?;
    install_sample_pack(root.path())?;
    let again = install_sample_pack(root.path())?;
    assert!(again.was_already_installed);
    let mut database = LocalDatabase::open(&again.database)?;
    assert_eq!(database.installed_pack_page(None)?.packs.len(), 1);
    Ok(())
}

#[test]
fn refuses_to_write_while_the_studio_holds_the_simulator_profile() -> TestResult {
    let root = tempfile::tempdir()?;
    let profile = root.path().join("simulator");
    std::fs::create_dir_all(&profile)?;
    let studio_lease = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(profile.join("runtime.guard"))?;
    fs2::FileExt::try_lock_exclusive(&studio_lease)?;

    assert!(matches!(
        install_sample_pack(root.path()),
        Err(DevPackError::StudioRunning)
    ));
    assert!(!profile.join("local.sqlite").exists());
    Ok(())
}
