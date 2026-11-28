//! Local pack picker. Questions stay in the Engine repository.

use crate::{LocalDatabase, PersistenceError, sessions::load_pack};
use live_quiz_game_engine::{GamePackId, PackVersion};
use rusqlite::{Connection, OptionalExtension, Row, TransactionBehavior, params};

const PAGE_SIZE: u32 = 25;
// Keep the same availability rule as the Engine and omit packs with no enabled questions.
const OPTIONS: &str = "SELECT p.package_id, p.game_pack_id, p.game_pack_version, g.title,
      p.status='deprecated' OR coalesce(c.status=1,0)
    FROM content_packages p JOIN game_packs g USING(package_id)
    LEFT JOIN catalog_versions c USING(package_id)
    WHERE p.status IN ('ready','deprecated') AND coalesce(c.status,0)<>2
      AND EXISTS(SELECT 1 FROM questions q WHERE q.package_id=p.package_id
                 AND json_extract(q.question_json,'$.is_enabled')=1)";

#[derive(Debug, PartialEq, Eq)]
pub struct PackSummary {
    pub package_id: String,
    pub game_pack_id: String,
    pub version: String,
    pub title: String,
    pub is_deprecated: bool,
}

#[derive(Debug)]
pub struct InstalledPackPage {
    pub packs: Vec<PackSummary>,
    pub selected: Option<PackSummary>,
    pub next_after: Option<String>,
}

impl LocalDatabase {
    pub fn installed_pack_page(
        &mut self,
        after: Option<&str>,
    ) -> Result<InstalledPackPage, PersistenceError> {
        if after.is_some_and(|id| !(1..=256).contains(&id.chars().count())) {
            return Err(PersistenceError::GamePackUnavailable);
        }
        let transaction = self
            .connection
            .transaction()
            .map_err(|source| PersistenceError::sql("begin installed package read", source))?;
        let sql =
            format!("{OPTIONS} AND (?1 IS NULL OR p.package_id>?1) ORDER BY p.package_id LIMIT ?2");
        let mut packs = {
            let mut statement = transaction.prepare(&sql).map_err(|source| {
                PersistenceError::sql("prepare installed package page", source)
            })?;
            statement
                .query_map(params![after, PAGE_SIZE + 1], summary)
                .and_then(Iterator::collect::<rusqlite::Result<Vec<_>>>)
                .map_err(|source| PersistenceError::sql("read installed package page", source))?
        };
        let next_after = if packs.len() > PAGE_SIZE as usize {
            packs.truncate(PAGE_SIZE as usize);
            packs.last().map(|pack| pack.package_id.clone())
        } else {
            None
        };
        Ok(InstalledPackPage {
            packs,
            next_after,
            selected: selected(&transaction)?,
        })
    }

    pub fn selected_pack(&self) -> Result<Option<PackSummary>, PersistenceError> {
        selected(&self.connection)
    }

    pub fn select_installed_pack(
        &mut self,
        package_id: &str,
    ) -> Result<PackSummary, PersistenceError> {
        if !(1..=256).contains(&package_id.chars().count()) {
            return Err(PersistenceError::GamePackUnavailable);
        }
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|source| PersistenceError::sql("begin installed package selection", source))?;
        let pack = transaction
            .query_row(
                &format!("{OPTIONS} AND p.package_id=?1"),
                [package_id],
                summary,
            )
            .optional()
            .map_err(|source| PersistenceError::sql("find selected package", source))?
            .ok_or(PersistenceError::GamePackUnavailable)?;
        let id = GamePackId::new(&pack.game_pack_id)
            .map_err(|_| PersistenceError::GamePackUnavailable)?;
        let version =
            PackVersion::new(&pack.version).map_err(|_| PersistenceError::GamePackUnavailable)?;
        load_pack(&transaction, &id, &version)?;
        transaction.execute("UPDATE app_settings SET selected_package_id=?1 WHERE singleton=1 AND selected_package_id IS NOT ?1", [package_id])
            .map_err(|source| PersistenceError::sql("save selected package", source))?;
        transaction
            .commit()
            .map_err(|source| PersistenceError::sql("commit selected package", source))?;
        Ok(pack)
    }
}

fn selected(connection: &Connection) -> Result<Option<PackSummary>, PersistenceError> {
    connection.query_row(&format!("{OPTIONS} AND p.package_id=(SELECT selected_package_id FROM app_settings WHERE singleton=1)"), [], summary)
        .optional().map_err(|source| PersistenceError::sql("read selected package", source))
}

fn summary(row: &Row<'_>) -> rusqlite::Result<PackSummary> {
    Ok(PackSummary {
        package_id: row.get(0)?,
        game_pack_id: row.get(1)?,
        version: row.get(2)?,
        title: row.get(3)?,
        is_deprecated: row.get(4)?,
    })
}
