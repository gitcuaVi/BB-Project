const form = document.querySelector("#activation-form");
const status = document.querySelector("#activation-status");
const deviceName = document.querySelector("#device-name");
const activationCode = document.querySelector("#activation-code");
const submitButton = form.querySelector("button");
const invoke = window.__TAURI__?.core?.invoke;

function setStatus(message, tone) {
  status.textContent = message;
  status.dataset.tone = tone;
}

function showActivated() {
  form.hidden = true;
  setStatus("Thiết bị đã lưu thông tin kích hoạt.", "good");
}

function showError(error) {
  const messages = {
    cloud_unconfigured: "Studio chưa được cấu hình địa chỉ Cloud.",
    cloud_origin_invalid: "Địa chỉ Cloud của Studio phải là một origin HTTPS.",
    code_invalid: "Nhập mã kích hoạt theo định dạng XXXX-XXXX.",
    code_rejected: "Mã kích hoạt sai, đã dùng hoặc hết hạn. Hãy lấy mã mới trên trang quản lý tài khoản.",
    device_name_invalid: "Nhập tên thiết bị từ 1 đến 100 ký tự.",
    studio_update_required: "Hãy cập nhật Studio trước khi kích hoạt.",
    activation_uncertain: "Cloud chưa xác nhận kết quả. Hãy kiểm tra thiết bị trên trang quản lý tài khoản trước khi dùng mã mới.",
    cloud_response_invalid: "Studio không đọc được phản hồi kích hoạt từ Cloud.",
    activation_in_progress: "Studio đang xử lý yêu cầu Cloud của thiết bị.",
    vault_failed: "Studio không đọc hoặc lưu được thông tin kích hoạt trong Windows Credential Manager.",
    activation_not_saved: "Mã kích hoạt đã được dùng nhưng Studio không lưu được thông tin thiết bị. Hãy xóa thiết bị này trên trang quản lý tài khoản rồi kích hoạt lại bằng mã mới.",
  };
  if (error?.code === "already_activated") {
    showActivated();
  } else if (error?.code === "rate_limited" && Number.isSafeInteger(error.retry_after_s)) {
    setStatus(`Hãy thử lại sau ${error.retry_after_s} giây.`, "wait");
  } else {
    // A Studio built without a Cloud address plays from local packs; nothing is broken.
    setStatus(Object.hasOwn(messages, error?.code) ? messages[error.code] : "Studio không thể kiểm tra kích hoạt thiết bị.",
      error?.code === "cloud_unconfigured" ? "idle" : "bad");
  }
}

form.addEventListener("submit", async (event) => {
  event.preventDefault();
  submitButton.disabled = true;
  setStatus("Đang kích hoạt thiết bị…", "wait");
  const code = activationCode.value;
  activationCode.value = "";
  try {
    await invoke("activate_device", { activationCode: code, deviceName: deviceName.value });
    showActivated();
  } catch (error) {
    showError(error);
  } finally {
    submitButton.disabled = false;
  }
});

async function loadActivationState() {
  try {
    const state = await invoke("activation_state");
    if (state === "activated") {
      showActivated();
    } else if (state === "awaiting_code") {
      setStatus("Lấy mã kích hoạt trên trang quản lý tài khoản rồi nhập vào Studio.", "wait");
      form.hidden = false;
    } else if (state === "reactivation_required") {
      setStatus("Hãy kiểm tra thiết bị cũ trên trang quản lý tài khoản, lấy mã mới và kích hoạt lại Studio.", "bad");
      form.hidden = false;
    } else {
      showError(null);
    }
  } catch (error) {
    showError(error);
  }
}

window.addEventListener("studio-device-activation-changed", loadActivationState);
await loadActivationState();
