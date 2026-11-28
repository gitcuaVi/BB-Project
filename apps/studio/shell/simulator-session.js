const panel = document.querySelector("#simulator-session");
const status = document.querySelector("#simulator-status");
const feedback = document.querySelector("#simulator-feedback");
const start = document.querySelector("#simulator-start");
const abort = document.querySelector("#simulator-abort");
const invoke = window.__TAURI__?.core?.invoke;
let sessionId = null;
let busy = false;
let refreshPending = false;

function render(view) {
  if (view === null) {
    panel.hidden = true;
    return;
  }
  if (!view || !(view.session_id === null || typeof view.session_id === "string")
      || !(view.selected_pack_title === null || typeof view.selected_pack_title === "string")) {
    throw new Error("Invalid Simulator session status");
  }
  panel.hidden = false;
  sessionId = view.session_id;
  start.hidden = sessionId !== null || view.selected_pack_title === null;
  abort.hidden = sessionId === null;
  status.textContent = sessionId !== null ? "Đang có một phiên thử."
    : view.selected_pack_title === null ? "Chọn một bộ câu hỏi đã tải để bắt đầu phiên thử."
      : `Sẵn sàng thử với ${view.selected_pack_title}.`;
}

function showError(error) {
  const labels = {
    simulator_pack_unavailable: "Bộ câu hỏi đã chọn hiện không dùng được. Hãy chọn lại.",
    simulator_session_changed: "Phiên thử đã thay đổi. Hãy kiểm tra trạng thái hiện tại.",
    simulator_preflight_blocked: "Chưa đủ điều kiện để bắt đầu phiên thử.",
  };
  feedback.hidden = false;
  feedback.textContent = Object.hasOwn(labels, error) ? labels[error] : "Không thể cập nhật phiên thử.";
}

async function handle(action, params) {
  if (busy) return;
  busy = start.disabled = abort.disabled = true;
  feedback.hidden = true;
  try {
    render(await invoke(action, params));
  } catch (error) {
    showError(error);
    if (action !== "simulator_session_status") {
      try { render(await invoke("simulator_session_status")); }
      catch { status.textContent = "Không thể đọc trạng thái phiên thử."; }
    }
  } finally {
    busy = start.disabled = abort.disabled = false;
    if (refreshPending) {
      refreshPending = false;
      void refresh();
    }
  }
}

function refresh() {
  if (busy) { refreshPending = true; return; }
  return handle("simulator_session_status");
}

start.addEventListener("click", () => handle("start_simulator_session"));
abort.addEventListener("click", () => {
  if (busy || sessionId === null || !window.confirm("Kết thúc phiên thử đang mở?")) return;
  return handle("abort_simulator_session", { sessionId });
});
window.addEventListener("studio-pack-selection-changed", refresh);
window.addEventListener("studio-packs-updated", refresh);
window.addEventListener("focus", refresh);
await refresh();
