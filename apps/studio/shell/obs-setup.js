const copy = document.querySelector("#obs-copy-url");
const check = document.querySelector("#obs-check-connection");
const diagnostics = document.querySelector("#obs-copy-diagnostics");
const confirm = document.querySelector("#obs-confirm-playback");
const status = document.querySelector("#obs-copy-status");
const invoke = window.__TAURI__?.core?.invoke;
let isPlaybackConfirmed = false;

/** `action` resolves to `[message, tone]`. */
async function reportResult(action, errorMessage) {
  if (copy.disabled) return;
  for (const control of [copy, check, diagnostics, confirm]) control.disabled = true;
  status.hidden = true;
  try {
    [status.textContent, status.dataset.tone] = await action();
  } catch (error) {
    [status.textContent, status.dataset.tone] = [errorMessage(error), "bad"];
  } finally {
    status.hidden = false;
    for (const control of [copy, check, diagnostics, confirm]) control.disabled = false;
  }
}

const copyError = (error) => error === "obs_clipboard_unavailable"
  ? "Không thể sao chép vào clipboard. Hãy thử lại."
  : "Studio chưa sẵn sàng cấp URL cho OBS.";

copy.addEventListener("click", () => reportResult(async () => {
  await invoke("copy_obs_browser_source");
  return ["Đã sao chép URL. Dán vào trường URL của nguồn Browser trong OBS.", "good"];
}, copyError));

diagnostics.addEventListener("click", () => reportResult(async () => {
  await invoke("copy_obs_diagnostics_url");
  return ["Đã sao chép URL kiểm thử. Trang sẽ hiện mẫu hình và phát một âm ngắn khi mở.", "good"];
}, copyError));

const connectionMessages = {
  awaiting_url: ["Hãy sao chép URL và thêm Browser Source trong OBS.", "wait"],
  awaiting_connection: ["Chưa nhận được kết nối. Hãy kiểm tra URL và làm mới Browser Source trong OBS.", "wait"],
  connected: ["Browser Source đã kết nối. Hãy kiểm tra âm thanh ở mixer OBS.", "good"],
  playback_confirmed: ["Đã xác nhận hình và âm OBS cho lần kết nối hiện tại.", "good"],
};

function connectionMessage(connection) {
  if (!Object.hasOwn(connectionMessages, connection)) throw new Error("Invalid OBS Browser Source status");
  isPlaybackConfirmed = connection === "playback_confirmed";
  confirm.textContent = isPlaybackConfirmed ? "Bỏ xác nhận hình và âm" : "Xác nhận đã kiểm hình và âm";
  return connectionMessages[connection];
}

check.addEventListener("click", () => reportResult(async () => (
  connectionMessage(await invoke("obs_browser_source_status"))
), () => "Không thể kiểm tra kết nối Browser Source."));

confirm.addEventListener("click", () => reportResult(async () => (
  connectionMessage(await invoke("set_obs_playback_confirmation", { confirmed: !isPlaybackConfirmed }))
), (error) => error === "obs_browser_source_disconnected"
  ? "Hãy kết nối Browser Source trước khi xác nhận hình và âm."
  : "Không thể cập nhật xác nhận hình và âm."));
