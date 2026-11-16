-- Frozen schema v1 + seeded session, created for WP 02.01; do not regenerate on migration changes.
CREATE TABLE app_settings (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    locale TEXT NOT NULL DEFAULT 'vi-VN' CHECK (length(locale) BETWEEN 1 AND 64),
    raw_comment_retention_hours INTEGER NOT NULL DEFAULT 0 CHECK (raw_comment_retention_hours BETWEEN 0 AND 8760),
    audio_volume_percent INTEGER NOT NULL DEFAULT 100 CHECK (audio_volume_percent BETWEEN 0 AND 100)
) STRICT;
INSERT INTO app_settings (singleton) VALUES (1);

-- Metadata only. Credentials remain in the OS vault.
CREATE TABLE cloud_accounts (
    account_id TEXT PRIMARY KEY NOT NULL CHECK (length(account_id) BETWEEN 1 AND 256),
    credential_vault_ref TEXT NOT NULL CHECK (length(credential_vault_ref) BETWEEN 1 AND 512)
) STRICT;
CREATE TABLE devices (
    device_id TEXT PRIMARY KEY NOT NULL CHECK (length(device_id) BETWEEN 1 AND 256),
    account_id TEXT NOT NULL REFERENCES cloud_accounts(account_id) ON DELETE CASCADE,
    credential_vault_ref TEXT NOT NULL CHECK (length(credential_vault_ref) BETWEEN 1 AND 512)
) STRICT;
CREATE INDEX devices_account ON devices(account_id);

CREATE TABLE content_packages (
    package_id TEXT PRIMARY KEY NOT NULL CHECK (length(package_id) BETWEEN 1 AND 256),
    game_pack_id TEXT NOT NULL CHECK (length(game_pack_id) BETWEEN 1 AND 256),
    game_pack_version TEXT NOT NULL CHECK (length(game_pack_version) BETWEEN 1 AND 64),
    manifest_json TEXT NOT NULL CHECK (json_valid(manifest_json) AND json_type(manifest_json) = 'object'),
    manifest_sha256 TEXT NOT NULL CHECK (length(manifest_sha256) = 64 AND manifest_sha256 NOT GLOB '*[^0-9a-f]*'),
    status TEXT NOT NULL CHECK (status IN ('downloading','ready','deprecated','revoked')),
    UNIQUE (game_pack_id, game_pack_version)
) STRICT;
CREATE TABLE game_packs (
    package_id TEXT PRIMARY KEY NOT NULL REFERENCES content_packages(package_id) ON DELETE CASCADE,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 256),
    category_id TEXT NOT NULL CHECK (length(category_id) BETWEEN 1 AND 256)
) STRICT;
CREATE TABLE questions (
    package_id TEXT NOT NULL REFERENCES game_packs(package_id) ON DELETE CASCADE,
    question_id TEXT NOT NULL CHECK (length(question_id) BETWEEN 1 AND 256),
    position INTEGER NOT NULL CHECK (position BETWEEN 1 AND 500),
    question_json TEXT NOT NULL CHECK (json_valid(question_json) AND json_type(question_json) = 'object'),
    PRIMARY KEY (package_id, question_id),
    UNIQUE (package_id, position)
) STRICT;

CREATE TABLE live_sessions (
    session_id TEXT PRIMARY KEY NOT NULL CHECK (length(session_id) BETWEEN 1 AND 256),
    package_id TEXT NOT NULL REFERENCES content_packages(package_id) ON DELETE RESTRICT,
    session_state TEXT NOT NULL CHECK (session_state IN ('active','paused','completed','aborted')),
    started_at TEXT NOT NULL CHECK (length(started_at) >= 20 AND substr(started_at,-1) = 'Z'),
    ended_at TEXT CHECK (ended_at IS NULL OR (length(ended_at) >= 20 AND substr(ended_at,-1) = 'Z')),
    UNIQUE (session_id, package_id)
) STRICT;
CREATE TABLE rounds (
    round_id TEXT PRIMARY KEY NOT NULL CHECK (length(round_id) BETWEEN 1 AND 256),
    session_id TEXT NOT NULL,
    package_id TEXT NOT NULL,
    question_id TEXT NOT NULL,
    round_number INTEGER NOT NULL CHECK (round_number BETWEEN 1 AND 500),
    round_state TEXT NOT NULL CHECK (round_state IN ('idle','preparing','countdown','accepting_answers','scoring','announcing','showing_result')),
    clock_epoch_id TEXT NOT NULL CHECK (length(clock_epoch_id) BETWEEN 1 AND 256),
    accept_from_monotonic_ms INTEGER CHECK (accept_from_monotonic_ms BETWEEN 0 AND 9007199254740991),
    accept_until_monotonic_ms INTEGER CHECK (accept_until_monotonic_ms BETWEEN 0 AND 9007199254740991),
    CHECK ((accept_from_monotonic_ms IS NULL AND accept_until_monotonic_ms IS NULL) OR
           (accept_from_monotonic_ms IS NOT NULL AND accept_until_monotonic_ms IS NOT NULL AND accept_until_monotonic_ms > accept_from_monotonic_ms)),
    UNIQUE (session_id, round_number),
    UNIQUE (session_id, round_id),
    FOREIGN KEY (session_id, package_id) REFERENCES live_sessions(session_id, package_id) ON DELETE CASCADE,
    FOREIGN KEY (package_id, question_id) REFERENCES questions(package_id, question_id) ON DELETE RESTRICT
) STRICT;

-- Dedup metadata, never a raw platform payload or raw chat body.
CREATE TABLE platform_events (
    platform_event_row_id INTEGER PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES live_sessions(session_id) ON DELETE CASCADE,
    platform TEXT NOT NULL CHECK (platform IN ('youtube','tiktok','simulator')),
    event_id TEXT NOT NULL CHECK (length(event_id) BETWEEN 1 AND 256),
    event_type TEXT NOT NULL CHECK (event_type IN ('comment','gift','like_batch','follow','share','join','subscription','connector_status')),
    platform_user_id TEXT CHECK (platform_user_id IS NULL OR length(platform_user_id) BETWEEN 1 AND 256),
    clock_epoch_id TEXT NOT NULL CHECK (length(clock_epoch_id) BETWEEN 1 AND 256),
    received_monotonic_ms INTEGER NOT NULL CHECK (received_monotonic_ms BETWEEN 0 AND 9007199254740991),
    UNIQUE (session_id, platform, event_id)
) STRICT;
CREATE UNIQUE INDEX platform_events_dedup ON platform_events(platform, event_id);
CREATE INDEX platform_events_session ON platform_events(session_id, platform_event_row_id);

CREATE TABLE answers (
    answer_row_id INTEGER PRIMARY KEY,
    session_id TEXT NOT NULL,
    round_id TEXT NOT NULL,
    platform TEXT NOT NULL,
    event_id TEXT NOT NULL,
    platform_user_id TEXT NOT NULL CHECK (length(platform_user_id) BETWEEN 1 AND 256),
    is_correct INTEGER NOT NULL CHECK (is_correct IN (0,1)),
    reason_code TEXT NOT NULL CHECK (length(reason_code) BETWEEN 1 AND 64),
    response_time_ms INTEGER CHECK (response_time_ms BETWEEN 0 AND 86400000),
    score INTEGER NOT NULL CHECK (score BETWEEN 0 AND 9007199254740991),
    UNIQUE (platform, event_id),
    FOREIGN KEY (session_id, round_id) REFERENCES rounds(session_id, round_id) ON DELETE CASCADE,
    FOREIGN KEY (session_id, platform, event_id) REFERENCES platform_events(session_id, platform, event_id) ON DELETE CASCADE
) STRICT;
CREATE INDEX answers_round_user ON answers(round_id, platform_user_id);

CREATE TABLE round_results (
    round_id TEXT PRIMARY KEY NOT NULL,
    session_id TEXT NOT NULL,
    result_json TEXT NOT NULL CHECK (json_valid(result_json) AND json_type(result_json) = 'object'),
    FOREIGN KEY (session_id, round_id) REFERENCES rounds(session_id, round_id) ON DELETE CASCADE
) STRICT;
CREATE TABLE leaderboard_entries (
    session_id TEXT NOT NULL REFERENCES live_sessions(session_id) ON DELETE CASCADE,
    platform TEXT NOT NULL CHECK (platform IN ('youtube','tiktok','simulator')),
    platform_user_id TEXT NOT NULL CHECK (length(platform_user_id) BETWEEN 1 AND 256),
    total_score INTEGER NOT NULL CHECK (total_score BETWEEN 0 AND 9007199254740991),
    correct_answers INTEGER NOT NULL CHECK (correct_answers BETWEEN 0 AND 500),
    total_response_time_ms INTEGER NOT NULL CHECK (total_response_time_ms BETWEEN 0 AND 9007199254740991),
    PRIMARY KEY (session_id, platform, platform_user_id)
) STRICT;
CREATE TABLE voice_jobs (
    voice_job_id TEXT PRIMARY KEY NOT NULL CHECK (length(voice_job_id) BETWEEN 1 AND 256),
    session_id TEXT NOT NULL,
    round_id TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('queued','generating','playing','completed','failed','cancelled','timed_out')),
    attempt_count INTEGER NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
    FOREIGN KEY (session_id, round_id) REFERENCES rounds(session_id, round_id) ON DELETE CASCADE
) STRICT;
CREATE INDEX voice_jobs_pending ON voice_jobs(status, session_id);

CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY CHECK (version > 0), name TEXT NOT NULL, up_sql TEXT NOT NULL, down_sql TEXT NOT NULL) STRICT;
INSERT INTO schema_migrations VALUES (1,'local_game_storage','CREATE TABLE app_settings (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    locale TEXT NOT NULL DEFAULT ''vi-VN'' CHECK (length(locale) BETWEEN 1 AND 64),
    raw_comment_retention_hours INTEGER NOT NULL DEFAULT 0 CHECK (raw_comment_retention_hours BETWEEN 0 AND 8760),
    audio_volume_percent INTEGER NOT NULL DEFAULT 100 CHECK (audio_volume_percent BETWEEN 0 AND 100)
) STRICT;
INSERT INTO app_settings (singleton) VALUES (1);

-- Metadata only. Credentials remain in the OS vault.
CREATE TABLE cloud_accounts (
    account_id TEXT PRIMARY KEY NOT NULL CHECK (length(account_id) BETWEEN 1 AND 256),
    credential_vault_ref TEXT NOT NULL CHECK (length(credential_vault_ref) BETWEEN 1 AND 512)
) STRICT;
CREATE TABLE devices (
    device_id TEXT PRIMARY KEY NOT NULL CHECK (length(device_id) BETWEEN 1 AND 256),
    account_id TEXT NOT NULL REFERENCES cloud_accounts(account_id) ON DELETE CASCADE,
    credential_vault_ref TEXT NOT NULL CHECK (length(credential_vault_ref) BETWEEN 1 AND 512)
) STRICT;
CREATE INDEX devices_account ON devices(account_id);

CREATE TABLE content_packages (
    package_id TEXT PRIMARY KEY NOT NULL CHECK (length(package_id) BETWEEN 1 AND 256),
    game_pack_id TEXT NOT NULL CHECK (length(game_pack_id) BETWEEN 1 AND 256),
    game_pack_version TEXT NOT NULL CHECK (length(game_pack_version) BETWEEN 1 AND 64),
    manifest_json TEXT NOT NULL CHECK (json_valid(manifest_json) AND json_type(manifest_json) = ''object''),
    manifest_sha256 TEXT NOT NULL CHECK (length(manifest_sha256) = 64 AND manifest_sha256 NOT GLOB ''*[^0-9a-f]*''),
    status TEXT NOT NULL CHECK (status IN (''downloading'',''ready'',''deprecated'',''revoked'')),
    UNIQUE (game_pack_id, game_pack_version)
) STRICT;
CREATE TABLE game_packs (
    package_id TEXT PRIMARY KEY NOT NULL REFERENCES content_packages(package_id) ON DELETE CASCADE,
    title TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 256),
    category_id TEXT NOT NULL CHECK (length(category_id) BETWEEN 1 AND 256)
) STRICT;
CREATE TABLE questions (
    package_id TEXT NOT NULL REFERENCES game_packs(package_id) ON DELETE CASCADE,
    question_id TEXT NOT NULL CHECK (length(question_id) BETWEEN 1 AND 256),
    position INTEGER NOT NULL CHECK (position BETWEEN 1 AND 500),
    question_json TEXT NOT NULL CHECK (json_valid(question_json) AND json_type(question_json) = ''object''),
    PRIMARY KEY (package_id, question_id),
    UNIQUE (package_id, position)
) STRICT;

CREATE TABLE live_sessions (
    session_id TEXT PRIMARY KEY NOT NULL CHECK (length(session_id) BETWEEN 1 AND 256),
    package_id TEXT NOT NULL REFERENCES content_packages(package_id) ON DELETE RESTRICT,
    session_state TEXT NOT NULL CHECK (session_state IN (''active'',''paused'',''completed'',''aborted'')),
    started_at TEXT NOT NULL CHECK (length(started_at) >= 20 AND substr(started_at,-1) = ''Z''),
    ended_at TEXT CHECK (ended_at IS NULL OR (length(ended_at) >= 20 AND substr(ended_at,-1) = ''Z'')),
    UNIQUE (session_id, package_id)
) STRICT;
CREATE TABLE rounds (
    round_id TEXT PRIMARY KEY NOT NULL CHECK (length(round_id) BETWEEN 1 AND 256),
    session_id TEXT NOT NULL,
    package_id TEXT NOT NULL,
    question_id TEXT NOT NULL,
    round_number INTEGER NOT NULL CHECK (round_number BETWEEN 1 AND 500),
    round_state TEXT NOT NULL CHECK (round_state IN (''idle'',''preparing'',''countdown'',''accepting_answers'',''scoring'',''announcing'',''showing_result'')),
    clock_epoch_id TEXT NOT NULL CHECK (length(clock_epoch_id) BETWEEN 1 AND 256),
    accept_from_monotonic_ms INTEGER CHECK (accept_from_monotonic_ms BETWEEN 0 AND 9007199254740991),
    accept_until_monotonic_ms INTEGER CHECK (accept_until_monotonic_ms BETWEEN 0 AND 9007199254740991),
    CHECK ((accept_from_monotonic_ms IS NULL AND accept_until_monotonic_ms IS NULL) OR
           (accept_from_monotonic_ms IS NOT NULL AND accept_until_monotonic_ms IS NOT NULL AND accept_until_monotonic_ms > accept_from_monotonic_ms)),
    UNIQUE (session_id, round_number),
    UNIQUE (session_id, round_id),
    FOREIGN KEY (session_id, package_id) REFERENCES live_sessions(session_id, package_id) ON DELETE CASCADE,
    FOREIGN KEY (package_id, question_id) REFERENCES questions(package_id, question_id) ON DELETE RESTRICT
) STRICT;

-- Dedup metadata, never a raw platform payload or raw chat body.
CREATE TABLE platform_events (
    platform_event_row_id INTEGER PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES live_sessions(session_id) ON DELETE CASCADE,
    platform TEXT NOT NULL CHECK (platform IN (''youtube'',''tiktok'',''simulator'')),
    event_id TEXT NOT NULL CHECK (length(event_id) BETWEEN 1 AND 256),
    event_type TEXT NOT NULL CHECK (event_type IN (''comment'',''gift'',''like_batch'',''follow'',''share'',''join'',''subscription'',''connector_status'')),
    platform_user_id TEXT CHECK (platform_user_id IS NULL OR length(platform_user_id) BETWEEN 1 AND 256),
    clock_epoch_id TEXT NOT NULL CHECK (length(clock_epoch_id) BETWEEN 1 AND 256),
    received_monotonic_ms INTEGER NOT NULL CHECK (received_monotonic_ms BETWEEN 0 AND 9007199254740991),
    UNIQUE (session_id, platform, event_id)
) STRICT;
CREATE UNIQUE INDEX platform_events_dedup ON platform_events(platform, event_id);
CREATE INDEX platform_events_session ON platform_events(session_id, platform_event_row_id);

CREATE TABLE answers (
    answer_row_id INTEGER PRIMARY KEY,
    session_id TEXT NOT NULL,
    round_id TEXT NOT NULL,
    platform TEXT NOT NULL,
    event_id TEXT NOT NULL,
    platform_user_id TEXT NOT NULL CHECK (length(platform_user_id) BETWEEN 1 AND 256),
    is_correct INTEGER NOT NULL CHECK (is_correct IN (0,1)),
    reason_code TEXT NOT NULL CHECK (length(reason_code) BETWEEN 1 AND 64),
    response_time_ms INTEGER CHECK (response_time_ms BETWEEN 0 AND 86400000),
    score INTEGER NOT NULL CHECK (score BETWEEN 0 AND 9007199254740991),
    UNIQUE (platform, event_id),
    FOREIGN KEY (session_id, round_id) REFERENCES rounds(session_id, round_id) ON DELETE CASCADE,
    FOREIGN KEY (session_id, platform, event_id) REFERENCES platform_events(session_id, platform, event_id) ON DELETE CASCADE
) STRICT;
CREATE INDEX answers_round_user ON answers(round_id, platform_user_id);

CREATE TABLE round_results (
    round_id TEXT PRIMARY KEY NOT NULL,
    session_id TEXT NOT NULL,
    result_json TEXT NOT NULL CHECK (json_valid(result_json) AND json_type(result_json) = ''object''),
    FOREIGN KEY (session_id, round_id) REFERENCES rounds(session_id, round_id) ON DELETE CASCADE
) STRICT;
CREATE TABLE leaderboard_entries (
    session_id TEXT NOT NULL REFERENCES live_sessions(session_id) ON DELETE CASCADE,
    platform TEXT NOT NULL CHECK (platform IN (''youtube'',''tiktok'',''simulator'')),
    platform_user_id TEXT NOT NULL CHECK (length(platform_user_id) BETWEEN 1 AND 256),
    total_score INTEGER NOT NULL CHECK (total_score BETWEEN 0 AND 9007199254740991),
    correct_answers INTEGER NOT NULL CHECK (correct_answers BETWEEN 0 AND 500),
    total_response_time_ms INTEGER NOT NULL CHECK (total_response_time_ms BETWEEN 0 AND 9007199254740991),
    PRIMARY KEY (session_id, platform, platform_user_id)
) STRICT;
CREATE TABLE voice_jobs (
    voice_job_id TEXT PRIMARY KEY NOT NULL CHECK (length(voice_job_id) BETWEEN 1 AND 256),
    session_id TEXT NOT NULL,
    round_id TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN (''queued'',''generating'',''playing'',''completed'',''failed'',''cancelled'',''timed_out'')),
    attempt_count INTEGER NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
    FOREIGN KEY (session_id, round_id) REFERENCES rounds(session_id, round_id) ON DELETE CASCADE
) STRICT;
CREATE INDEX voice_jobs_pending ON voice_jobs(status, session_id);
','DROP TABLE voice_jobs;
DROP TABLE leaderboard_entries;
DROP TABLE round_results;
DROP TABLE answers;
DROP TABLE platform_events;
DROP TABLE rounds;
DROP TABLE live_sessions;
DROP TABLE questions;
DROP TABLE game_packs;
DROP TABLE content_packages;
DROP TABLE devices;
DROP TABLE cloud_accounts;
DROP TABLE app_settings;
');
INSERT INTO content_packages (package_id,game_pack_id,game_pack_version,manifest_json,manifest_sha256,status)
VALUES ('package-1','pack-1','1.0.0','{}','aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa','ready');
INSERT INTO game_packs (package_id,title,category_id) VALUES ('package-1','Test pack','category-1');
INSERT INTO questions (package_id,question_id,position,question_json) VALUES ('package-1','question-1',1,'{}');
INSERT INTO live_sessions (session_id,package_id,session_state,started_at)
VALUES ('session-1','package-1','active','2026-11-15T00:00:00.000Z');
INSERT INTO rounds (round_id,session_id,package_id,question_id,round_number,round_state,clock_epoch_id)
VALUES ('round-1','session-1','package-1','question-1',1,'preparing','runtime-1');
INSERT INTO platform_events (session_id,platform,event_id,event_type,platform_user_id,clock_epoch_id,received_monotonic_ms)
VALUES ('session-1','simulator','event-1','comment','viewer-1','runtime-1',1000);
