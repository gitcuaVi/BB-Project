const list = document.querySelector("#catalog-packs");
const status = document.querySelector("#catalog-status");
const feedback = document.querySelector("#catalog-feedback");
const syncButton = document.querySelector("#catalog-sync");
const first = document.querySelector("#catalog-first");
const next = document.querySelector("#catalog-next");
const invoke = window.__TAURI__?.core?.invoke;
const syncBatchSize = 10;

let nextAfter = null;
let busy = false;

function lock(isBusy) {
  busy = isBusy;
  for (const control of [syncButton, first, next]) control.disabled = isBusy;
}

function isPack(pack) {
  return pack && typeof pack.package_id === "string" && typeof pack.game_pack_id === "string"
    && typeof pack.game_pack_version === "string" && typeof pack.is_deprecated === "boolean"
    && typeof pack.is_installed === "boolean" && typeof pack.requires_studio_update === "boolean";
}

function packLabel(pack) {
  const version = `${pack.game_pack_id} · v${pack.game_pack_version}`;
  const labels = [version];
  if (pack.is_installed) labels.push("Đã tải");
  if (pack.is_deprecated) labels.push("Bản cũ");
  if (pack.requires_studio_update) labels.push("Cần cập nhật Studio");
  return labels.join(" · ");
}

function errorMessage(error) {
  const messages = {
    cloud_unconfigured: "Studio chưa được cấu hình địa chỉ Cloud.",
    cloud_origin_invalid: "Địa chỉ Cloud của Studio không hợp lệ.",
    catalog_origin_changed: "Catalog cục bộ thuộc một địa chỉ Cloud khác.",
    catalog_storage_error: "Không thể đọc hoặc lưu catalog cục bộ.",
    activation_required: "Hãy kích hoạt thiết bị trước khi đồng bộ catalog.",
    refresh_uncertain: "Hãy lấy mã mới để kích hoạt lại thiết bị.",
    refresh_not_saved: "Studio không lưu được token mới. Hãy kích hoạt lại thiết bị.",
    activation_in_progress: "Studio đang xử lý yêu cầu Cloud của thiết bị.",
  };
  if (error?.code === "rate_limited" && Number.isSafeInteger(error.retry_after_s)) {
    return `Hãy đồng bộ lại sau ${error.retry_after_s} giây.`;
  }
  return Object.hasOwn(messages, error?.code) ? messages[error.code] : "Không thể đồng bộ catalog Cloud lúc này.";
}

function showFeedback(message) {
  feedback.textContent = message;
  feedback.hidden = message === "";
}

async function loadPage(after = null) {
  try {
    const page = await invoke("cloud_catalog_page", { after });
    if (!Array.isArray(page?.packs) || !page.packs.every(isPack)
        || (page.next_after !== null && typeof page.next_after !== "string")) {
      throw new Error("Invalid cached catalog page");
    }
    nextAfter = page.next_after;
    next.hidden = nextAfter === null;
    first.hidden = after === null;
    list.replaceChildren();
    for (const pack of page.packs) {
      const item = document.createElement("li");
      item.textContent = packLabel(pack);
      list.append(item);
    }
    list.hidden = page.packs.length === 0;
    status.textContent = list.hidden ? (after === null ? "Chưa có bộ câu hỏi trong catalog cục bộ."
      : "Trang này không còn bộ câu hỏi.") : "";
  } catch (error) {
    status.textContent = ["cloud_unconfigured", "cloud_origin_invalid", "catalog_origin_changed"].includes(error?.code)
      ? errorMessage(error) : "Không thể đọc catalog cục bộ.";
    syncButton.hidden = ["cloud_unconfigured", "cloud_origin_invalid", "catalog_origin_changed"].includes(error?.code);
  }
}

async function changePage(after) {
  if (busy) return;
  lock(true);
  await loadPage(after);
  lock(false);
}

async function syncCatalog() {
  if (busy) return;
  lock(true);
  showFeedback("Đang đồng bộ catalog…");
  let hasMore = true;
  let changedCount = 0;
  try {
    for (let page = 0; page < syncBatchSize && hasMore; page += 1) {
      const result = await invoke("sync_cloud_catalog_page");
      if (typeof result?.has_more !== "boolean" || !Number.isSafeInteger(result.changed_count)
          || result.changed_count < 0) {
        throw new Error("Invalid Cloud catalog sync result");
      }
      hasMore = result.has_more;
      changedCount += result.changed_count;
      syncButton.textContent = hasMore ? "Đồng bộ tiếp" : "Đồng bộ catalog";
    }
    showFeedback(hasMore ? "Catalog còn phiên bản để đồng bộ." : "Đã đồng bộ catalog.");
  } catch (error) {
    showFeedback(errorMessage(error));
    if (["activation_required", "refresh_uncertain", "refresh_not_saved"].includes(error?.code)) {
      window.dispatchEvent(new Event("studio-device-activation-changed"));
    }
  } finally {
    if (changedCount > 0) window.dispatchEvent(new Event("studio-packs-updated"));
    await loadPage();
    lock(false);
  }
}

syncButton.addEventListener("click", syncCatalog);
first.addEventListener("click", () => changePage(null));
next.addEventListener("click", () => changePage(nextAfter));
await changePage(null);
