CREATE TABLE round_audit (
    session_id TEXT NOT NULL,
    round_sequence INTEGER NOT NULL CHECK (round_sequence BETWEEN 1 AND 9007199254740991),
    session_revision INTEGER NOT NULL,
    round_id TEXT NOT NULL,
    command_id TEXT UNIQUE CHECK (command_id IS NULL OR length(command_id) BETWEEN 1 AND 256),
    event_type TEXT NOT NULL CHECK (length(event_type) BETWEEN 1 AND 64),
    schema_version INTEGER NOT NULL CHECK (schema_version > 0),
    event_json TEXT NOT NULL CHECK (json_valid(event_json) AND json_type(event_json)='object'),
    checksum_sha256 TEXT NOT NULL CHECK (length(checksum_sha256)=64 AND checksum_sha256 NOT GLOB '*[^0-9a-f]*'),
    PRIMARY KEY (session_id,round_sequence),
    FOREIGN KEY (session_id,session_revision) REFERENCES session_audit(session_id,session_revision) ON DELETE CASCADE,
    FOREIGN KEY (session_id,round_id) REFERENCES rounds(session_id,round_id) ON DELETE CASCADE
) STRICT;
