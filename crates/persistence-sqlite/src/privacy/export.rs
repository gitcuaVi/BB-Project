use super::policy::read_policy;
use crate::{LocalDatabase, PersistenceError};
use live_quiz_domain::{SessionId, recovery::SettledSession};
use rusqlite::{Connection, Row};
use serde::Serialize;
use std::io::Write;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportSummary {
    pub exported_sessions: u64,
    pub rejected_snapshots: u64,
}

#[derive(Serialize)]
struct SessionHistory {
    session_state: String,
    started_at: String,
    ended_at: Option<String>,
    package_id: String,
    game_pack_id: String,
    game_pack_version: String,
    settled: SettledSession,
}

impl LocalDatabase {
    /// Creates a versioned history export using an explicit allowlist. Never overwrites a path.
    /// No SQL dump, credential references, arbitrary cache JSON or raw platform payloads.
    pub fn export_local_data(
        &mut self,
        path: impl AsRef<Path>,
    ) -> Result<ExportSummary, PersistenceError> {
        let path = path.as_ref();
        let directory = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut temporary =
            tempfile::NamedTempFile::new_in(directory).map_err(|source| PersistenceError::Io {
                operation: "create temporary history export",
                source,
            })?;
        let transaction = self
            .connection
            .transaction()
            .map_err(|source| PersistenceError::sql("begin history export", source))?;
        let summary = write_history(&transaction, &mut temporary)?;
        transaction
            .commit()
            .map_err(|source| PersistenceError::sql("finish history export read", source))?;
        temporary.flush().map_err(|source| PersistenceError::Io {
            operation: "flush history export",
            source,
        })?;
        temporary
            .as_file()
            .sync_all()
            .map_err(|source| PersistenceError::Io {
                operation: "sync history export",
                source,
            })?;
        temporary
            .persist_noclobber(path)
            .map_err(|error| PersistenceError::Io {
                operation: "publish history export without overwrite",
                source: error.error,
            })?;
        Ok(summary)
    }
}

fn write_history(
    connection: &Connection,
    writer: &mut impl Write,
) -> Result<ExportSummary, PersistenceError> {
    write_bytes(writer, b"{\"format_version\":1,\"retention_policy\":")?;
    write_json(writer, &read_policy(connection)?)?;
    write_bytes(writer, b",\"sessions\":[")?;
    let mut statement = connection.prepare(
        "SELECT s.session_id,s.session_state,s.started_at,s.ended_at,s.package_id,p.game_pack_id,p.game_pack_version
         FROM live_sessions s JOIN content_packages p ON p.package_id=s.package_id ORDER BY s.session_id",
    ).map_err(|source| PersistenceError::sql("prepare history export sessions", source))?;
    let mut rows = statement
        .query([])
        .map_err(|source| PersistenceError::sql("read history export sessions", source))?;
    let mut summary = ExportSummary {
        exported_sessions: 0,
        rejected_snapshots: 0,
    };
    while let Some(row) = rows
        .next()
        .map_err(|source| PersistenceError::sql("read history export session", source))?
    {
        let id: String = row
            .get(0)
            .map_err(|source| PersistenceError::sql("decode history session ID", source))?;
        let id =
            SessionId::new(id).map_err(|source| PersistenceError::PrivacyValidation { source })?;
        let report = crate::recovery::recover(connection, &id)?;
        summary.rejected_snapshots += report.rejected_snapshots.len() as u64;
        let history = read_history(row, report.state)
            .map_err(|source| PersistenceError::sql("decode history metadata", source))?;
        if summary.exported_sessions != 0 {
            write_bytes(writer, b",")?;
        }
        write_json(writer, &history)?;
        summary.exported_sessions += 1;
    }
    write_bytes(writer, b"]}\n")?;
    Ok(summary)
}

fn read_history(row: &Row<'_>, settled: SettledSession) -> rusqlite::Result<SessionHistory> {
    Ok(SessionHistory {
        session_state: row.get(1)?,
        started_at: row.get(2)?,
        ended_at: row.get(3)?,
        package_id: row.get(4)?,
        game_pack_id: row.get(5)?,
        game_pack_version: row.get(6)?,
        settled,
    })
}

fn write_json(writer: &mut impl Write, value: &impl Serialize) -> Result<(), PersistenceError> {
    serde_json::to_writer(writer, value).map_err(|source| PersistenceError::Serialization {
        operation: "encode history export",
        source,
    })
}

fn write_bytes(writer: &mut impl Write, bytes: &[u8]) -> Result<(), PersistenceError> {
    writer
        .write_all(bytes)
        .map_err(|source| PersistenceError::Io {
            operation: "write history export",
            source,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    struct BrokenWriter;
    impl Write for BrokenWriter {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::from(io::ErrorKind::BrokenPipe))
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn export_propagates_writer_failure_with_source() -> Result<(), Box<dyn std::error::Error>> {
        let database = LocalDatabase::in_memory()?;
        assert!(
            matches!(write_history(&database.connection, &mut BrokenWriter),
            Err(PersistenceError::Io { source, .. }) if source.kind() == io::ErrorKind::BrokenPipe)
        );
        Ok(())
    }

    struct ResetDuringExport {
        bytes: Vec<u8>,
        reset_connection: Option<LocalDatabase>,
        writes: usize,
    }
    impl Write for ResetDuringExport {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            // The second write occurs after read_policy established the export read view.
            if self.writes == 1 {
                if let Some(mut database) = self.reset_connection.take() {
                    database.delete_all_local_data().map_err(io::Error::other)?;
                }
            }
            self.writes += 1;
            self.bytes.extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn history_export_keeps_one_read_view_while_another_connection_resets()
    -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("consistent-export.sqlite");
        let mut database = LocalDatabase::open(&path)?;
        database
            .connection
            .execute_batch(include_str!("../../tests/fixtures/session.sql"))?;
        database.connection.execute_batch("UPDATE live_sessions SET session_state='completed',ended_at='2026-11-15T00:00:00.000Z'")?;
        let second = LocalDatabase::open(&path)?;
        let transaction = database.connection.transaction()?;
        let mut writer = ResetDuringExport {
            bytes: Vec::new(),
            reset_connection: Some(second),
            writes: 0,
        };
        let summary = write_history(&transaction, &mut writer)?;
        transaction.commit()?;
        assert!(writer.reset_connection.is_none());
        assert_eq!(summary.exported_sessions, 1);
        let exported: serde_json::Value = serde_json::from_slice(&writer.bytes)?;
        assert_eq!(exported["sessions"][0]["session_state"], "completed");
        let count: i64 =
            database
                .connection
                .query_row("SELECT COUNT(*) FROM live_sessions", [], |row| row.get(0))?;
        assert_eq!(count, 0);
        Ok(())
    }
}
