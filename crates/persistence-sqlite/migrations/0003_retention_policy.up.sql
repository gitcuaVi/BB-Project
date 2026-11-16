ALTER TABLE app_settings ADD COLUMN completed_session_retention_hours INTEGER NOT NULL DEFAULT 720
    CHECK (completed_session_retention_hours BETWEEN 0 AND 87600);
CREATE INDEX live_sessions_retention ON live_sessions(ended_at, session_id)
    WHERE session_state IN ('completed','aborted') AND ended_at IS NOT NULL;
