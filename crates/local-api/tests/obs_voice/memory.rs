//! 15.03a memory of portable OBS and the Chromium processes behind its Browser Source.
use super::*;
use std::{ffi::OsString, fmt};
use sysinfo::{Pid, Process, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

const BROWSER_PROCESS: &str = "obs-browser-page.exe";
const BYTES_PER_MB: f64 = 1_048_576.0;

/// Private bytes per process group. Unlike the working set that OBS reports, private bytes
/// do not drop when Windows trims idle memory, so growth stays visible.
pub(super) struct ObsMemory {
    obs: u64,
    browser: u64,
    renderer: u64,
    gpu: u64,
    browser_processes: usize,
}

impl ObsMemory {
    /// Measures the given OBS process and its own children. Another OBS on the same desktop
    /// is left out, and command lines of unrelated processes are never read.
    pub(super) fn measure(obs_process_id: u32) -> TestResult<Self> {
        let obs_id = Pid::from_u32(obs_process_id);
        let mut system = System::new();
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing(),
        );
        let browser_ids: Vec<Pid> = system
            .processes()
            .values()
            .filter(|process| process.parent() == Some(obs_id) && process.name() == BROWSER_PROCESS)
            .map(Process::pid)
            .collect();
        if browser_ids.is_empty() {
            return Err(format!("OBS process {obs_process_id} has no {BROWSER_PROCESS}").into());
        }
        let measured_ids: Vec<Pid> = browser_ids.iter().copied().chain([obs_id]).collect();
        system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&measured_ids),
            true,
            ProcessRefreshKind::nothing()
                .with_memory()
                .with_cmd(UpdateKind::Always),
        );
        let browsers: Vec<&Process> = browser_ids
            .iter()
            .filter_map(|id| system.process(*id))
            .collect();
        let memory = Self {
            obs: system.process(obs_id).map_or(0, private_bytes),
            browser: browsers.iter().copied().map(private_bytes).sum(),
            renderer: private_bytes_of_type(&browsers, "renderer"),
            gpu: private_bytes_of_type(&browsers, "gpu-process"),
            browser_processes: browsers.len(),
        };
        // Windows reports no private bytes when the process cannot be opened or has exited.
        if memory.obs == 0 || memory.browser == 0 {
            return Err(
                format!("Could not read the memory of OBS process {obs_process_id}").into(),
            );
        }
        Ok(memory)
    }
}

impl fmt::Display for ObsMemory {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let megabytes = |bytes: u64| bytes as f64 / BYTES_PER_MB;
        write!(
            formatter,
            "obs_private_mb={:.1} browser_private_mb={:.1} browser_renderer_mb={:.1} \
             browser_gpu_mb={:.1} browser_processes={}",
            megabytes(self.obs),
            megabytes(self.browser),
            megabytes(self.renderer),
            megabytes(self.gpu),
            self.browser_processes,
        )
    }
}

/// On Windows `virtual_memory` is `PrivateUsage`, not the reserved address space.
fn private_bytes(process: &Process) -> u64 {
    process.virtual_memory()
}

fn private_bytes_of_type(processes: &[&Process], wanted: &str) -> u64 {
    processes
        .iter()
        .copied()
        .filter(|process| chromium_type(process.cmd()) == Some(wanted))
        .map(private_bytes)
        .sum()
}

fn chromium_type(arguments: &[OsString]) -> Option<&str> {
    arguments
        .iter()
        .filter_map(|argument| argument.to_str())
        .find_map(|argument| argument.strip_prefix("--type="))
}

#[test]
fn reads_chromium_process_type_from_command_line() {
    let renderer = ["obs-browser-page.exe", "--lang=vi", "--type=renderer"].map(OsString::from);
    assert_eq!(chromium_type(&renderer), Some("renderer"));
    assert_eq!(chromium_type(&renderer[..2]), None);
}

#[test]
fn rejects_measurement_when_process_has_no_browser_children() {
    let error = ObsMemory::measure(std::process::id()).err();
    assert!(error.is_some_and(|error| error.to_string().contains(BROWSER_PROCESS)));
}
