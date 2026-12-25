const form = document.querySelector("#pack-picker");
const choices = document.querySelector("#installed-packs");
const selectedStatus = document.querySelector("#pack-selection");
const feedback = document.querySelector("#pack-feedback");
const choose = form.querySelector("button");
const refresh = document.querySelector("#pack-refresh");
const next = document.querySelector("#pack-next");
const invoke = window.__TAURI__?.core?.invoke;
let nextAfter = null;
let currentAfter = null;
let busy = false;
let updatesPending = false;

function lock(isBusy) {
  busy = isBusy;
  for (const control of [choices, choose, refresh, next]) control.disabled = isBusy;
  if (!isBusy && updatesPending) {
    updatesPending = false;
    void reload();
  }
}

function setStatus(message, tone) {
  selectedStatus.textContent = message;
  selectedStatus.dataset.tone = tone;
}

/** Choosing is the lit button only while nothing is chosen. */
function showSelected(pack) {
  setStatus(`Đã chọn ${label(pack)}`, "good");
  choose.className = "";
}

function showFeedback(message) {
  feedback.textContent = message;
  feedback.hidden = message === "";
}

function isPack(pack) {
  return pack && typeof pack.package_id === "string" && typeof pack.version === "string"
    && typeof pack.title === "string" && typeof pack.is_deprecated === "boolean";
}

function label(pack) {
  return `${pack.title} · v${pack.version}${pack.is_deprecated ? " · Bản cũ" : ""}`;
}

async function loadPage(after = null) {
  const page = await invoke("pack_picker_page", { after });
  if (!Array.isArray(page?.packs) || !page.packs.every(isPack)
      || (page.selected !== null && !isPack(page.selected))
      || (page.next_after !== null && typeof page.next_after !== "string")) {
    throw new Error("Invalid local pack page");
  }
  currentAfter = after;
  nextAfter = page.next_after;
  next.hidden = nextAfter === null;
  choices.replaceChildren();
  for (const pack of page.packs) {
    const option = document.createElement("option");
    option.value = pack.package_id;
    option.textContent = label(pack);
    option.selected = pack.package_id === page.selected?.package_id;
    choices.append(option);
  }
  form.hidden = page.packs.length === 0;
  if (page.selected) {
    showSelected(page.selected);
    return;
  }
  choose.className = "primary";
  setStatus(after === null && page.packs.length === 0 ? "Chưa có bộ câu hỏi đã tải có thể dùng."
    : "Chưa chọn bộ câu hỏi cho phiên mới.", "wait");
}

async function reload(after = null) {
  if (busy) return;
  lock(true);
  showFeedback("");
  try {
    await loadPage(after);
  } catch {
    form.hidden = true;
    next.hidden = true;
    setStatus("Không thể đọc danh sách bộ câu hỏi.", "bad");
  } finally {
    lock(false);
  }
}

form.addEventListener("submit", async (event) => {
  event.preventDefault();
  if (busy) return;
  lock(true);
  showFeedback("");
  try {
    const selected = await invoke("select_local_pack", { packageId: choices.value });
    if (!isPack(selected)) throw new Error("Invalid pack selection");
    showSelected(selected);
    window.dispatchEvent(new Event("studio-pack-selection-changed"));
  } catch (error) {
    if (error === "pack_unavailable") {
      showFeedback("Phiên bản này hiện không thể dùng cho phiên mới.");
      try { await loadPage(); } catch { form.hidden = true; }
    } else {
      showFeedback("Không thể lưu bộ câu hỏi đã chọn.");
    }
  } finally {
    lock(false);
  }
});

refresh.addEventListener("click", () => reload());
next.addEventListener("click", () => reload(nextAfter));
window.addEventListener("focus", () => reload(currentAfter));
window.addEventListener("studio-packs-updated", () => {
  if (busy) updatesPending = true;
  else void reload();
});
await reload();
