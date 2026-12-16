const form = document.querySelector("#settings-form");
const status = document.querySelector("#settings-status");
const feedback = document.querySelector("#settings-feedback");
const save = document.querySelector("#settings-save");
const fields = {
  audio_volume_percent: document.querySelector("#settings-volume"),
  raw_comment_retention_hours: document.querySelector("#settings-raw-retention"),
  completed_session_retention_hours: document.querySelector("#settings-session-retention"),
};
const invoke = window.__TAURI__?.core?.invoke;
const errors = {
  settings_invalid: "Giá trị nằm ngoài phạm vi cho phép.",
  settings_storage_error: "Không thể đọc hoặc lưu cài đặt.",
  runtime_unavailable: "Studio chưa sẵn sàng.",
};
let busy = false;

function render(view) {
  for (const name of Object.keys(fields)) {
    if (!Number.isSafeInteger(view?.[name]) || view[name] < 0) throw new Error("Invalid settings");
  }
  for (const [name, input] of Object.entries(fields)) input.value = String(view[name]);
}

async function perform(call) {
  busy = true;
  save.disabled = true;
  feedback.hidden = true;
  try {
    render(await call());
    status.textContent = "Cài đặt đã được lưu trên máy này.";
  } catch (error) {
    feedback.textContent = Object.hasOwn(errors, error) ? errors[error] : "Không thể thực hiện thao tác.";
    feedback.hidden = false;
  } finally {
    busy = false;
    save.disabled = false;
  }
}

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
  }));
});

await perform(() => invoke("public_settings"));
