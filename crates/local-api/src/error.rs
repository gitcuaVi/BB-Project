use std::{fmt, io};
#[derive(Debug)]
pub enum BootstrapError {
    Io {
        operation: &'static str,
        source: io::Error,
    },
    AlreadyRunning,
    InvalidAssets,
    AssetLimit,
    UnsafeLockPath,
}
impl BootstrapError {
    pub(crate) fn io(operation: &'static str, source: io::Error) -> Self {
        Self::Io { operation, source }
    }
}
impl fmt::Display for BootstrapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { operation, source } => write!(f, "{operation}: {source}"),
            _ => write!(f, "local API bootstrap failed: {self:?}"),
        }
    }
}
impl std::error::Error for BootstrapError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}
