const copy = document.querySelector("#obs-copy-url");
const status = document.querySelector("#obs-copy-status");
const invoke = window.__TAURI__?.core?.invoke;

copy.addEventListener("click", async () => {
  if (copy.disabled) return;
  copy.disabled = true;
  status.hidden = true;
  try {
    await invoke("copy_obs_browser_source");
    status.textContent = "Đã sao chép URL. Dán vào trường URL của nguồn Browser trong OBS.";
  } catch (error) {
    status.textContent = error === "obs_clipboard_unavailable"
      ? "Không thể sao chép vào clipboard. Hãy thử lại."
      : "Studio chưa sẵn sàng cấp URL cho OBS.";
  } finally {
    status.hidden = false;
    copy.disabled = false;
  }
});
