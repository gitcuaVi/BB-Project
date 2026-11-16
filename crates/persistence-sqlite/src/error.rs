use std::error::Error;
use std::fmt;

#[derive(Debug)]
pub enum PersistenceError {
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
            Self::Serialization { source, .. } => Some(source),
            Self::Sqlite { source, .. } => Some(source),
            _ => None,
        }
    }
}
