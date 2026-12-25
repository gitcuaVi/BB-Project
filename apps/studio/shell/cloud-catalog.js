const list = document.querySelector("#catalog-packs");
const status = document.querySelector("#catalog-status");
const feedback = document.querySelector("#catalog-feedback");
const syncButton = document.querySelector("#catalog-sync");
const first = document.querySelector("#catalog-first");
const next = document.querySelector("#catalog-next");
const invoke = window.__TAURI__?.core?.invoke;
const syncBatchSize = 10;

let nextAfter = null;
let currentAfter = null;
let busy = false;
let downloadButtons = [];

function lock(isBusy) {
  busy = isBusy;
  for (const control of [syncButton, first, next, ...downloadButtons]) control.disabled = isBusy;
}

function isPack(pack) {
  return pack && typeof pack.package_id === "string" && typeof pack.game_pack_id === "string"
    && typeof pack.game_pack_version === "string" && typeof pack.is_deprecated === "boolean"
    && typeof pack.is_installed === "boolean" && typeof pack.requires_studio_update === "boolean";
}

// textContent keeps names that came from the Cloud inert.
function createText(tag, text, tone) {
  const element = document.createElement(tag);
  element.textContent = text;
  if (tone) element.dataset.tone = tone;
  return element;
}

function createDownloadButton(pack) {
  const download = createText("button", "Tải gói");
  download.type = "button";
  download.setAttribute("aria-label", `Tải ${pack.game_pack_id} phiên bản ${pack.game_pack_version}`);
  download.disabled = busy;
  download.addEventListener("click", () => installPack(pack));
  return download;
}

/** Name and version on the left, what this machine has or can do on the right. */
function createRow(pack, download) {
  const item = document.createElement("li");
  const title = document.createElement("div");
  title.append(
    createText("b", pack.game_pack_id),
    createText("small", `Phiên bản ${pack.game_pack_version}${pack.is_deprecated ? " · Bản cũ" : ""}`),
  );
  item.append(title);
  if (pack.is_installed) item.append(createText("span", "Đã tải", "good"));
  if (pack.requires_studio_update) item.append(createText("span", "Cần cập nhật Studio", "wait"));
  if (download) item.append(download);
  return item;
}

function errorMessage(error, fallback) {
  const messages = {
    cloud_unconfigured: "Studio chưa được cấu hình địa chỉ Cloud.",
    cloud_origin_invalid: "Địa chỉ Cloud của Studio không hợp lệ.",
    catalog_origin_changed: "Catalog cục bộ thuộc một địa chỉ Cloud khác.",
    catalog_storage_error: "Không thể đọc hoặc lưu catalog cục bộ.",
    activation_required: "Hãy kích hoạt thiết bị để tiếp tục.",
    refresh_uncertain: "Hãy lấy mã mới để kích hoạt lại thiết bị.",
    refresh_not_saved: "Studio không lưu được token mới. Hãy kích hoạt lại thiết bị.",
    activation_in_progress: "Studio đang xử lý yêu cầu Cloud của thiết bị.",
    cloud_access_expired: "Quyền truy cập Cloud đã hết hạn. Hãy thử lại.",
    package_keys_unconfigured: "Bản Studio này chưa có khóa xác minh gói Cloud.",
    package_keys_invalid: "Cấu hình khóa xác minh gói Cloud của bản Studio này không hợp lệ.",
    package_access_denied: "Thiết bị này không có quyền tải gói.",
    package_unavailable: "Phiên bản này không còn tải được. Hãy đồng bộ catalog.",
    package_install_busy: "Studio đang cài một gói khác.",
    package_verification_failed: "Gói tải về không vượt qua bước xác minh.",
    package_storage_error: "Không thể lưu gói trên máy này.",
    studio_update_required: "Hãy cập nhật Studio để tải gói này.",
  };
  if (error?.code === "rate_limited" && Number.isSafeInteger(error.retry_after_s)) {
    return `Hãy thử lại sau ${error.retry_after_s} giây.`;
  }
  return Object.hasOwn(messages, error?.code) ? messages[error.code] : fallback;
}

function showFeedback(message, tone) {
  feedback.textContent = message;
  feedback.dataset.tone = tone;
  feedback.hidden = false;
}

function showCloudError(error, fallback) {
  showFeedback(errorMessage(error, fallback), "bad");
  if (["activation_required", "refresh_uncertain", "refresh_not_saved"].includes(error?.code)) {
    window.dispatchEvent(new Event("studio-device-activation-changed"));
  }
}

async function loadPage(after = null) {
  try {
    const page = await invoke("cloud_catalog_page", { after });
    if (!Array.isArray(page?.packs) || !page.packs.every(isPack)
        || (page.next_after !== null && typeof page.next_after !== "string")) {
      throw new Error("Invalid cached catalog page");
    }
    nextAfter = page.next_after;
    currentAfter = after;
    next.hidden = nextAfter === null;
    first.hidden = after === null;
    const rows = page.packs.map((pack) => {
      const download = pack.is_installed || pack.requires_studio_update ? null : createDownloadButton(pack);
      return { row: createRow(pack, download), download };
    });
    list.replaceChildren(...rows.map(({ row }) => row));
    downloadButtons = rows.flatMap(({ download }) => (download ? [download] : []));
    list.hidden = page.packs.length === 0;
    // Lit only while there is nothing to pick from.
    syncButton.className = list.hidden && after === null ? "primary" : "";
    status.textContent = list.hidden ? (after === null ? "Chưa có bộ câu hỏi trong catalog cục bộ."
      : "Trang này không còn bộ câu hỏi.") : "";
    status.dataset.tone = "idle";
  } catch (error) {
    status.textContent = ["cloud_unconfigured", "cloud_origin_invalid", "catalog_origin_changed"].includes(error?.code)
      ? errorMessage(error) : "Không thể đọc catalog cục bộ.";
    status.dataset.tone = error?.code === "cloud_unconfigured" ? "idle" : "bad";
    syncButton.hidden = ["cloud_unconfigured", "cloud_origin_invalid", "catalog_origin_changed"].includes(error?.code);
  }
}

async function installPack(pack) {
  if (busy) return;
  lock(true);
  showFeedback(`Đang tải ${pack.game_pack_id} · v${pack.game_pack_version}…`, "wait");
  try {
    const result = await invoke("install_cloud_pack", { packageId: pack.package_id });
    if (typeof result?.cleanup_pending !== "boolean") throw new Error("Invalid installation receipt");
    showFeedback(result.cleanup_pending
      ? "Đã cài gói. Studio chưa dọn được tệp tải tạm."
      : "Đã cài gói. Bạn có thể chọn trong danh sách bộ câu hỏi đã tải.", "good");
    window.dispatchEvent(new Event("studio-packs-updated"));
    await loadPage(currentAfter);
  } catch (error) {
    showCloudError(error, "Không thể tải gói. Bấm tải lại để tiếp tục.");
    if (error?.code === "package_unavailable") await loadPage(currentAfter);
  } finally {
    lock(false);
  }
}

async function changePage(after) {
  if (busy) return;
  lock(true);
  feedback.hidden = true;
  await loadPage(after);
  lock(false);
}

async function syncCatalog() {
  if (busy) return;
  lock(true);
  showFeedback("Đang đồng bộ catalog…", "wait");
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
    if (hasMore) showFeedback("Catalog còn phiên bản để đồng bộ.", "wait");
    else showFeedback("Đã đồng bộ catalog.", "good");
  } catch (error) {
    showCloudError(error, "Không thể đồng bộ catalog Cloud lúc này.");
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
