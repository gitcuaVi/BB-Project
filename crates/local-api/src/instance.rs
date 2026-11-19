use crate::BootstrapError;
use fs2::FileExt;
use std::{
    fs::{File, OpenOptions},
    io::{Seek, SeekFrom, Write},
    path::Path,
};

#[derive(Debug)]
pub(crate) struct InstanceLease {
    file: File,
    _guard: File,
}
impl InstanceLease {
    pub fn acquire(path: &Path) -> Result<Self, BootstrapError> {
        let mut guard_path = path.as_os_str().to_os_string();
        guard_path.push(".guard");
        let guard_path = std::path::PathBuf::from(guard_path);
        for checked in [path, guard_path.as_path()] {
            if let Ok(metadata) = std::fs::symlink_metadata(checked) {
                if metadata.file_type().is_symlink() || !metadata.is_file() {
                    return Err(BootstrapError::UnsafeLockPath);
                }
            }
        }
        let guard = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&guard_path)
            .map_err(|e| BootstrapError::io("open instance lock", e))?;
        FileExt::try_lock_exclusive(&guard).map_err(|e| {
            if e.raw_os_error() == fs2::lock_contended_error().raw_os_error() {
                BootstrapError::AlreadyRunning
            } else {
                BootstrapError::io("lock instance", e)
            }
        })?;
        // Windows exclusive locks prevent other handles reading the locked bytes. Discovery
        // metadata therefore lives in a separate readable file, under the held guard lease.
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
            .map_err(|e| BootstrapError::io("open instance metadata", e))?;
        Ok(Self {
            file,
            _guard: guard,
        })
    }
    pub fn publish(&mut self, port: u16) -> Result<(), BootstrapError> {
        let metadata = serde_json::json!({"schema_version":1,"host":"127.0.0.1","port":port,"pid":std::process::id()});
        self.file
            .set_len(0)
            .and_then(|_| self.file.seek(SeekFrom::Start(0)))
            .map_err(|e| BootstrapError::io("reset instance metadata", e))?;
        self.file
            .write_all(metadata.to_string().as_bytes())
            .and_then(|_| self.file.sync_all())
            .map_err(|e| BootstrapError::io("publish instance metadata", e))
    }
    pub fn clear(&mut self) -> Result<(), BootstrapError> {
        self.file
            .set_len(0)
            .and_then(|_| self.file.sync_all())
            .map_err(|e| BootstrapError::io("clear instance metadata", e))
    }
}
// Keep the inode/path after unlock. Removing it could let two processes lock different files.
// OS releases the held lock on Drop/process exit; stale metadata is overwritten by the next owner.
