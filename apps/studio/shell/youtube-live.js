const panel = document.querySelector("#youtube-live");
const status = document.querySelector("#youtube-live-status");
const counts = document.querySelector("#youtube-live-counts");
const quota = document.querySelector("#youtube-live-quota");
const start = document.querySelector("#youtube-live-start");
const stop = document.querySelector("#youtube-live-stop");
const feedback = document.querySelector("#youtube-live-feedback");
const invoke = window.__TAURI__?.core?.invoke;
const POLL_MS = 2000;
const PHASES = new Set(["idle", "starting", "running", "ended", "stopped", "failed"]);
const HEALTH = {
  connected: "kết nối tốt",
  degraded: "kết nối chập chờn",
  reconnecting: "đang nối lại",
};
// Warn before the default daily quota runs out, while there is still time to act.
const QUOTA_WARNING_RATIO = 0.8;
const PROBLEMS = {
  unauthorized: "Google từ chối quyền truy cập. Hãy kết nối lại YouTube.",
  credentials_expired: "Phiên đăng nhập Google đã hết hạn. Hãy kết nối lại YouTube.",
  quota_exceeded: "YouTube đã hết hạn mức hôm nay. Studio sẽ thử lại sau 15 phút.",
  rate_limited: "YouTube đang giới hạn tần suất. Studio sẽ thử lại.",
  network_unavailable: "Mất kết nối tới YouTube. Studio đang thử lại.",
  stream_closed: "Luồng chat bị ngắt. Studio đang thử lại.",
  live_not_found: "Không tìm thấy buổi live này nữa.",
  live_ended: "Buổi live đã kết thúc.",
  unsupported: "Kênh hoặc buổi live này không cho phép đọc chat.",
  platform_changed: "YouTube đã đổi định dạng dữ liệu. Cần cập nhật Studio.",
  payload_invalid: "YouTube trả về dữ liệu không đọc được. Studio đang thử lại.",
  internal: "Lỗi nội bộ khi đọc chat. Studio đang thử lại.",
  session_closed: "Phiên chơi đã đóng nên Studio dừng đọc chat.",
  session_source_conflict:
    "Phiên đang mở thuộc về một buổi live khác. Hãy kết thúc phiên đó rồi bắt đầu lại.",
  engine_unavailable: "Engine cục bộ không phản hồi nên Studio dừng đọc chat.",
};
/** The reader recovers from these by itself; any other error means answers are not being read. */
const MENDS_ITSELF = new Set(["rate_limited", "network_unavailable", "stream_closed", "payload_invalid", "internal"]);
const errors = {
  youtube_live_busy: "Đang đọc chat rồi.",
  youtube_live_pack_unavailable: "Chưa có bộ câu hỏi được chọn hoặc bộ đã chọn không dùng được.",
  youtube_live_preflight_blocked: "Chưa đủ điều kiện bắt đầu buổi live. Hãy kiểm tra trước buổi live trong menu khay.",
  youtube_live_invalid_chat: "Khung chat của buổi live không hợp lệ. Hãy chọn lại buổi live.",
  youtube_live_transport_unavailable: "Không khởi tạo được kết nối tới YouTube.",
  youtube_live_command_failed: "Không bắt đầu được phiên chơi.",
  youtube_live_storage_error: "Không đọc được dữ liệu cục bộ.",
  youtube_not_connected: "Hãy kết nối kênh YouTube trước.",
  youtube_broadcast_unavailable: "Hãy chọn một buổi live đang phát trước.",
  youtube_not_configured: "Bản Studio này chưa có client ID YouTube.",
  youtube_simulator_profile: "Hồ sơ Simulator không đọc chat thật.",
  runtime_unavailable: "Studio chưa sẵn sàng.",
};
let busy = false;
let channel = null;
let live = null;

function validLive(value) {
  const numbers = ["accepted_comments", "duplicate_events", "rejected_events", "invalid_events", "pages_read",
    "quota_units_estimate", "daily_quota_units"];
  return value && PHASES.has(value.phase)
    && (value.health === null || typeof value.health === "string")
    && (value.error_code === null || typeof value.error_code === "string")
    && numbers.every((key) => Number.isSafeInteger(value[key]) && value[key] >= 0);
}

function validChannel(value) {
  return value && typeof value.availability === "string" && typeof value.is_connected === "boolean"
    && (value.selected_broadcast_title === null || typeof value.selected_broadcast_title === "string");
}

function problem(code) {
  return Object.hasOwn(PROBLEMS, code) ? PROBLEMS[code] : "Gặp lỗi khi đọc chat.";
}

function describe() {
  switch (live.phase) {
    case "starting": return "Đang bắt đầu đọc chat…";
    case "running":
      if (live.error_code !== null) return problem(live.error_code);
      return Object.hasOwn(HEALTH, live.health)
        ? `Đang đọc chat YouTube (${HEALTH[live.health]}).` : "Đang đọc chat YouTube.";
    case "ended": return "Buổi live đã kết thúc. Mọi bình luận đã được xử lý.";
    case "stopped": return "Đã dừng đọc chat.";
    case "failed": return problem(live.error_code);
    default:
      if (channel?.is_connected !== true) return "Hãy kết nối kênh YouTube trước.";
      return channel.selected_broadcast_title === null
        ? "Hãy chọn một buổi live đang phát."
        : `Sẵn sàng đọc chat của: ${channel.selected_broadcast_title}`;
  }
}

function toneOf({ phase, health, error_code }) {
  switch (phase) {
    case "running":
      if (error_code !== null) return MENDS_ITSELF.has(error_code) ? "wait" : "bad";
      return health === "connected" ? "good" : "wait";
    // The session closing is how a normal live ends.
    case "failed": return error_code === "session_closed" ? "idle" : "bad";
    case "ended":
    case "stopped": return "idle";
    default: return "wait";
  }
}

function describeQuota() {
  if (live.quota_units_estimate === 0 || live.daily_quota_units === 0) return "";
  const used = live.quota_units_estimate.toLocaleString("vi-VN");
  const limit = live.daily_quota_units.toLocaleString("vi-VN");
  const base = `Quota YouTube đã dùng trong lượt đọc này: khoảng ${used}/${limit} đơn vị (hạn mức mặc định mỗi ngày).`;
  return live.quota_units_estimate >= live.daily_quota_units * QUOTA_WARNING_RATIO
    ? `${base} Sắp hết hạn mức: chat có thể dừng tới nửa đêm giờ Thái Bình Dương.` : base;
}

// Writing identical text makes screen readers announce a live region again on every poll.
function setText(element, text) {
  if (element.textContent !== text) element.textContent = text;
}

function render() {
  if (!live || !channel) return;
  panel.hidden = channel.availability === "simulator_profile";
  setText(status, describe());
  status.dataset.tone = toneOf(live);
  const reading = live.phase === "starting" || live.phase === "running";
  const [accepted, duplicate, rejected, invalid] = [live.accepted_comments, live.duplicate_events, live.rejected_events,
    live.invalid_events].map((value) => value.toLocaleString("vi-VN"));
  counts.textContent = live.pages_read === 0 && live.accepted_comments === 0 ? ""
    : `Đã nhận ${accepted} bình luận · ${duplicate} lặp · ${rejected} ngoài lượt · ${invalid} không hợp lệ`;
  quota.textContent = describeQuota();
  const ready = channel.availability === "ready" && channel.is_connected
    && channel.selected_broadcast_title !== null;
  start.disabled = busy || reading || !ready;
  start.hidden = reading;
  stop.hidden = !reading;
  stop.disabled = busy;
}

async function refresh() {
  try {
    const [nextChannel, nextLive] = await Promise.all([invoke("youtube_status"), invoke("youtube_live_status")]);
    if (!validChannel(nextChannel) || !validLive(nextLive)) throw new Error("Invalid YouTube live status");
    channel = nextChannel;
    live = nextLive;
    render();
  } catch {
    setText(status, "Không thể đọc trạng thái đọc chat.");
    status.dataset.tone = "bad";
    start.disabled = true;
  }
}

async function startReading() {
  if (busy || start.disabled) return;
  busy = true;
  feedback.hidden = true;
  render();
  try {
    const next = await invoke("start_youtube_live");
    if (!validLive(next)) throw new Error("Invalid YouTube live status");
    live = next;
  } catch (error) {
    feedback.textContent = Object.hasOwn(errors, error) ? errors[error] : "Không thể bắt đầu đọc chat.";
    feedback.hidden = false;
  } finally {
    busy = false;
    await refresh();
  }
}

async function stopReading() {
  if (busy) return;
  busy = true;
  feedback.hidden = true;
  render();
  try {
    await invoke("stop_youtube_live");
  } catch {
    feedback.textContent = "Không thể dừng đọc chat.";
    feedback.hidden = false;
  } finally {
    busy = false;
    await refresh();
  }
}

start.addEventListener("click", startReading);
stop.addEventListener("click", stopReading);
window.addEventListener("focus", refresh);
// The answer may have asked for just that.
window.addEventListener("studio-pack-selection-changed", () => { feedback.hidden = true; });
window.setInterval?.(refresh, POLL_MS);
await refresh();
