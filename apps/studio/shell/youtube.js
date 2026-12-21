const status = document.querySelector("#youtube-status");
const connect = document.querySelector("#youtube-connect");
const cancel = document.querySelector("#youtube-cancel");
const disconnect = document.querySelector("#youtube-disconnect");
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
  secret_unavailable: "Không truy cập được Windows Credential Manager.",
};
let busy = false;
let view = null;

function render(next) {
  if (!next || !AVAILABILITY.has(next.availability)
      || typeof next.is_connected !== "boolean" || typeof next.is_connecting !== "boolean") {
    throw new Error("Invalid YouTube status");
  }
  view = next;
  const ready = view.availability === "ready";
  status.textContent = view.availability === "not_configured" ? "Bản Studio này chưa được cấu hình client ID YouTube."
    : view.availability === "simulator_profile" ? "Hồ sơ Simulator không kết nối nền tảng thật."
      : view.is_connecting ? "Đang chờ bạn hoàn tất đăng nhập trong trình duyệt…"
        : view.is_connected ? "Đã kết nối kênh YouTube."
          : "Chưa kết nối kênh YouTube.";
  connect.textContent = view.is_connected ? "Kết nối lại" : "Kết nối YouTube";
  renderButtons();
  return ready;
}

function renderButtons() {
  const ready = view?.availability === "ready";
  const connecting = view?.is_connecting === true;
  connect.disabled = busy || connecting || !ready;
  disconnect.disabled = busy || connecting || view?.is_connected !== true;
  cancel.hidden = !connecting;
}

function showError(error) {
  feedback.textContent = Object.hasOwn(errors, error) ? errors[error] : "Không thể thực hiện thao tác YouTube.";
  feedback.hidden = false;
}

function showMessage(message) {
  feedback.textContent = message;
  feedback.hidden = false;
}

async function refresh() {
  if (busy) return;
  try {
    render(await invoke("youtube_status"));
  } catch (error) {
    status.textContent = "Không thể đọc trạng thái YouTube.";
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
    catch { status.textContent = "Không thể đọc trạng thái YouTube."; }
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
  if (!window.confirm("Ngắt kết nối kênh YouTube và thu hồi quyền đã cấp cho Studio?")) return;
  busy = true;
  feedback.hidden = true;
  renderButtons();
  try {
    const report = await invoke("disconnect_youtube");
    if (!Object.hasOwn(REVOCATION_MESSAGES, report?.revocation)) throw new Error("Invalid YouTube report");
    render(report.status);
    showMessage(REVOCATION_MESSAGES[report.revocation]);
  } catch (error) {
    showError(error);
    try { render(await invoke("youtube_status")); }
    catch { status.textContent = "Không thể đọc trạng thái YouTube."; }
  } finally {
    busy = false;
    renderButtons();
  }
}

connect.addEventListener("click", connectChannel);
cancel.addEventListener("click", cancelConnect);
disconnect.addEventListener("click", disconnectChannel);
window.addEventListener("focus", refresh);
renderButtons();
await refresh();
