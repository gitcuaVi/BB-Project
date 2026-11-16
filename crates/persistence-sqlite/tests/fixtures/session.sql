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
