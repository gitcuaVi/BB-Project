CREATE TABLE event_log (
    session_id TEXT NOT NULL REFERENCES live_sessions(session_id) ON DELETE CASCADE,
    sequence_number INTEGER NOT NULL CHECK (sequence_number BETWEEN 1 AND 9007199254740991),
    event_id TEXT NOT NULL CHECK (length(event_id) BETWEEN 1 AND 256),
    event_type TEXT NOT NULL CHECK (length(event_type) BETWEEN 1 AND 64),
    schema_version INTEGER NOT NULL CHECK (schema_version > 0),
    occurred_at TEXT NOT NULL CHECK (length(occurred_at) >= 20 AND substr(occurred_at,-1) = 'Z'),
    payload_json TEXT NOT NULL CHECK (json_valid(payload_json) AND json_type(payload_json) = 'object'),
    PRIMARY KEY (session_id, sequence_number),
    UNIQUE (session_id, event_id)
) STRICT;
CREATE TABLE snapshots (
    session_id TEXT NOT NULL REFERENCES live_sessions(session_id) ON DELETE CASCADE,
    snapshot_version INTEGER NOT NULL CHECK (snapshot_version BETWEEN 1 AND 9007199254740991),
    last_event_sequence INTEGER NOT NULL CHECK (last_event_sequence BETWEEN 0 AND 9007199254740991),
    clock_epoch_id TEXT NOT NULL CHECK (length(clock_epoch_id) BETWEEN 1 AND 256),
    schema_version INTEGER NOT NULL CHECK (schema_version > 0),
    snapshot_json TEXT NOT NULL CHECK (json_valid(snapshot_json) AND json_type(snapshot_json) = 'object'),
    checksum_sha256 TEXT NOT NULL CHECK (length(checksum_sha256) = 64 AND checksum_sha256 NOT GLOB '*[^0-9a-f]*'),
    PRIMARY KEY (session_id, snapshot_version)
) STRICT;
CREATE TABLE sync_checkpoints (
    device_id TEXT NOT NULL REFERENCES devices(device_id) ON DELETE CASCADE,
    feed TEXT NOT NULL CHECK (length(feed) BETWEEN 1 AND 64),
    cursor TEXT NOT NULL CHECK (length(cursor) BETWEEN 1 AND 2048),
    PRIMARY KEY (device_id, feed)
) STRICT;
