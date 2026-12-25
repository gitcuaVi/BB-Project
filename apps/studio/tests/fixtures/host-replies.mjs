/** What the native host answers in the situations the layout test opens the page in, one reply per command. */

const standings = {
  participants_count: 12_395,
  ranked_participants_count: 1_147,
  top: ["Nguyễn Thị Ánh Tuyết", "Kyn", "Đặng Quốc Việt", "Bảo Ngọc 2k", "minh.hoang.official", "Người xem có tên hiển thị rất dài để kiểm tra bảng xếp hạng",
    "澳大利亚的首都是哪座城市", "Trần Gia Hân", "Tuấn", "🎉🔥😂👏"].map((display_name, index) => ({ rank: index + 1, display_name, total_score: 12_410 - index * 1_115, correct_answers_count: 111 - index })),
};
const round = (round_state, actions, extra = {}) => ({
  cursor: { session_id: "session-1", session_revision: 4, round_sequence: 12 },
  session_state: "active",
  round_state,
  actions,
  needs_recovery: false,
  standings,
  voice: { available: true, is_muted: false, mute_revision: 0 },
  ...extra,
});
const youtube = (extra = {}) => ({ availability: "ready", is_connected: false, is_connecting: false, selected_broadcast_title: null, ...extra });
const chat = (extra = {}) => ({
  phase: "idle", health: null, error_code: null, accepted_comments: 0, duplicate_events: 0, rejected_events: 0, invalid_events: 0,
  pages_read: 0, quota_units_estimate: 0, daily_quota_units: 10_000, ...extra,
});
const obs = (extra = {}) => ({ is_connected: false, is_reconnecting: false, obs_version: null, music_input: null, error_code: null, restore_pending: false, ...extra });
const secrets = (isConfigured) => ["openai_api_key", "obs_websocket_password"].map((kind) => ({ kind, is_configured: isConfigured }));
const cloudPack = (game_pack_id, extra = {}) => ({
  package_id: `cloud-${game_pack_id}`, game_pack_id, game_pack_version: "10.12.3", is_installed: false, is_deprecated: false, requires_studio_update: false, ...extra,
});

const firstRun = {
  activation_state: "awaiting_code",
  pack_picker_page: { packs: [], selected: null, next_after: null },
  cloud_catalog_page: { packs: [], next_after: null },
  round_control_status: null,
  simulator_session_status: null,
  public_settings: { audio_volume_percent: 100, raw_comment_retention_hours: 0, completed_session_retention_hours: 720 },
  youtube_status: youtube(),
  youtube_live_status: chat(),
  live_sources: [],
  obs_status: obs(),
  obs_settings: null,
  secret_status: secrets(false),
  obs_browser_source_health: { link: "awaiting_url", reconnects: 0, offline_for_ms: null },
};

/** Tên bộ câu hỏi dài hết mức contract cho phép (200 ký tự). */
const LONGEST_PACK_TITLE = "Thành ngữ, tục ngữ Việt Nam và những câu đố dân gian dành cho cả gia đình. ".repeat(3).slice(0, 199).padEnd(200, "!");
const longTitle = { package_id: "pack-1", version: "10.12.3", title: LONGEST_PACK_TITLE, is_deprecated: true };
const onAir = {
  ...firstRun,
  activation_state: "activated",
  pack_picker_page: { packs: [longTitle], selected: longTitle, next_after: "pack-1" },
  cloud_catalog_page: {
    packs: [
      cloudPack("vietnamese-idioms-and-folk-riddles-for-the-whole-family-2026"),
      cloudPack("household-objects", { is_installed: true, is_deprecated: true, requires_studio_update: true }),
    ],
    next_after: "cloud-household-objects",
  },
  round_control_status: round("accepting_answers", ["close", "skip"]),
  youtube_status: youtube({ is_connected: true, selected_broadcast_title: "Đố vui tối thứ Năm cùng Kyn: thành ngữ, tục ngữ và câu đố dân gian" }),
  youtube_live_status: chat({ phase: "running", health: "connected", accepted_comments: 128_412, duplicate_events: 1_200, rejected_events: 9_600, invalid_events: 14, quota_units_estimate: 2_060 }),
  live_sources: [{ platform: "youtube", status: "connected" }],
  obs_status: obs({ is_connected: true, obs_version: "31.1.2", music_input: "Nhạc nền buổi live" }),
  obs_settings: { port: 4455, music_input: "Nhạc nền buổi live", duck_db: -25 },
  secret_status: secrets(true),
  obs_browser_source_health: { link: "connected", reconnects: 3, offline_for_ms: null },
};

export const situations = {
  "first run": firstRun,
  "on air": onAir,
  "result, voice off": {
    ...onAir,
    round_control_status: round("showing_result", ["prepare", "replay_voice"], { voice: { available: true, is_muted: true, mute_revision: 1 } }),
  },
  simulator: {
    ...firstRun,
    pack_picker_page: onAir.pack_picker_page,
    youtube_status: youtube({ availability: "simulator_profile" }),
    simulator_session_status: { selected_pack_title: longTitle.title, session_id: "session-1" },
    round_control_status: round("announcing", ["cancel_voice"]),
  },
  trouble: {
    ...onAir,
    activation_state: "reactivation_required",
    round_control_status: round("scoring", ["skip"], { needs_recovery: true, voice: { available: true, is_muted: true, mute_revision: 1 } }),
    youtube_live_status: chat({ phase: "running", health: "reconnecting", error_code: "quota_exceeded", accepted_comments: 128_412, quota_units_estimate: 9_500 }),
    live_sources: [
      { platform: "youtube", status: "unauthorized", error_code: "credentials_expired" },
      { platform: "tiktok", status: "reconnecting", error_code: "network_unavailable" },
    ],
    obs_status: obs({ is_reconnecting: true, restore_pending: true, error_code: "obs_closed" }),
    obs_browser_source_health: { link: "offline", reconnects: 2, offline_for_ms: 75_000 },
  },
};
