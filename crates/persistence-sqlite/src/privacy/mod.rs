//! Local maintenance (02.04). No live state transitions, raw chat storage or credential access.

mod deletion;
mod export;
mod policy;

pub use export::ExportSummary;
pub use policy::{RetentionBatchSize, RetentionPolicy, RetentionTime};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetentionBatchReport {
    pub deleted_sessions: usize,
    pub has_more_expired_sessions: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionDeletion {
    Deleted,
    AlreadyAbsent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalResetReport {
    pub deleted_sessions: usize,
    pub deleted_packages: usize,
    pub deleted_accounts: usize,
}
