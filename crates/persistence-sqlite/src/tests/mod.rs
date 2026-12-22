mod diagnostics;
mod idempotency;
mod migrations;
mod privacy;
mod recovery;
mod repository;
mod rounds;
mod runtime_recovery;
mod schema;
mod session_images;
mod sessions;
mod settings;

use crate::LocalDatabase;
use rusqlite::Connection;
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

fn table_exists(connection: &Connection, table: &str) -> rusqlite::Result<bool> {
    connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name=?1)",
        [table],
        |row| row.get(0),
    )
}

fn seed_session(database: &LocalDatabase) -> rusqlite::Result<()> {
    database
        .connection
        .execute_batch(include_str!("../../tests/fixtures/session.sql"))
}
