const line = document.querySelector("#obs-source-health");
const invoke = window.__TAURI__?.core?.invoke;
const POLL_MS = 2000;
const LINKS = new Set(["awaiting_url", "never_connected", "connected", "offline"]);

function validHealth(value) {
  return value && LINKS.has(value.link)
    && Number.isSafeInteger(value.reconnects) && value.reconnects >= 0
    && (value.offline_for_ms === null
      || (Number.isSafeInteger(value.offline_for_ms) && value.offline_for_ms >= 0));
}

function duration(ms) {
  const seconds = Math.floor(ms / 1000);
  return seconds < 60 ? `${seconds} giây` : `${Math.floor(seconds / 60)} phút ${seconds % 60} giây`;
}

function describe(health) {
  switch (health.link) {
    case "awaiting_url": return "";
    case "never_connected": return "OBS chưa mở Browser Source với URL này.";
    case "offline": {
      const since = health.offline_for_ms === null ? "" : ` ${duration(health.offline_for_ms)} trước`;
      return `Browser Source đã mất kết nối${since}. Khán giả có thể không thấy Overlay. `
        + "Kiểm tra source còn hiện trong scene, rồi làm mới nó trong OBS.";
    }
    default:
      return health.reconnects === 0
        ? "Browser Source đang kết nối."
        : `Browser Source đang kết nối (đã tải lại hoặc nối lại ${health.reconnects} lần trong lượt chạy này).`;
  }
}

async function refresh() {
  try {
    const health = await invoke("obs_browser_source_health");
    if (!validHealth(health)) throw new Error("Invalid Browser Source health");
    line.textContent = describe(health);
    line.dataset.link = health.link;
  } catch {
    line.textContent = "Không thể đọc tình trạng Browser Source.";
  }
}

window.addEventListener("focus", refresh);
window.setInterval?.(refresh, POLL_MS);
await refresh();
