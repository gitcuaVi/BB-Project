//! 15.02b/15.03a portable OBS: run a temporary copy, stop it and leave no files behind.
use super::TestResult;
use serde_json::{Value, json};
use std::{
    fs,
    io::ErrorKind,
    os::windows::{fs::OpenOptionsExt, process::CommandExt},
    path::Path,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use sysinfo::{Pid, Process, ProcessRefreshKind, ProcessesToUpdate, System};
use tempfile::TempDir;

pub(super) const BROWSER_PROCESS: &str = "obs-browser-page.exe";
const REMOVAL_TIMEOUT: Duration = Duration::from_secs(15);
const REMOVAL_RETRY_INTERVAL: Duration = Duration::from_millis(100);

/// OBS running from its own temporary folder. A test that panics leaves its database open, and
/// Windows would then keep a shared folder together with the OBS copy.
pub(super) struct PortableObs {
    process: Child,
    folder: TempDir,
}

impl PortableObs {
    #[allow(dead_code)] // The Studio runtime test starts OBS with a scene of its own.
    pub(super) fn launch(installation: &Path, port: u16, password: &str) -> TestResult<Self> {
        let scene =
            json!({"name":"Scene","id":"scene","versioned_id":"scene","settings":{"items":[]}});
        Self::launch_with_sources(installation, port, password, &json!([scene]))
    }

    /// `sources` is the source list of the scene collection, including a scene named "Scene".
    pub(super) fn launch_with_sources(
        installation: &Path,
        port: u16,
        password: &str,
        sources: &Value,
    ) -> TestResult<Self> {
        let folder = temporary_folder()?;
        let portable = folder.path();
        for directory in ["bin", "data", "obs-plugins"] {
            copy_directory(&installation.join(directory), &portable.join(directory))?;
        }
        let config = portable.join("config/obs-studio");
        let websocket = config.join("plugin_config/obs-websocket");
        fs::create_dir_all(&websocket)?;
        fs::write(
            websocket.join("config.json"),
            serde_json::to_vec(&json!({
                "first_load":false,"server_enabled":true,"server_port":port,"alerts_enabled":false,
                "auth_required":true,"server_password":password
            }))?,
        )?;
        for ini in ["global.ini", "user.ini"] {
            fs::write(config.join(ini), "[General]\nFirstRun=false\n")?;
        }
        write_scene_collection(portable, sources)?;
        let process = start_process(portable)?;
        Ok(Self { process, folder })
    }

    /// Ends OBS the way a crash does and leaves its folder in place.
    #[allow(dead_code)] // Only the Studio runtime test restarts OBS.
    pub(super) fn kill(&mut self) -> TestResult {
        self.process.kill()?;
        self.process.wait()?;
        Ok(())
    }

    /// Starts OBS again on the same port and password, with this source list.
    #[allow(dead_code)] // Only the Studio runtime test restarts OBS.
    pub(super) fn start_again(&mut self, sources: &Value) -> TestResult {
        write_scene_collection(self.folder.path(), sources)?;
        self.process = start_process(self.folder.path())?;
        Ok(())
    }

    pub(super) fn id(&self) -> u32 {
        self.process.id()
    }

    pub(super) fn has_exited(&mut self) -> std::io::Result<bool> {
        Ok(self.process.try_wait()?.is_some())
    }

    /// Stops OBS and fails when any of its files cannot be removed.
    pub(super) fn stop(mut self) -> TestResult {
        self.clean_up()
    }

    fn clean_up(&mut self) -> TestResult {
        self.process.kill()?;
        self.process.wait()?;
        // A renderer can outlive OBS by five seconds and keeps the copied files locked.
        for browser in browser_processes(&running_processes(), self.id()) {
            // This also fails for a process that has just exited. Removing the folder decides.
            browser.kill();
        }
        remove_folder(self.folder.path(), REMOVAL_TIMEOUT)
    }
}

impl Drop for PortableObs {
    fn drop(&mut self) {
        if let Err(error) = self.clean_up() {
            eprintln!("{error}");
        }
    }
}

fn write_scene_collection(portable: &Path, sources: &Value) -> TestResult {
    let scenes = portable.join("config/obs-studio/basic/scenes");
    fs::create_dir_all(&scenes)?;
    fs::write(
        scenes.join("Smoke.json"),
        serde_json::to_vec(&json!({
            "name":"Smoke","current_scene":"Scene","current_program_scene":"Scene",
            "scene_order":[{"name":"Scene"}],"sources":sources
        }))?,
    )?;
    Ok(())
}

fn start_process(portable: &Path) -> std::io::Result<Child> {
    let bin = portable.join("bin/64bit");
    Command::new(bin.join("obs64.exe"))
        .current_dir(&bin)
        .args([
            "--portable",
            "--multi",
            "--disable-updater",
            "--only-bundled-plugins",
            "--disable-missing-files-check",
            // A killed OBS would otherwise ask whether to start in safe mode.
            "--disable-shutdown-check",
            "--minimize-to-tray",
            "--collection",
            "Smoke",
        ])
        .creation_flags(0x08000000)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}

/// The prefix lets a person find the copy after an interrupted run, which cannot clean up.
fn temporary_folder() -> std::io::Result<TempDir> {
    tempfile::Builder::new().prefix("lqs-obs-").tempdir()
}

pub(super) fn copy_directory(source: &Path, destination: &Path) -> std::io::Result<()> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let target = destination.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_directory(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

pub(super) fn running_processes() -> System {
    let mut system = System::new();
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    system
}

/// The Chromium processes started by one OBS. Another OBS on the same desktop is left out.
pub(super) fn browser_processes(
    running: &System,
    obs_process_id: u32,
) -> impl Iterator<Item = &Process> {
    let obs_id = Pid::from_u32(obs_process_id);
    running.processes().values().filter(move |process| {
        process.parent() == Some(obs_id) && process.name() == BROWSER_PROCESS
    })
}

/// Windows refuses to delete a file until the last process that uses it has gone.
fn remove_folder(folder: &Path, patience: Duration) -> TestResult {
    let deadline = Instant::now() + patience;
    loop {
        match fs::remove_dir_all(folder) {
            Ok(()) => return Ok(()),
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            Err(error) if Instant::now() >= deadline => {
                return Err(format!("OBS test left {} behind: {error}", folder.display()).into());
            }
            Err(_) => std::thread::sleep(REMOVAL_RETRY_INTERVAL),
        }
    }
}

const BROWSER_STAND_IN: &str = "LQS_TEST_BROWSER_STAND_IN";

/// Child process for the cleanup tests. It would keep its executable locked for a minute.
#[test]
fn browser_stand_in() {
    if std::env::var_os(BROWSER_STAND_IN).is_some() {
        std::thread::sleep(Duration::from_secs(60));
    }
}

/// `cmd` takes the place of OBS: its child keeps running when it is killed.
fn obs_stand_in() -> TestResult<PortableObs> {
    let folder = temporary_folder()?;
    fs::copy(
        std::env::current_exe()?,
        folder.path().join(BROWSER_PROCESS),
    )?;
    let process = Command::new("cmd")
        .current_dir(folder.path())
        .args(["/D", "/C", &format!(".\\{BROWSER_PROCESS}")])
        .args(["--exact", "portable::browser_stand_in"])
        .env(BROWSER_STAND_IN, "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    let obs = PortableObs { process, folder };
    let deadline = Instant::now() + Duration::from_secs(15);
    while browser_processes(&running_processes(), obs.id())
        .next()
        .is_none()
    {
        if Instant::now() >= deadline {
            return Err("The stand-in browser process did not start".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(obs)
}

#[test]
fn stopping_obs_removes_its_folder_while_a_browser_process_is_still_running() -> TestResult {
    let obs = obs_stand_in()?;
    let folder = obs.folder.path().to_owned();
    obs.stop()?;
    assert!(!folder.exists());
    Ok(())
}

#[test]
fn abandoning_obs_in_a_failed_test_removes_its_folder() -> TestResult {
    let obs = obs_stand_in()?;
    let folder = obs.folder.path().to_owned();
    drop(obs);
    assert!(!folder.exists());
    Ok(())
}

#[test]
fn removing_a_folder_reports_files_that_stay_locked() -> TestResult {
    let folder = temporary_folder()?;
    let locked = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .open(folder.path().join("locked"))?;
    let error = remove_folder(folder.path(), REMOVAL_RETRY_INTERVAL)
        .err()
        .ok_or("A locked file was reported as removed")?;
    assert!(
        error
            .to_string()
            .contains(&folder.path().display().to_string())
    );
    drop(locked);
    remove_folder(folder.path(), REMOVAL_TIMEOUT)?;
    assert!(!folder.path().exists());
    Ok(())
}
