/**
 * Reference implementation của quy tắc áp dụng trang SyncChanges (contracts README, mục
 * "Đồng bộ catalog"). Pure function: caller commit state mới (catalog + cursor) trong một
 * transaction; nếu bị ngắt trước commit, cursor cũ còn nguyên và trang được tải lại.
 */

export type PackageStatus = "available" | "deprecated" | "revoked";

export interface CatalogPackage {
  readonly game_pack_id: string;
  readonly status: PackageStatus;
}

export interface CatalogState {
  readonly cursor: string | null;
  readonly packages: Readonly<Record<string, CatalogPackage>>;
}

export interface CatalogChange {
  readonly change_type: "package_published" | "package_deprecated" | "package_revoked";
  readonly game_pack_id: string;
  readonly package_id: string;
}

export interface SyncChangesPage {
  readonly next_cursor: string;
  readonly changes: readonly CatalogChange[];
}

const STATUS_RANK: Readonly<Record<PackageStatus, number>> = { available: 0, deprecated: 1, revoked: 2 };

/** Trạng thái chỉ tiến: replay hoặc nhận lại change cũ không bao giờ "hồi sinh" package. */
function advanceStatus(current: PackageStatus | undefined, next: PackageStatus): PackageStatus {
  if (current === undefined) return next;
  return STATUS_RANK[next] > STATUS_RANK[current] ? next : current;
}

function targetStatus(changeType: CatalogChange["change_type"]): PackageStatus {
  switch (changeType) {
    case "package_published":
      return "available";
    case "package_deprecated":
      return "deprecated";
    case "package_revoked":
      return "revoked";
  }
}

/**
 * Mỗi change nhắm đúng một package_id. Không có change "xóa cả game pack" vì nó phụ thuộc
 * tập package client đang biết: áp dụng lại sẽ revoke nhầm version publish sau đó.
 */
function applyChange(packages: Record<string, CatalogPackage>, change: CatalogChange): void {
  packages[change.package_id] = {
    game_pack_id: change.game_pack_id,
    status: advanceStatus(packages[change.package_id]?.status, targetStatus(change.change_type)),
  };
}

export function applySyncPage(state: CatalogState, page: SyncChangesPage): CatalogState {
  const packages: Record<string, CatalogPackage> = { ...state.packages };
  for (const change of page.changes) {
    applyChange(packages, change);
  }
  return { cursor: page.next_cursor, packages };
}
