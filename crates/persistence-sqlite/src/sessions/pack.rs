use crate::PersistenceError;
use live_quiz_domain::Question;
use live_quiz_game_engine::{
    GamePackId, PackVersion, PackageId, PinnedGamePack, PinnedGamePackRecord, SessionError,
};
use rusqlite::{Connection, OptionalExtension, params};

pub(crate) fn load_pack(
    connection: &Connection,
    id: &GamePackId,
    version: &PackVersion,
) -> Result<PinnedGamePack, PersistenceError> {
    let record:Option<(String,String)>=connection.query_row(
        "SELECT p.package_id,g.title FROM content_packages p JOIN game_packs g ON g.package_id=p.package_id
         WHERE p.game_pack_id=?1 AND p.game_pack_version=?2 AND p.status IN ('ready','deprecated')",
        params![id.as_str(),version.as_str()],|row|Ok((row.get(0)?,row.get(1)?)),
    ).optional().map_err(|source|PersistenceError::sql("load ready session pack",source))?;
    let (package_id, title) = record.ok_or(PersistenceError::GamePackUnavailable)?;
    let mut statement = connection
        .prepare(
            "SELECT question_id,question_json FROM questions WHERE package_id=?1 ORDER BY position",
        )
        .map_err(|source| PersistenceError::sql("prepare pinned questions", source))?;
    let questions = statement
        .query_map([&package_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|source| PersistenceError::sql("load pinned questions", source))?;
    let mut enabled = 0u16;
    for question in questions {
        let (id, payload) =
            question.map_err(|source| PersistenceError::sql("read pinned question", source))?;
        let question: Question =
            serde_json::from_str(&payload).map_err(|source| PersistenceError::Serialization {
                operation: "validate pinned question",
                source,
            })?;
        if question.id().as_str() != id {
            return Err(PersistenceError::GamePackUnavailable);
        }
        if question.is_enabled() {
            enabled = enabled
                .checked_add(1)
                .ok_or(PersistenceError::GamePackUnavailable)?;
        }
    }
    let package_id =
        PackageId::new(package_id).map_err(|source| PersistenceError::SessionLifecycle {
            source: SessionError::Validation(source),
        })?;
    PinnedGamePack::try_from(PinnedGamePackRecord {
        package_id,
        game_pack_id: id.clone(),
        game_pack_version: version.clone(),
        title,
        total_questions_count: enabled,
    })
    .map_err(|source| PersistenceError::SessionLifecycle {
        source: SessionError::Validation(source),
    })
}
