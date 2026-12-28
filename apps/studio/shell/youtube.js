const status = document.querySelector("#youtube-status");
const connect = document.querySelector("#youtube-connect");
const cancel = document.querySelector("#youtube-cancel");
const disconnect = document.querySelector("#youtube-disconnect");
const pick = document.querySelector("#youtube-pick");
const broadcasts = document.querySelector("#youtube-broadcasts");
const feedback = document.querySelector("#youtube-feedback");
const invoke = window.__TAURI__?.core?.invoke;
const AVAILABILITY = new Set(["ready", "not_configured", "simulator_profile"]);
const REVOCATION_MESSAGES = {
  revoked: "Đã ngắt kết nối và thu hồi quyền ở Google.",
  not_confirmed: "Đã xóa khóa trên máy này nhưng chưa xác nhận được với Google. "
    + "Bạn có thể gỡ quyền của Studio trong tài khoản Google.",
  not_connected: "Chưa có kênh YouTube nào được kết nối.",
};
const errors = {
  youtube_not_configured: "Bản Studio này chưa có client ID YouTube.",
  youtube_simulator_profile: "Hồ sơ Simulator không kết nối nền tảng thật.",
  youtube_connect_busy: "Đang có một thao tác YouTube khác. Hãy thử lại sau.",
  youtube_browser_unavailable: "Không mở được trình duyệt mặc định.",
  youtube_listener_unavailable: "Không mở được cổng cục bộ để nhận kết quả đăng nhập.",
  youtube_connect_timed_out: "Hết thời gian chờ đăng nhập. Hãy thử lại.",
  youtube_connect_cancelled: "Đã hủy kết nối YouTube.",
  youtube_oauth_denied: "Bạn đã từ chối quyền truy cập YouTube.",
  youtube_oauth_scope_not_granted: "Cần cấp quyền xem YouTube để đọc chat. Hãy kết nối lại và giữ quyền được chọn.",
  youtube_oauth_invalid_grant: "Phiên đăng nhập Google không còn hiệu lực. Hãy kết nối lại.",
  youtube_oauth_invalid_client: "Google từ chối client ID của Studio.",
  youtube_oauth_invalid_config: "Client ID YouTube của Studio không hợp lệ.",
  youtube_oauth_unavailable: "Không kết nối được tới Google. Hãy kiểm tra mạng rồi thử lại.",
  youtube_oauth_timed_out: "Google phản hồi quá chậm. Hãy thử lại.",
  youtube_not_connected: "Hãy kết nối kênh YouTube trước.",
  youtube_broadcast_unavailable: "Buổi live này không còn đang phát. Hãy tải lại danh sách.",
  youtube_discovery_unauthorized: "Google từ chối quyền truy cập. Hãy kết nối lại.",
  youtube_discovery_forbidden: "Tài khoản không đủ quyền đọc buổi live.",
  youtube_discovery_live_streaming_not_enabled: "Kênh này chưa bật phát trực tiếp trên YouTube.",
  youtube_discovery_quota_exceeded: "YouTube đã hết hạn mức hôm nay. Hãy thử lại sau.",
  youtube_discovery_rate_limited: "YouTube đang giới hạn tần suất. Hãy thử lại sau ít phút.",
  youtube_discovery_unavailable: "Không kết nối được tới YouTube. Hãy kiểm tra mạng rồi thử lại.",
  youtube_discovery_timed_out: "YouTube phản hồi quá chậm. Hãy thử lại.",
  youtube_discovery_invalid_response: "YouTube trả về dữ liệu không đọc được.",
  youtube_discovery_not_live: "Buổi này chưa phát công khai.",
  youtube_discovery_no_live_chat: "Buổi này không có khung chat.",
  secret_unavailable: "Không truy cập được Windows Credential Manager.",
};
let busy = false;
let view = null;

function setStatus(message, tone) {
  status.textContent = message;
  status.dataset.tone = tone;
}

function render(next) {
  if (!next || !AVAILABILITY.has(next.availability)
      || typeof next.is_connected !== "boolean" || typeof next.is_connecting !== "boolean"
      || !(next.selected_broadcast_title === null || typeof next.selected_broadcast_title === "string")) {
    throw new Error("Invalid YouTube status");
  }
  view = next;
  if (!view.is_connected) clearBroadcasts();
  const message = view.availability === "not_configured" ? "Bản Studio này chưa được cấu hình client ID YouTube."
    : view.availability === "simulator_profile" ? "Hồ sơ Simulator không kết nối nền tảng thật."
      : view.is_connecting ? "Đang chờ bạn hoàn tất đăng nhập trong trình duyệt…"
        : view.is_connected && view.selected_broadcast_title !== null
          ? `Đã kết nối kênh YouTube. Buổi live đã chọn: ${view.selected_broadcast_title}`
          : view.is_connected ? "Đã kết nối kênh YouTube."
            : "Chưa kết nối kênh YouTube.";
  setStatus(message, view.is_connecting ? "wait" : view.is_connected ? "good" : "idle");
  connect.textContent = view.is_connected ? "Kết nối lại" : "Kết nối YouTube";
  // The lit button is the next step: connect first, then pick what to read.
  connect.className = view.is_connected ? "" : "primary";
  pick.className = view.is_connected && view.selected_broadcast_title === null ? "primary" : "";
  renderButtons();
}

function renderButtons() {
  const ready = view?.availability === "ready";
  const connecting = view?.is_connecting === true;
  const connected = view?.is_connected === true;
  connect.disabled = busy || connecting || !ready;
  for (const control of [pick, disconnect]) {
    control.hidden = !connected;
    control.disabled = busy || connecting || !connected;
  }
  cancel.hidden = !connecting;
}

function showMessage(message, tone = "good") {
  feedback.textContent = message;
  feedback.dataset.tone = tone;
  feedback.hidden = false;
}

function showError(error) {
  // Cancelling is what the person asked for, not a failure.
  showMessage(Object.hasOwn(errors, error) ? errors[error] : "Không thể thực hiện thao tác YouTube.",
    error === "youtube_connect_cancelled" ? "idle" : "bad");
}

async function refresh() {
  if (busy) return;
  try {
    render(await invoke("youtube_status"));
  } catch (error) {
    setStatus("Không thể đọc trạng thái YouTube.", "bad");
    showError(error);
  }
}

async function connectChannel() {
  if (busy || view?.availability !== "ready") return;
  busy = true;
  feedback.hidden = true;
  // Show the waiting state before the long call returns; the host reports it too.
  render({ ...view, is_connecting: true });
  try {
    render(await invoke("connect_youtube"));
    showMessage("Đã kết nối kênh YouTube.");
  } catch (error) {
    showError(error);
    try { render(await invoke("youtube_status")); }
    catch { setStatus("Không thể đọc trạng thái YouTube.", "bad"); }
  } finally {
    busy = false;
    renderButtons();
  }
}

async function cancelConnect() {
  if (view?.is_connecting !== true) return;
  try {
    await invoke("cancel_youtube_connect");
  } catch (error) {
    showError(error);
  }
}

async function disconnectChannel() {
  if (busy || view?.is_connected !== true) return;
  if ((await window.askConfirmation({
    question: "Ngắt kết nối kênh YouTube?",
    consequence: "Studio thu hồi quyền đã được cấp và xóa khóa truy cập trên máy này.",
    action: "Ngắt kết nối",
  })) !== true || busy) return;
  busy = true;
  feedback.hidden = true;
  renderButtons();
  try {
    const report = await invoke("disconnect_youtube");
    if (!Object.hasOwn(REVOCATION_MESSAGES, report?.revocation)) throw new Error("Invalid YouTube report");
    render(report.status);
    showMessage(REVOCATION_MESSAGES[report.revocation], report.revocation === "not_confirmed" ? "wait" : "good");
  } catch (error) {
    showError(error);
    try { render(await invoke("youtube_status")); }
    catch { setStatus("Không thể đọc trạng thái YouTube.", "bad"); }
  } finally {
    busy = false;
    renderButtons();
  }
}

function clearBroadcasts() {
  broadcasts.replaceChildren();
  broadcasts.hidden = true;
}

function renderBroadcasts(choices) {
  if (!Array.isArray(choices)) throw new Error("Invalid broadcast list");
  if (choices.length === 0) {
    clearBroadcasts();
    showMessage("Không có buổi live nào đang phát. Hãy bắt đầu phát trên YouTube rồi tải lại danh sách.", "wait");
    return;
  }
  // Every entry is checked before the page changes, so a bad reply never half-renders.
  const items = choices.map((choice) => {
    const reason = choice?.unavailable_reason;
    if (typeof choice?.broadcast_id !== "string" || typeof choice.title !== "string"
        || !(reason === null || typeof reason === "string")) {
      throw new Error("Invalid broadcast");
    }
    const item = document.createElement("li");
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = choice.title;
    button.disabled = reason !== null;
    button.addEventListener("click", () => selectBroadcast(choice.broadcast_id));
    item.append(button);
    if (reason !== null) {
      const note = document.createElement("span");
      note.textContent = Object.hasOwn(errors, reason) ? errors[reason] : "Không chọn được.";
      item.append(note);
    }
    return item;
  });
  broadcasts.replaceChildren(...items);
  broadcasts.hidden = false;
}

async function listBroadcasts() {
  if (busy || view?.is_connected !== true) return;
  busy = true;
  feedback.hidden = true;
  renderButtons();
  try {
    renderBroadcasts(await invoke("list_youtube_broadcasts"));
  } catch (error) {
    clearBroadcasts();
    showError(error);
  } finally {
    busy = false;
    renderButtons();
  }
}

async function selectBroadcast(broadcastId) {
  if (busy || view?.is_connected !== true) return;
  busy = true;
  feedback.hidden = true;
  renderButtons();
  try {
    render(await invoke("select_youtube_broadcast", { broadcastId }));
    clearBroadcasts();
    showMessage("Đã chọn buổi live.");
  } catch (error) {
    showError(error);
    if (error === "youtube_broadcast_unavailable") clearBroadcasts();
  } finally {
    busy = false;
    renderButtons();
  }
}

pick.addEventListener("click", listBroadcasts);
connect.addEventListener("click", connectChannel);
cancel.addEventListener("click", cancelConnect);
disconnect.addEventListener("click", disconnectChannel);
window.addEventListener("focus", refresh);
renderButtons();
await refresh();
