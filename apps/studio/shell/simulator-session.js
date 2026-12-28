const panel = document.querySelector("#simulator-session");
const status = document.querySelector("#simulator-status");
const feedback = document.querySelector("#simulator-feedback");
const start = document.querySelector("#simulator-start");
const abort = document.querySelector("#simulator-abort");
const round = document.querySelector("#simulator-round");
const answer = document.querySelector("#simulator-answer");
const run = document.querySelector("#simulator-run");
const invoke = window.__TAURI__?.core?.invoke;
let sessionId = null;
let busy = false;
let refreshPending = false;
let actionCount = 0;

function setStatus(message, tone) {
  status.textContent = message;
  status.dataset.tone = tone;
}

function showFeedback(message, tone) {
  feedback.hidden = false;
  feedback.textContent = message;
  feedback.dataset.tone = tone;
}

function render(view) {
  if (view === null) {
    sessionId = null;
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
  round.hidden = sessionId === null;
  setStatus(sessionId !== null ? "Đang có một phiên thử."
    : view.selected_pack_title === null ? "Chọn một bộ câu hỏi đã tải để bắt đầu phiên thử."
      : `Sẵn sàng thử với ${view.selected_pack_title}.`, sessionId !== null ? "good" : "wait");
}

function showError(error) {
  const labels = {
    simulator_pack_unavailable: "Bộ câu hỏi đã chọn hiện không dùng được. Hãy chọn lại.",
    simulator_session_changed: "Phiên thử đã thay đổi. Hãy kiểm tra trạng thái hiện tại.",
    simulator_preflight_blocked: "Chưa đủ điều kiện để bắt đầu phiên thử.",
    simulator_invalid_answer: "Nhập câu trả lời từ 1 đến 500 ký tự.",
    simulator_no_remaining_questions: "Phiên thử đã hết câu hỏi.",
    simulator_round_running: "Đang chạy một vòng thử.",
    simulator_round_unavailable: "Phiên hiện tại chưa thể chuẩn bị vòng mới.",
    simulator_round_changed: "Vòng thử đã thay đổi trước khi hoàn tất.",
    simulator_round_timeout: "Hết thời gian chờ vòng thử hoàn tất.",
    simulator_answer_window_closed: "Cửa sổ nhận câu trả lời đã đóng.",
  };
  showFeedback(Object.hasOwn(labels, error) ? labels[error] : "Không thể cập nhật phiên thử.", "bad");
}

function renderResult(result) {
  if (!result || !Number.isSafeInteger(result.correct_viewers) || result.correct_viewers < 0
      || !Number.isSafeInteger(result.accepted_comments) || result.accepted_comments < result.correct_viewers
      || typeof result.ignored_duplicate !== "boolean") {
    throw new Error("Invalid Simulator round result");
  }
  const duplicate = result.ignored_duplicate ? " Đã bỏ qua event lặp." : "";
  showFeedback(`Đã nhận ${result.accepted_comments} câu trả lời. Có ${result.correct_viewers} người trả lời đúng.${duplicate}`, "good");
}

async function handle(action, params, renderResponse = render) {
  if (busy) return;
  actionCount += 1;
  busy = start.disabled = abort.disabled = run.disabled = answer.disabled = true;
  feedback.hidden = true;
  if (action === "run_simulator_round") showFeedback("Đang chạy vòng thử…", "wait");
  try {
    renderResponse(await invoke(action, params));
  } catch (error) {
    showError(error);
    try { render(await invoke("simulator_session_status")); }
    catch { setStatus("Không thể đọc trạng thái phiên thử.", "bad"); }
  } finally {
    busy = start.disabled = abort.disabled = run.disabled = answer.disabled = false;
    if (refreshPending) {
      refreshPending = false;
      void refresh();
    }
  }
}

// Reading the status never blocks an action: coming back to the window starts one, and it
// must not swallow what the user just confirmed.
async function refresh() {
  if (busy) { refreshPending = true; return; }
  const startedAt = actionCount;
  try {
    const view = await invoke("simulator_session_status");
    if (startedAt === actionCount) render(view);
  } catch (error) {
    if (startedAt === actionCount) showError(error);
  }
}

start.addEventListener("click", () => handle("start_simulator_session"));
abort.addEventListener("click", async () => {
  if (busy || sessionId === null) return;
  const openSession = sessionId;
  if ((await window.askConfirmation({
    question: "Kết thúc phiên thử đang mở?",
    consequence: "Phiên đã kết thúc không thể tiếp tục.",
    action: "Kết thúc phiên thử",
  })) !== true) return;
  await handle("abort_simulator_session", { sessionId: openSession });
});
round.addEventListener("submit", (event) => {
  event.preventDefault();
  if (busy || sessionId === null) return;
  const text = answer.value;
  if (text.trim() === "" || [...text].length > 500) {
    showError("simulator_invalid_answer");
    return;
  }
  return handle("run_simulator_round", { sessionId, answer: text }, renderResult);
});
window.addEventListener("studio-pack-selection-changed", refresh);
window.addEventListener("studio-packs-updated", refresh);
window.addEventListener("focus", refresh);
await refresh();
