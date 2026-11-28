const copy = document.querySelector("#obs-copy-url");
const check = document.querySelector("#obs-check-connection");
const status = document.querySelector("#obs-copy-status");
const invoke = window.__TAURI__?.core?.invoke;

async function reportResult(action, errorMessage) {
  if (copy.disabled) return;
  copy.disabled = true;
  check.disabled = true;
  status.hidden = true;
  try {
    status.textContent = await action();
  } catch (error) {
    status.textContent = errorMessage(error);
  } finally {
    status.hidden = false;
    copy.disabled = false;
    check.disabled = false;
  }
}

copy.addEventListener("click", () => reportResult(async () => {
  await invoke("copy_obs_browser_source");
  return "Đã sao chép URL. Dán vào trường URL của nguồn Browser trong OBS.";
}, (error) => error === "obs_clipboard_unavailable"
  ? "Không thể sao chép vào clipboard. Hãy thử lại."
  : "Studio chưa sẵn sàng cấp URL cho OBS."));

const connectionMessages = {
  awaiting_url: "Hãy sao chép URL và thêm Browser Source trong OBS.",
  awaiting_connection: "Chưa nhận được kết nối. Hãy kiểm tra URL và làm mới Browser Source trong OBS.",
  connected: "Browser Source đã kết nối. Hãy kiểm tra âm thanh ở mixer OBS.",
};

check.addEventListener("click", () => reportResult(async () => {
  const connection = await invoke("obs_browser_source_status");
  if (!Object.hasOwn(connectionMessages, connection)) throw new Error("Invalid OBS Browser Source status");
  return connectionMessages[connection];
}, () => "Không thể kiểm tra kết nối Browser Source."));
