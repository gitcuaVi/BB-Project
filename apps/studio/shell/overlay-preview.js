const open = document.querySelector("#overlay-preview-open");
const feedback = document.querySelector("#overlay-preview-feedback");
const invoke = window.__TAURI__?.core?.invoke;

open.addEventListener("click", async () => {
  if (open.disabled) return;
  open.disabled = true;
  feedback.hidden = true;
  try {
    await invoke("open_overlay_preview");
  } catch {
    feedback.textContent = "Không thể mở cửa sổ xem trước Overlay. Hãy thử lại.";
    feedback.hidden = false;
  } finally {
    open.disabled = false;
  }
});
