const status = document.querySelector("#round-control-status");
const feedback = document.querySelector("#round-control-feedback");
const counts = document.querySelector("#round-control-counts");
const leaderboard = document.querySelector("#round-control-leaderboard");
const invoke = window.__TAURI__?.core?.invoke;
const isCount = (value) => Number.isSafeInteger(value) && value >= 0;
const buttons = new Map(["prepare", "start", "close", "skip"].map(
  (action) => [action, document.querySelector(`#round-control-${action}`)],
));
const phases = {
  idle: "Chưa có vòng đang chạy.",
  preparing: "Đã chuẩn bị câu hỏi.",
  countdown: "Đang đếm ngược.",
  accepting_answers: "Đang nhận đáp án.",
  scoring: "Đang chấm điểm.",
  announcing: "Đang công bố kết quả.",
  showing_result: "Đã công bố kết quả.",
};
const errors = {
  no_remaining_questions: "Phiên này đã hết câu hỏi.",
  round_control_changed: "Vòng đã thay đổi. Hãy kiểm tra trạng thái và thử lại.",
  invalid_transition: "Thao tác hiện không khả dụng.",
  round_control_busy: "Studio đang thực hiện một thao tác khác trên vòng.",
};
let view = null;
let busy = false;
let reading = false;
let updateVersion = 0;
let timer = null;

function renderButtons() {
  for (const [action, button] of buttons) {
    button.disabled = busy || !view?.actions.includes(action);
  }
}

function validStandings(standings) {
  return isCount(standings?.participants_count) && isCount(standings.ranked_participants_count)
    && Array.isArray(standings.top) && standings.top.every((row) => isCount(row?.rank)
      && typeof row.display_name === "string" && isCount(row.total_score)
      && isCount(row.correct_answers_count));
}

function renderStandings(standings) {
  const text = standings === null ? ""
    : `Người tham gia: ${standings.participants_count} · Có câu đúng: ${standings.ranked_participants_count}`;
  if (counts.textContent !== text) counts.textContent = text;
  const rows = (standings?.top ?? []).map((row) => {
    const item = document.createElement("li");
    item.value = row.rank;
    // textContent keeps chat-supplied display names inert.
    item.textContent = `${row.display_name} — ${row.total_score} điểm, ${row.correct_answers_count} câu đúng`;
    return item;
  });
  leaderboard.replaceChildren(...rows);
}

function render(next) {
  if (next !== null && (!next?.cursor || typeof next.cursor.session_id !== "string"
      || !Number.isSafeInteger(next.cursor.session_revision) || next.cursor.session_revision < 1
      || !Number.isSafeInteger(next.cursor.round_sequence) || next.cursor.round_sequence < 0
      || !["active", "paused"].includes(next.session_state)
      || !Object.hasOwn(phases, next.round_state) || typeof next.needs_recovery !== "boolean"
      || !Array.isArray(next.actions) || !next.actions.every((action) => buttons.has(action))
      || !validStandings(next.standings))) {
    throw new Error("Invalid round control status");
  }
  view = next;
  renderStandings(next?.standings ?? null);
  const message = next === null ? "Chưa có phiên đang mở."
    : next.needs_recovery ? "Vòng bị gián đoạn sau khi khởi động lại."
      : next.session_state === "paused" ? "Phiên đang tạm dừng." : phases[next.round_state];
  if (status.textContent !== message) status.textContent = message;
  renderButtons();
}

function scheduleRefresh() {
  if (timer !== null) window.clearTimeout(timer);
  timer = document.hidden ? null : window.setTimeout(refresh, 500);
}

async function refresh() {
  if (busy || reading || document.hidden) return;
  const version = updateVersion;
  reading = true;
  try {
    const current = await invoke("round_control_status");
    if (version === updateVersion) render(current);
  } catch {
    if (version === updateVersion) {
      view = null;
      renderStandings(null);
      status.textContent = "Không thể đọc trạng thái vòng.";
      renderButtons();
    }
  } finally {
    reading = false;
    scheduleRefresh();
  }
}

async function apply(action) {
  if (busy || !view?.actions.includes(action)) return;
  if (action === "skip" && !window.confirm("Bỏ qua vòng hiện tại và hủy các câu trả lời chưa chấm?")) return;
  const cursor = view.cursor;
  updateVersion += 1;
  busy = true;
  feedback.hidden = true;
  renderButtons();
  try {
    render(await invoke("apply_round_control", { cursor, action }));
  } catch (error) {
    view = null;
    feedback.textContent = Object.hasOwn(errors, error) ? errors[error] : "Không thể thực hiện thao tác.";
    feedback.hidden = false;
  } finally {
    busy = false;
    renderButtons();
    scheduleRefresh();
  }
}

for (const [action, button] of buttons) {
  button.addEventListener("click", () => apply(action));
}
document.addEventListener("visibilitychange", () => {
  scheduleRefresh();
  void refresh();
});
await refresh();
