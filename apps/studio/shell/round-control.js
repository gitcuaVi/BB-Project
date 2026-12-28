const panel = document.querySelector("#round-control");
const rail = document.querySelector("#round-control-rail");
const status = document.querySelector("#round-control-status");
const feedback = document.querySelector("#round-control-feedback");
const counts = document.querySelector("#round-control-counts");
const leaderboard = document.querySelector("#round-control-leaderboard");
const invoke = window.__TAURI__?.core?.invoke;
const isCount = (value) => Number.isSafeInteger(value) && value >= 0;
const buttons = new Map(["prepare", "start", "close", "skip", "replay_voice", "cancel_voice"].map(
  (action) => [action, document.querySelector(`#round-control-${action}`)],
));
const muteButton = document.querySelector("#round-control-mute");
const phases = {
  idle: "Chưa có vòng đang chạy.",
  preparing: "Đã chuẩn bị câu hỏi.",
  countdown: "Đang đếm ngược.",
  accepting_answers: "Đang nhận đáp án.",
  scoring: "Đang chấm điểm.",
  announcing: "Đang công bố kết quả.",
  showing_result: "Đã công bố kết quả.",
};
/** Position of each round state on the five-step rail; a state that is missing has not started one. */
const steps = { preparing: 0, countdown: 1, accepting_answers: 2, scoring: 3, announcing: 4, showing_result: 4 };
/** Chat names may consist only of spaces and characters that draw nothing. */
const VISIBLE_CHARACTER = /[^\s\p{Cc}\p{Cf}\p{M}\u115F\u1160\u2800\u3164\uFFA0]/u;
const errors = {
  no_remaining_questions: "Phiên này đã hết câu hỏi.",
  round_control_changed: "Vòng đã thay đổi. Hãy kiểm tra trạng thái và thử lại.",
  invalid_transition: "Thao tác hiện không khả dụng.",
  round_control_busy: "Studio đang thực hiện một thao tác khác trên vòng.",
  voice_mute_changed: "Trạng thái giọng đọc đã thay đổi. Hãy kiểm tra và thử lại.",
  voice_unavailable: "Giọng đọc hiện không khả dụng.",
};
let view = null;
let busy = false;
let reading = false;
let updateVersion = 0;
let timer = null;
/** The round on show. An answer goes with the round it was about; null until the state after a refusal is read. */
let shownRound = null;
const drawn = new Map();

function renderButtons() {
  for (const [action, button] of buttons) {
    button.disabled = busy || !view?.actions.includes(action);
  }
  const muted = view?.voice.is_muted === true;
  muteButton.disabled = busy || !view?.voice.available;
  muteButton.setAttribute("aria-pressed", String(muted));
  muteButton.textContent = muted ? "Bật lại giọng đọc" : "Dừng giọng đọc khẩn cấp";
}

function validVoice(voice) {
  return typeof voice?.available === "boolean" && typeof voice.is_muted === "boolean"
    && isCount(voice.mute_revision);
}

function validStandings(standings) {
  return isCount(standings?.participants_count) && isCount(standings.ranked_participants_count)
    && Array.isArray(standings.top) && standings.top.every((row) => isCount(row?.rank)
      && typeof row.display_name === "string" && isCount(row.total_score)
      && isCount(row.correct_answers_count));
}

/** The panel takes the colour of the phase and the rail shows how far the round has come. */
function renderPhase(phase, roundState) {
  panel.dataset.phase = phase;
  const current = steps[roundState] ?? -1;
  [...rail.children].forEach((step, index) => {
    step.dataset.state = index === current ? "now" : index < current ? "done" : "next";
  });
}

const formatCount = (value) => value.toLocaleString("vi-VN");

/** Draws only what is new: polling must not replace rows someone is reading with a screen reader. */
function replaceChanged(container, entries, draw) {
  const key = JSON.stringify(entries);
  if (drawn.get(container) === key) return;
  drawn.set(container, key);
  container.replaceChildren(...entries.map(draw));
}

function drawCount([value, label]) {
  const figure = document.createElement("b");
  figure.textContent = formatCount(value);
  const stat = document.createElement("span");
  stat.append(figure, ` ${label}`);
  return stat;
}

function cell(name, text) {
  const part = document.createElement("span");
  part.className = `board__${name}`;
  // textContent keeps chat-supplied display names inert.
  part.textContent = text;
  return part;
}

function drawRow(row) {
  const item = document.createElement("li");
  item.dataset.rank = String(row.rank);
  item.append(
    cell("rank", String(row.rank)),
    cell("name", VISIBLE_CHARACTER.test(row.display_name) ? row.display_name : "Người xem"),
    cell("correct", `${formatCount(row.correct_answers_count)} câu đúng`),
    cell("score", formatCount(row.total_score)),
    cell("unit", "điểm"),
  );
  return item;
}

function renderStandings(standings) {
  replaceChanged(counts, standings === null ? [] : [
    [standings.participants_count, "người tham gia"],
    [standings.ranked_participants_count, "có câu đúng"],
  ], drawCount);
  replaceChanged(leaderboard, standings?.top ?? [], drawRow);
}

function render(next) {
  if (next !== null && (!next?.cursor || typeof next.cursor.session_id !== "string"
      || !Number.isSafeInteger(next.cursor.session_revision) || next.cursor.session_revision < 1
      || !Number.isSafeInteger(next.cursor.round_sequence) || next.cursor.round_sequence < 0
      || !["active", "paused"].includes(next.session_state)
      || !Object.hasOwn(phases, next.round_state) || typeof next.needs_recovery !== "boolean"
      || !Array.isArray(next.actions) || !next.actions.every((action) => buttons.has(action))
      || !validStandings(next.standings) || !validVoice(next.voice))) {
    throw new Error("Invalid round control status");
  }
  view = next;
  const round = JSON.stringify([next?.cursor.session_id, next?.cursor.round_sequence]);
  if (shownRound !== null && shownRound !== round) feedback.hidden = true;
  shownRound = round;
  renderStandings(next?.standings ?? null);
  const [phase, message] = next === null ? ["none", "Chưa có phiên đang mở."]
    : next.needs_recovery ? ["recovery", "Vòng bị gián đoạn sau khi khởi động lại."]
      : next.session_state === "paused" ? ["paused", "Phiên đang tạm dừng."] : [next.round_state, phases[next.round_state]];
  renderPhase(phase, next?.round_state);
  const note = next?.voice.is_muted ? " Giọng đọc đang bị dừng." : "";
  if (status.textContent !== message + note) status.textContent = message + note;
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
      renderPhase("error");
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
  // Taken before asking: the Engine rejects the skip if the round moved on while the dialog was open.
  const cursor = view.cursor;
  if (action === "skip" && ((await window.askConfirmation({
    question: "Bỏ qua vòng hiện tại?",
    consequence: "Các câu trả lời chưa chấm sẽ bị hủy.",
    action: "Bỏ qua vòng",
  })) !== true || busy)) return;
  await perform(() => invoke("apply_round_control", { cursor, action }));
}

async function toggleMute() {
  if (busy || !view?.voice.available) return;
  const { mute_revision: expectedRevision, is_muted: muted } = view.voice;
  await perform(() => invoke("set_voice_mute", { expectedRevision, isMuted: !muted }));
}

// Disabling the pressed button drops keyboard focus to the page. Never move it to another action:
// a second Enter would then run the next step of the round.
function restoreFocus(focused) {
  const control = [...buttons.values(), muteButton].find((button) => button === focused);
  if (control === undefined || document.activeElement === control) return;
  (control.disabled ? status : control).focus();
}

async function perform(call) {
  const focused = document.activeElement;
  updateVersion += 1;
  busy = true;
  feedback.hidden = true;
  renderButtons();
  try {
    render(await call());
  } catch (error) {
    view = null;
    shownRound = null;
    feedback.textContent = Object.hasOwn(errors, error) ? errors[error] : "Không thể thực hiện thao tác.";
    feedback.hidden = false;
    feedback.scrollIntoView({ block: "nearest" });
  } finally {
    busy = false;
    renderButtons();
    restoreFocus(focused);
    scheduleRefresh();
  }
}

for (const [action, button] of buttons) {
  button.addEventListener("click", () => apply(action));
}
muteButton.addEventListener("click", toggleMute);
document.addEventListener("visibilitychange", () => {
  scheduleRefresh();
  void refresh();
});
await refresh();
