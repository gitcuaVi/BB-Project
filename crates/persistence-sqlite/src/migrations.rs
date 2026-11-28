use crate::PersistenceError;
use rusqlite::{Connection, TransactionBehavior, params};

pub const LATEST_SCHEMA_VERSION: u32 = 9;

struct Migration {
    version: u32,
    name: &'static str,
    up: &'static str,
    down: &'static str,
}

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        name: "local_game_storage",
        up: include_str!("../migrations/0001_local_game_storage.up.sql"),
        down: include_str!("../migrations/0001_local_game_storage.down.sql"),
    },
    Migration {
        version: 2,
        name: "recovery_and_sync",
        up: include_str!("../migrations/0002_recovery_and_sync.up.sql"),
        down: include_str!("../migrations/0002_recovery_and_sync.down.sql"),
    },
    Migration {
        version: 3,
        name: "retention_policy",
        up: include_str!("../migrations/0003_retention_policy.up.sql"),
        down: include_str!("../migrations/0003_retention_policy.down.sql"),
    },
    Migration {
        version: 4,
        name: "session_lifecycle",
        up: include_str!("../migrations/0004_session_lifecycle.up.sql"),
        down: include_str!("../migrations/0004_session_lifecycle.down.sql"),
    },
    Migration {
        version: 5,
        name: "round_runtime",
        up: include_str!("../migrations/0005_round_runtime.up.sql"),
        down: include_str!("../migrations/0005_round_runtime.down.sql"),
    },
    Migration {
        version: 6,
        name: "runtime_snapshots",
        up: include_str!("../migrations/0006_runtime_snapshots.up.sql"),
        down: include_str!("../migrations/0006_runtime_snapshots.down.sql"),
    },
    Migration {
        version: 7,
        name: "package_assets",
        up: include_str!("../migrations/0007_package_assets.up.sql"),
        down: include_str!("../migrations/0007_package_assets.down.sql"),
    },
    Migration {
        version: 8,
        name: "catalog_checkpoint",
        up: include_str!("../migrations/0008_catalog_checkpoint.up.sql"),
        down: include_str!("../migrations/0008_catalog_checkpoint.down.sql"),
    },
    Migration {
        version: 9,
        name: "pack_selection",
        up: include_str!("../migrations/0009_pack_selection.up.sql"),
        down: include_str!("../migrations/0009_pack_selection.down.sql"),
    },
];

const JOURNAL: &str = "CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY CHECK (version > 0),
    name TEXT NOT NULL,
    up_sql TEXT NOT NULL,
    down_sql TEXT NOT NULL
) STRICT;";

fn ensure_empty_schema(connection: &Connection) -> Result<(), PersistenceError> {
    let count: u32 = connection.query_row(
        "SELECT count(*) FROM sqlite_schema WHERE name NOT GLOB 'sqlite_*' AND name <> 'schema_migrations'",
        [], |row| row.get(0),
    ).map_err(|source| PersistenceError::sql("inspect unmanaged database", source))?;
    if count != 0 {
        return Err(PersistenceError::UnmanagedDatabase);
    }
    Ok(())
}

pub(crate) fn current_version(connection: &Connection) -> Result<u32, PersistenceError> {
    let has_journal: bool = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='schema_migrations')", [], |row| row.get(0),
    ).map_err(|source| PersistenceError::sql("inspect migration journal", source))?;
    if !has_journal {
        ensure_empty_schema(connection)?;
        return Ok(0);
    }
    let mut statement = connection
        .prepare("SELECT version, name, up_sql, down_sql FROM schema_migrations ORDER BY version")
        .map_err(|source| PersistenceError::sql("read migration history", source))?;
    let history = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, u32>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .map_err(|source| PersistenceError::sql("read migration history", source))?;
    let mut current = 0;
    for (index, record) in history.enumerate() {
        let (version, name, up, down) =
            record.map_err(|source| PersistenceError::sql("decode migration history", source))?;
        if version > LATEST_SCHEMA_VERSION {
            return Err(PersistenceError::NewerSchema {
                version,
                supported: LATEST_SCHEMA_VERSION,
            });
        }
        let expected = MIGRATIONS
            .get(index)
            .ok_or(PersistenceError::InvalidMigrationHistory { version })?;
        if version != expected.version
            || name != expected.name
            || up != expected.up
            || down != expected.down
        {
            return Err(PersistenceError::InvalidMigrationHistory { version });
        }
        current = version;
    }
    if current == 0 {
        ensure_empty_schema(connection)?;
    }
    Ok(current)
}

pub(crate) fn migrate_to(connection: &mut Connection, target: u32) -> Result<(), PersistenceError> {
    if target > LATEST_SCHEMA_VERSION {
        return Err(PersistenceError::UnsupportedTarget {
            target,
            latest: LATEST_SCHEMA_VERSION,
        });
    }
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|source| PersistenceError::sql("begin schema migration", source))?;
    let current = current_version(&transaction)?;
    transaction
        .execute_batch(JOURNAL)
        .map_err(|source| PersistenceError::sql("create migration journal", source))?;
    if current < target {
        for migration in MIGRATIONS
            .iter()
            .filter(|migration| migration.version > current && migration.version <= target)
        {
            transaction
                .execute_batch(migration.up)
                .map_err(|source| PersistenceError::sql("apply schema migration", source))?;
            transaction.execute("INSERT INTO schema_migrations (version,name,up_sql,down_sql) VALUES (?1,?2,?3,?4)", params![migration.version, migration.name, migration.up, migration.down])
                .map_err(|source| PersistenceError::sql("record schema migration", source))?;
        }
    } else {
        for migration in MIGRATIONS
            .iter()
            .rev()
            .filter(|migration| migration.version > target && migration.version <= current)
        {
            transaction
                .execute_batch(migration.down)
                .map_err(|source| PersistenceError::sql("reverse schema migration", source))?;
            transaction
                .execute(
                    "DELETE FROM schema_migrations WHERE version=?1",
                    [migration.version],
                )
                .map_err(|source| PersistenceError::sql("record schema rollback", source))?;
        }
    }
    transaction
        .commit()
        .map_err(|source| PersistenceError::sql("commit schema migration", source))
}
