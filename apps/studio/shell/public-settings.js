const form = document.querySelector("#settings-form");
const status = document.querySelector("#settings-status");
const feedback = document.querySelector("#settings-feedback");
const save = document.querySelector("#settings-save");
const exportButton = document.querySelector("#settings-export");
const reset = document.querySelector("#settings-reset");
const actions = [save, exportButton, reset];
const fields = {
  audio_volume_percent: document.querySelector("#settings-volume"),
  raw_comment_retention_hours: document.querySelector("#settings-raw-retention"),
  completed_session_retention_hours: document.querySelector("#settings-session-retention"),
};
const invoke = window.__TAURI__?.core?.invoke;
const errors = {
  settings_invalid: "Giá trị nằm ngoài phạm vi cho phép.",
  settings_storage_error: "Không thể đọc hoặc lưu cài đặt.",
  settings_export_failed: "Không thể ghi tệp cài đặt.",
  runtime_unavailable: "Studio chưa sẵn sàng.",
};
let busy = false;

function setStatus(message, tone) {
  status.textContent = message;
  status.dataset.tone = tone;
}

function render(view) {
  for (const name of Object.keys(fields)) {
    if (!Number.isSafeInteger(view?.[name]) || view[name] < 0) throw new Error("Invalid settings");
  }
  for (const [name, input] of Object.entries(fields)) input.value = String(view[name]);
}

function setBusy(value) {
  busy = value;
  for (const button of actions) button.disabled = value;
}

async function run(call, onDone) {
  setBusy(true);
  feedback.hidden = true;
  try {
    onDone(await call());
  } catch (error) {
    feedback.textContent = Object.hasOwn(errors, error) ? errors[error] : "Không thể thực hiện thao tác.";
    feedback.hidden = false;
  } finally {
    setBusy(false);
  }
}

function perform(call, message, tone = "good") {
  return run(call, (view) => {
    render(view);
    setStatus(message, tone);
  });
}

exportButton.addEventListener("click", async () => {
  if (busy) return;
  await run(() => invoke("export_public_settings"), (saved) => {
    if (saved === true) setStatus("Đã xuất cài đặt. Tệp không chứa khóa API hay token.", "good");
  });
});

reset.addEventListener("click", async () => {
  if (busy) return;
  if ((await window.askConfirmation({
    question: "Khôi phục cài đặt mặc định?",
    consequence: "Âm lượng và thời gian lưu giữ trở về mặc định. Khóa API, kích hoạt thiết bị và bộ câu hỏi đã chọn được giữ nguyên.",
    action: "Khôi phục",
  })) !== true || busy) return;
  await perform(() => invoke("reset_public_settings"), "Đã khôi phục cài đặt mặc định.");
});

form.addEventListener("submit", async (event) => {
  event.preventDefault();
  if (busy) return;
  const values = Object.fromEntries(Object.entries(fields).map(([name, input]) => [name, Number(input.value)]));
  if (!Object.values(values).every(Number.isSafeInteger)) {
    feedback.textContent = errors.settings_invalid;
    feedback.hidden = false;
    return;
  }
  await perform(() => invoke("save_public_settings", {
    audioVolumePercent: values.audio_volume_percent,
    rawCommentRetentionHours: values.raw_comment_retention_hours,
    completedSessionRetentionHours: values.completed_session_retention_hours,
  }), "Đã lưu cài đặt.");
});

await perform(() => invoke("public_settings"), "Đang dùng cài đặt lưu trên máy này.", "idle");
