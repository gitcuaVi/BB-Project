const status = document.querySelector("#live-sources-status");
const list = document.querySelector("#live-sources-list");
const invoke = window.__TAURI__?.core?.invoke;
const POLL_MS = 3000;
const MAX_SOURCES = 8;
const PLATFORMS = { youtube: "YouTube", tiktok: "TikTok" };
const HEALTH = {
  connected: "Đang đọc chat",
  degraded: "Chậm hoặc chập chờn",
  reconnecting: "Đang nối lại",
  unauthorized: "Bị từ chối quyền truy cập",
  unsupported: "Không hỗ trợ đọc chat",
  disconnected: "Đã ngắt",
};
/** "bad" needs the person running the live; "wait" mends itself. */
const TONES = { connected: "good", degraded: "wait", reconnecting: "wait", unauthorized: "bad", unsupported: "bad", disconnected: "idle" };
const PROBLEMS = {
  unauthorized: "Hãy kết nối lại tài khoản.",
  credentials_expired: "Phiên đăng nhập đã hết hạn. Hãy kết nối lại.",
  quota_exceeded: "Hết hạn mức hôm nay. Studio sẽ thử lại sau.",
  rate_limited: "Nền tảng đang giới hạn tần suất. Studio sẽ thử lại.",
  network_unavailable: "Mất kết nối mạng tới nền tảng.",
  stream_closed: "Luồng chat bị ngắt.",
  live_not_found: "Không tìm thấy buổi live này nữa.",
  live_ended: "Buổi live đã kết thúc.",
  session_closed: "Phiên chơi đã đóng.",
  session_source_conflict: "Phiên đang mở thuộc về một nguồn khác.",
  engine_unavailable: "Engine cục bộ không phản hồi.",
  unsupported: "Kênh hoặc buổi live này không cho phép đọc chat.",
  platform_changed: "Nền tảng đã đổi định dạng dữ liệu. Cần cập nhật Studio.",
  payload_invalid: "Nền tảng trả về dữ liệu không đọc được. Studio đang thử lại.",
  internal: "Lỗi nội bộ khi đọc chat. Studio đang thử lại.",
};

function validSource(value) {
  return value && Object.hasOwn(PLATFORMS, value.platform) && Object.hasOwn(HEALTH, value.status)
    && (value.error_code === undefined || typeof value.error_code === "string");
}

function describe(source) {
  const base = `${PLATFORMS[source.platform]} — ${HEALTH[source.status]}`;
  const reason = source.error_code !== undefined && Object.hasOwn(PROBLEMS, source.error_code)
    ? PROBLEMS[source.error_code] : null;
  return reason === null ? base : `${base}. ${reason}`;
}

// Writing identical text makes screen readers announce a live region again on every poll.
function setStatus(message, tone) {
  if (status.textContent !== message) status.textContent = message;
  status.dataset.tone = tone;
}

let shownSources = "";

function render(sources) {
  const key = JSON.stringify(sources);
  if (key === shownSources) return;
  shownSources = key;
  list.replaceChildren(...sources.map((source) => {
    const item = document.createElement("li");
    item.textContent = describe(source);
    item.dataset.tone = TONES[source.status];
    return item;
  }));
  const tones = new Set(sources.map((source) => TONES[source.status]));
  if (tones.has("bad")) setStatus("Có nguồn cần bạn xử lý.", "bad");
  else if (tones.has("good")) setStatus("Ít nhất một nguồn đang đọc chat.", "good");
  else setStatus("Chưa có nguồn nào đang đọc chat.", tones.has("wait") ? "wait" : "idle");
}

async function refresh() {
  try {
    const sources = await invoke("live_sources");
    if (!Array.isArray(sources) || sources.length > MAX_SOURCES || !sources.every(validSource)) {
      throw new Error("Invalid sources");
    }
    render(sources);
  } catch {
    shownSources = "";
    setStatus("Không thể đọc tình trạng các nguồn live.", "bad");
  }
}

window.addEventListener("focus", refresh);
window.setInterval?.(refresh, POLL_MS);
await refresh();
