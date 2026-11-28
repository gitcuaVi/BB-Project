use std::error::Error;
use std::fmt;

#[derive(Debug)]
pub enum PersistenceError {
    RoundLifecycle {
        source: live_quiz_game_engine::rounds::RoundError,
    },
    SessionConflict,
    GamePackUnavailable,
    CachedPackageConflict,
    CatalogConflict,
    CatalogOriginMismatch,
    CatalogCursorChanged,
    InvalidCachedPackage,
    SessionLifecycle {
        source: live_quiz_game_engine::SessionError,
    },
    SessionInUse,
    PrivacyValidation {
        source: live_quiz_domain::ValidationError,
    },
    Io {
        operation: &'static str,
        source: std::io::Error,
    },
    SessionNotFound,
    RecoveryIntegrity {
        operation: &'static str,
    },
    Replay {
        source: live_quiz_domain::ValidationError,
    },
    PayloadTooLarge,
    SettlementConflict,
    Serialization {
        operation: &'static str,
        source: serde_json::Error,
    },
    Sqlite {
        operation: &'static str,
        source: rusqlite::Error,
    },
    UnmanagedDatabase,
    InvalidMigrationHistory {
        version: u32,
    },
    NewerSchema {
        version: u32,
        supported: u32,
    },
    UnsupportedTarget {
        target: u32,
        latest: u32,
    },
}

impl PersistenceError {
    pub(crate) fn sql(operation: &'static str, source: rusqlite::Error) -> Self {
        Self::Sqlite { operation, source }
    }
}

impl fmt::Display for PersistenceError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RoundLifecycle { source } => {
                write!(formatter, "invalid round lifecycle: {source}")
            }
            Self::SessionConflict => {
                formatter.write_str("session revision or command conflicts with durable lifecycle")
            }
            Self::GamePackUnavailable => {
                formatter.write_str("requested game pack version is not ready")
            }
            Self::CachedPackageConflict => formatter
                .write_str("package conflicts with its cached identity, contents or lifecycle"),
            Self::InvalidCachedPackage => formatter.write_str("invalid package cache input"),
            Self::CatalogConflict => formatter
                .write_str("catalog package identity or manifest conflicts with local content"),
            Self::CatalogOriginMismatch => {
                formatter.write_str("local catalog belongs to a different Cloud origin")
            }
            Self::CatalogCursorChanged => {
                formatter.write_str("catalog cursor changed while reading the page")
            }
            Self::SessionLifecycle { source } => {
                write!(formatter, "invalid session lifecycle: {source}")
            }
            Self::SessionInUse => {
                formatter.write_str("an active or paused session is already in use")
            }
            Self::PrivacyValidation { source } => {
                write!(formatter, "invalid privacy input: {source}")
            }
            Self::Io { operation, source } => write!(formatter, "{operation}: {source}"),
            Self::SessionNotFound => formatter.write_str("session does not exist"),
            Self::RecoveryIntegrity { operation } => {
                write!(formatter, "recovery integrity check failed: {operation}")
            }
            Self::Replay { source } => write!(formatter, "replay settled event: {source}"),
            Self::PayloadTooLarge => {
                formatter.write_str("recovery payload exceeds the storage size limit")
            }
            Self::SettlementConflict => {
                formatter.write_str("round settlement conflicts with stored receipt")
            }
            Self::Serialization { operation, source } => write!(formatter, "{operation}: {source}"),
            Self::Sqlite { operation, source } => write!(formatter, "{operation}: {source}"),
            Self::UnmanagedDatabase => {
                formatter.write_str("nonempty database has no migration history")
            }
            Self::InvalidMigrationHistory { version } => write!(
                formatter,
                "migration history differs from embedded schema at version {version}"
            ),
            Self::NewerSchema { version, supported } => write!(
                formatter,
                "database schema {version} is newer than supported version {supported}"
            ),
            Self::UnsupportedTarget { target, latest } => write!(
                formatter,
                "migration target {target} is outside 0..={latest}"
            ),
        }
    }
}

impl Error for PersistenceError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::RoundLifecycle { source } => Some(source),
            Self::SessionLifecycle { source } => Some(source),
            Self::PrivacyValidation { source } => Some(source),
            Self::Io { source, .. } => Some(source),
            Self::Replay { source } => Some(source),
            Self::Serialization { source, .. } => Some(source),
            Self::Sqlite { source, .. } => Some(source),
            _ => None,
        }
    }
}
