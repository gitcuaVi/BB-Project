CREATE TABLE session_audit (
    session_id TEXT NOT NULL REFERENCES live_sessions(session_id) ON DELETE CASCADE,
    session_revision INTEGER NOT NULL CHECK (session_revision BETWEEN 1 AND 9007199254740991),
    command_id TEXT NOT NULL UNIQUE CHECK (length(command_id) BETWEEN 1 AND 256),
    event_type TEXT NOT NULL CHECK (event_type IN ('session_started','session_paused','session_resumed','session_completed','session_aborted')),
    schema_version INTEGER NOT NULL CHECK (schema_version > 0),
    event_json TEXT NOT NULL CHECK (json_valid(event_json) AND json_type(event_json)='object'),
    checksum_sha256 TEXT NOT NULL CHECK (length(checksum_sha256)=64 AND checksum_sha256 NOT GLOB '*[^0-9a-f]*'),
    PRIMARY KEY (session_id, session_revision)
) STRICT;
CREATE TABLE session_final_snapshots (
    session_id TEXT PRIMARY KEY NOT NULL,
    session_revision INTEGER NOT NULL,
    schema_version INTEGER NOT NULL CHECK (schema_version > 0),
    snapshot_json TEXT NOT NULL CHECK (json_valid(snapshot_json) AND json_type(snapshot_json)='object'),
    checksum_sha256 TEXT NOT NULL CHECK (length(checksum_sha256)=64 AND checksum_sha256 NOT GLOB '*[^0-9a-f]*'),
    FOREIGN KEY (session_id,session_revision) REFERENCES session_audit(session_id,session_revision) ON DELETE CASCADE
) STRICT;
