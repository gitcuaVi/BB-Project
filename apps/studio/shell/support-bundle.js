const exportButton = document.querySelector("#support-export");
const feedback = document.querySelector("#support-feedback");
const invoke = window.__TAURI__?.core?.invoke;
const errors = {
  support_bundle_failed: "Không thể ghi gói hỗ trợ. Hãy thử lưu vào thư mục khác.",
  runtime_unavailable: "Studio chưa sẵn sàng.",
};

function show(message, tone) {
  feedback.textContent = message;
  feedback.dataset.tone = tone;
  feedback.hidden = false;
}

exportButton.addEventListener("click", async () => {
  if (exportButton.disabled) return;
  exportButton.disabled = true;
  feedback.hidden = true;
  try {
    const saved = await invoke("export_support_bundle");
    if (saved === true) show("Đã xuất gói hỗ trợ.", "good");
  } catch (error) {
    show(Object.hasOwn(errors, error) ? errors[error] : "Không thể xuất gói hỗ trợ.", "bad");
  } finally {
    exportButton.disabled = false;
  }
});
