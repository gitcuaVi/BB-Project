CREATE TABLE runtime_snapshots (
    session_id TEXT NOT NULL,
    snapshot_number INTEGER NOT NULL CHECK (snapshot_number BETWEEN 1 AND 9007199254740991),
    session_revision INTEGER NOT NULL,
    round_sequence INTEGER NOT NULL CHECK (round_sequence BETWEEN 0 AND 9007199254740991),
    schema_version INTEGER NOT NULL CHECK (schema_version > 0),
    snapshot_json TEXT NOT NULL CHECK (json_valid(snapshot_json) AND json_type(snapshot_json)='object'),
    checksum_sha256 TEXT NOT NULL CHECK (length(checksum_sha256)=64 AND checksum_sha256 NOT GLOB '*[^0-9a-f]*'),
    PRIMARY KEY (session_id,snapshot_number),
    FOREIGN KEY (session_id,session_revision) REFERENCES session_audit(session_id,session_revision) ON DELETE CASCADE
) STRICT;
