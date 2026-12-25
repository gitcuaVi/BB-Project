const line = document.querySelector("#obs-source-health");
const copyUrl = document.querySelector("#obs-copy-url");
const invoke = window.__TAURI__?.core?.invoke;
const POLL_MS = 2000;
const TONES = { awaiting_url: "idle", never_connected: "wait", connected: "good", offline: "bad" };

function validHealth(value) {
  return value && Object.hasOwn(TONES, value.link)
    && Number.isSafeInteger(value.reconnects) && value.reconnects >= 0
    && (value.offline_for_ms === null
      || (Number.isSafeInteger(value.offline_for_ms) && value.offline_for_ms >= 0));
}

function duration(ms) {
  const minutes = Math.floor(ms / 60_000);
  return minutes === 0 ? "chưa đầy 1 phút" : `${minutes} phút`;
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

// Writing identical text makes screen readers announce a live region again on every poll.
function setText(element, text) {
  if (element.textContent !== text) element.textContent = text;
}

async function refresh() {
  try {
    const health = await invoke("obs_browser_source_health");
    if (!validHealth(health)) throw new Error("Invalid Browser Source health");
    setText(line, describe(health));
    line.dataset.tone = TONES[health.link];
    // Lit until OBS shows the Overlay: then nothing is left to do here.
    copyUrl.className = health.link === "connected" ? "" : "primary";
  } catch {
    setText(line, "Không thể đọc tình trạng Browser Source.");
    line.dataset.tone = "bad";
  }
}

window.addEventListener("focus", refresh);
window.setInterval?.(refresh, POLL_MS);
await refresh();
