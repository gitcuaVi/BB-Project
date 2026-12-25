const status = document.querySelector("#obs-status");
const form = document.querySelector("#obs-form");
const port = document.querySelector("#obs-port");
const musicInput = document.querySelector("#obs-music-input");
const duckDb = document.querySelector("#obs-duck-db");
const password = document.querySelector("#obs-password");
const connect = document.querySelector("#obs-connect");
const disconnect = document.querySelector("#obs-disconnect");
const feedback = document.querySelector("#obs-feedback");
const invoke = window.__TAURI__?.core?.invoke;
const PASSWORD_KIND = "obs_websocket_password";
const POLL_MS = 3000;
const errors = {
  obs_unreachable: "Không kết nối được OBS. Hãy mở OBS và bật WebSocket server (Tools → WebSocket Server Settings).",
  obs_auth_required: "OBS yêu cầu mật khẩu WebSocket. Hãy nhập mật khẩu rồi kết nối lại.",
  obs_auth_failed: "OBS từ chối mật khẩu. Hãy nhập lại.",
  obs_timeout: "OBS không phản hồi kịp.",
  obs_closed: "OBS đã đóng kết nối.",
  obs_protocol: "OBS trả về dữ liệu không hợp lệ.",
  obs_request_rejected: "OBS từ chối yêu cầu.",
  obs_input_not_found: "OBS không có nguồn âm thanh với tên này. Hãy nhập đúng tên nguồn nhạc nền.",
  obs_settings_invalid: "Cổng, tên nguồn nhạc hoặc mức giảm không hợp lệ.",
  obs_settings_storage: "Không lưu được cài đặt OBS.",
  obs_duck_journal: "Không ghi được nhật ký khôi phục âm lượng.",
  obs_busy: "Đang kết nối OBS.",
  obs_invalid_configuration: "Cấu hình OBS không hợp lệ.",
  secret_invalid: "Mật khẩu không hợp lệ.",
  secret_unavailable: "Không truy cập được Windows Credential Manager.",
  runtime_unavailable: "Studio chưa sẵn sàng.",
};
let busy = false;
let current = null;
let hasPassword = false;

function validStatus(value) {
  return value && typeof value.is_connected === "boolean"
    && typeof value.is_reconnecting === "boolean"
    && typeof value.restore_pending === "boolean"
    && (value.obs_version === null || typeof value.obs_version === "string")
    && (value.music_input === null || typeof value.music_input === "string")
    && (value.error_code === null || typeof value.error_code === "string");
}

function problem(code) {
  return Object.hasOwn(errors, code) ? errors[code] : "Gặp lỗi khi làm việc với OBS.";
}

function describe() {
  if (current.is_connected) {
    const base = `Đã kết nối OBS ${current.obs_version}. Nhạc nền "${current.music_input}" sẽ nhỏ lại khi đọc kết quả.`;
    return current.error_code === null ? base : `${base} ${problem(current.error_code)}`;
  }
  if (current.is_reconnecting) {
    return current.restore_pending
      ? "Mất kết nối OBS khi nhạc đang nhỏ. Studio đang thử nối lại để khôi phục âm lượng."
      : "Mất kết nối OBS. Studio đang thử nối lại.";
  }
  if (current.restore_pending) {
    return "Nhạc có thể còn nhỏ. Hãy kết nối lại OBS để khôi phục âm lượng.";
  }
  return current.error_code === null ? "Chưa kết nối OBS (không bắt buộc)." : problem(current.error_code);
}

function toneOf({ is_connected, is_reconnecting, restore_pending, error_code }) {
  if (is_connected) return error_code === null ? "good" : "wait";
  if (is_reconnecting) return "wait";
  // OBS is optional, so not being connected is only trouble when something went wrong.
  return restore_pending || error_code !== null ? "bad" : "idle";
}

// Writing identical text makes screen readers announce a live region again on every poll.
function setText(element, text) {
  if (element.textContent !== text) element.textContent = text;
}

function render() {
  if (!current) return;
  setText(status, describe());
  status.dataset.tone = toneOf(current);
  const isLinked = current.is_connected || current.is_reconnecting;
  connect.disabled = busy;
  connect.textContent = isLinked ? "Kết nối lại" : "Kết nối OBS";
  connect.className = isLinked ? "" : "primary";
  disconnect.disabled = busy || !isLinked;
  disconnect.hidden = !isLinked;
  password.placeholder = hasPassword ? "Đã lưu — để trống để giữ nguyên" : "Nếu OBS có đặt";
}

function validDuck(value) {
  return Number.isFinite(value) && value <= 0 && value >= -100;
}

async function refresh() {
  try {
    const [next, secrets] = await Promise.all([invoke("obs_status"), invoke("secret_status")]);
    if (!validStatus(next) || !Array.isArray(secrets)) throw new Error("Invalid OBS status");
    current = next;
    hasPassword = secrets.some((item) => item?.kind === PASSWORD_KIND && item.is_configured === true);
    render();
  } catch {
    setText(status, "Không thể đọc trạng thái OBS.");
    status.dataset.tone = "bad";
  }
}

async function loadSettings() {
  try {
    const saved = await invoke("obs_settings");
    if (saved) {
      port.value = String(saved.port);
      musicInput.value = saved.music_input;
      duckDb.value = String(saved.duck_db);
    }
  } catch {
    // Defaults in the form stay in place.
  }
}

function fail(error, fallback) {
  feedback.textContent = Object.hasOwn(errors, error) ? errors[error] : fallback;
  feedback.hidden = false;
}

async function submit(event) {
  event.preventDefault();
  if (busy) return;
  const portNumber = Number(port.value);
  const duck = Number(duckDb.value);
  if (!Number.isInteger(portNumber) || portNumber < 1 || portNumber > 65535
    || musicInput.value.trim() === "" || !validDuck(duck)) {
    fail("obs_settings_invalid", "");
    return;
  }
  busy = true;
  feedback.hidden = true;
  render();
  // The password leaves the page as soon as it is sent; the host never returns it.
  const typed = password.value;
  password.value = "";
  try {
    if (typed !== "") await invoke("save_secret", { kind: PASSWORD_KIND, value: typed });
    const next = await invoke("connect_obs", {
      port: portNumber, musicInput: musicInput.value, duckDb: duck,
    });
    if (!validStatus(next)) throw new Error("Invalid OBS status");
    current = next;
  } catch (error) {
    fail(error, "Không thể kết nối OBS.");
  } finally {
    busy = false;
    await refresh();
  }
}

async function disconnectObs() {
  if (busy) return;
  busy = true;
  feedback.hidden = true;
  render();
  try {
    await invoke("disconnect_obs");
  } catch (error) {
    fail(error, "Không thể ngắt kết nối OBS.");
  } finally {
    busy = false;
    await refresh();
  }
}

form.addEventListener("submit", submit);
disconnect.addEventListener("click", disconnectObs);
window.addEventListener("focus", refresh);
window.setInterval?.(refresh, POLL_MS);
await loadSettings();
await refresh();
