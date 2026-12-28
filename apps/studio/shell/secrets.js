const status = document.querySelector("#secret-openai-status");
const form = document.querySelector("#secret-openai-form");
const input = document.querySelector("#secret-openai-value");
const save = document.querySelector("#secret-openai-save");
const revoke = document.querySelector("#secret-openai-revoke");
const feedback = document.querySelector("#secret-feedback");
const invoke = window.__TAURI__?.core?.invoke;
const KIND = "openai_api_key";
const errors = {
  secret_invalid: "Khóa không đúng định dạng.",
  secret_unavailable: "Không truy cập được Windows Credential Manager.",
};
let busy = false;
let configured = null;

function render(statuses) {
  const entry = Array.isArray(statuses) ? statuses.find((item) => item?.kind === KIND) : null;
  if (typeof entry?.is_configured !== "boolean") throw new Error("Invalid secret status");
  configured = entry.is_configured;
  status.textContent = configured ? "Đã cấu hình khóa OpenAI." : "Chưa cấu hình khóa OpenAI.";
  status.dataset.tone = configured ? "good" : "idle";
  save.textContent = configured ? "Thay khóa" : "Lưu khóa";
  save.className = configured ? "" : "primary";
  renderButtons();
}

function renderButtons() {
  save.disabled = busy;
  revoke.disabled = busy || configured !== true;
  revoke.hidden = configured !== true;
}

async function perform(call) {
  busy = true;
  feedback.hidden = true;
  renderButtons();
  try {
    render(await call());
    return true;
  } catch (error) {
    feedback.textContent = Object.hasOwn(errors, error) ? errors[error] : "Không thể thực hiện thao tác.";
    feedback.hidden = false;
    return false;
  } finally {
    busy = false;
    renderButtons();
  }
}

async function submit(event) {
  event.preventDefault();
  if (busy) return;
  const value = input.value;
  // The value leaves the page as soon as it is sent; the host never returns it.
  input.value = "";
  await perform(() => invoke("save_secret", { kind: KIND, value }));
}

async function revokeKey() {
  if (busy || configured !== true) return;
  if ((await window.askConfirmation({
    question: "Thu hồi khóa OpenAI?",
    consequence: "Studio xóa khóa đã lưu trên máy này.",
    action: "Thu hồi khóa",
  })) !== true || busy) return;
  await perform(() => invoke("revoke_secret", { kind: KIND }));
}

form.addEventListener("submit", submit);
revoke.addEventListener("click", revokeKey);
renderButtons();
await perform(() => invoke("secret_status"));
