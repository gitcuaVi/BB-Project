use super::*;
use live_quiz_game_engine::{SessionEvent, rounds::RoundEvent};

/// Stream in causal order: lifecycle revision N, then rounds produced under revision N.
/// UTC and old monotonic epochs never establish ordering across restarts.
pub(super) fn replay(
    connection: &Connection,
    id: &SessionId,
    mut state: Option<RuntimeSnapshot>,
    limit: Option<(u64, u64)>,
) -> Result<(RuntimeSnapshot, usize), PersistenceError> {
    let (revision, sequence) = state
        .as_ref()
        .map(|s| (s.session.revision().get(), s.session.round_sequence().get()))
        .unwrap_or((0, 0));
    let (last_revision, last_sequence) =
        limit.unwrap_or((9_007_199_254_740_991, 9_007_199_254_740_991));
    let mut statement = connection.prepare("SELECT phase,CASE WHEN length(CAST(payload AS BLOB))<=?6 THEN payload END,digest FROM (
        SELECT session_revision revision,0 phase,0 sequence,event_json payload,checksum_sha256 digest FROM session_audit WHERE session_id=?1 AND session_revision>?2 AND session_revision<=?4
        UNION ALL SELECT session_revision,1,round_sequence,event_json,checksum_sha256 FROM round_audit WHERE session_id=?1 AND round_sequence>?3 AND round_sequence<=?5
        ) ORDER BY revision,phase,sequence")
        .map_err(|source| PersistenceError::sql("prepare runtime causal replay", source))?;
    let mut rows = statement
        .query(params![
            id.as_str(),
            revision as i64,
            sequence as i64,
            last_revision as i64,
            last_sequence as i64,
            MAX_JSON_BYTES as i64
        ])
        .map_err(|source| PersistenceError::sql("query runtime causal replay", source))?;
    let mut count = 0;
    while let Some(row) = rows
        .next()
        .map_err(|source| PersistenceError::sql("read runtime replay", source))?
    {
        let phase: i64 = row
            .get(0)
            .map_err(|source| PersistenceError::sql("decode runtime phase", source))?;
        let payload: Option<String> = row
            .get(1)
            .map_err(|source| PersistenceError::sql("decode runtime payload", source))?;
        let digest: String = row
            .get(2)
            .map_err(|source| PersistenceError::sql("decode runtime digest", source))?;
        let payload = payload.ok_or(PersistenceError::PayloadTooLarge)?;
        if checksum(&payload) != digest {
            return Err(integrity("runtime journal checksum"));
        }
        if phase == 0 {
            let event: SessionEvent = serde_json::from_str(&payload).map_err(|source| {
                PersistenceError::Serialization {
                    operation: "decode runtime lifecycle",
                    source,
                }
            })?;
            event
                .validate_after(state.as_ref().map(|s| &s.session))
                .map_err(|source| PersistenceError::SessionLifecycle { source })?;
            let round = state.as_ref().and_then(|s| s.round.clone());
            let next = RuntimeSnapshot {
                schema_version: 1,
                session: event.snapshot().clone(),
                round,
            };
            next.validate()
                .map_err(|source| PersistenceError::RoundLifecycle { source })?;
            state = Some(next);
        } else {
            let event: RoundEvent = serde_json::from_str(&payload).map_err(|source| {
                PersistenceError::Serialization {
                    operation: "decode runtime round",
                    source,
                }
            })?;
            let current = state
                .as_mut()
                .ok_or_else(|| integrity("round before session"))?;
            if event.checkpoint().session_revision() != current.session.revision() {
                return Err(integrity("runtime causal revision"));
            }
            event
                .validate_after(current.round.as_ref())
                .map_err(|source| PersistenceError::RoundLifecycle { source })?;
            current.session = current
                .session
                .clone()
                .with_round_checkpoint(event.checkpoint())
                .map_err(|source| PersistenceError::RoundLifecycle { source })?;
            current.round = Some(event.checkpoint().clone());
        }
        count += 1;
    }
    let state = state.ok_or_else(|| integrity("missing runtime session"))?;
    state
        .validate()
        .map_err(|source| PersistenceError::RoundLifecycle { source })?;
    if let Some((rev, seq)) = limit {
        if state.session.revision().get() != rev || state.session.round_sequence().get() != seq {
            return Err(integrity("runtime checkpoint cursor"));
        }
    }
    Ok((state, count))
}
