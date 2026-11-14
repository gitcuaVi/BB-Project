/**
 * Reference implementation của quy tắc Studio dùng entitlement snapshot (contracts README, mục
 * "Entitlement"). Chỉ dùng để kiểm chứng scenario fixtures; Studio (Rust) và Cloud (PHP) tự
 * implement và chạy cùng scenarios.
 */
import { createPublicKey, verify } from "node:crypto";
import { canonicalizeJson } from "./canonical-json.ts";

export interface Capabilities {
  readonly max_platforms: number;
  readonly max_questions_per_session: number;
  readonly ai_voice: boolean;
  readonly custom_themes: boolean;
  readonly all_premium_packs: boolean;
}

export interface Grant {
  readonly kind: "game_pack" | "theme" | "voice";
  readonly item_id: string;
  readonly expires_at?: string;
}

interface Snapshot {
  readonly device_id: string;
  readonly plan: "free" | "pro";
  readonly capabilities: Capabilities;
  readonly fallback_capabilities: Capabilities;
  readonly grants: readonly Grant[];
  readonly issued_at: string;
  readonly valid_until: string;
  readonly signature: { readonly key_id: string; readonly value: string };
}

export type FallbackReason =
  | "no_snapshot"
  | "snapshot_invalid"
  | "signature_key_unknown"
  | "signature_invalid"
  | "device_mismatch"
  | "snapshot_from_future"
  | "snapshot_expired";

export interface EntitlementDecision {
  readonly source: "snapshot" | "fallback";
  readonly reason?: FallbackReason;
  readonly plan: "free" | "pro";
  readonly capabilities: Capabilities;
  readonly grants: readonly Grant[];
}

export interface EntitlementContext {
  /** key_id → Ed25519 public key base64url, đóng gói sẵn trong Studio. */
  readonly trustedPublicKeys: ReadonlyMap<string, string>;
  readonly deviceId: string;
  readonly now: Date;
  readonly isValidSnapshot: (snapshot: unknown) => boolean;
}

/** Mức Free đóng gói sẵn trong Studio, dùng khi không có snapshot đáng tin nào. */
export const BUILT_IN_FREE: Capabilities = {
  max_platforms: 1,
  max_questions_per_session: 30,
  ai_voice: false,
  custom_themes: false,
  all_premium_packs: false,
};

/** Đồng hồ máy được lệch tối đa chừng này so với Cloud. */
export const CLOCK_SKEW_MS = 5 * 60 * 1000;

function fallback(reason: FallbackReason, capabilities: Capabilities = BUILT_IN_FREE): EntitlementDecision {
  return { source: "fallback", reason, plan: "free", capabilities, grants: [] };
}

function parse(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}

function isSignatureValid(snapshot: Snapshot, publicKey: string): boolean {
  const { signature, ...unsigned } = snapshot;
  const key = createPublicKey({ key: { kty: "OKP", crv: "Ed25519", x: publicKey }, format: "jwk" });
  return verify(null, new TextEncoder().encode(canonicalizeJson(unsigned)), key, Buffer.from(signature.value, "base64url"));
}

/**
 * Thứ tự cố định: schema → khóa → chữ ký → device → thời điểm phát → hạn. Chỉ snapshot đã qua chữ ký
 * mới được dùng fallback_capabilities của nó; còn lại dùng BUILT_IN_FREE.
 */
export function evaluateSnapshot(snapshotText: string | null, context: EntitlementContext): EntitlementDecision {
  if (snapshotText === null) return fallback("no_snapshot");
  const parsed = parse(snapshotText);
  if (parsed === undefined || !context.isValidSnapshot(parsed)) return fallback("snapshot_invalid");
  const snapshot = parsed as Snapshot;

  const publicKey = context.trustedPublicKeys.get(snapshot.signature.key_id);
  if (publicKey === undefined) return fallback("signature_key_unknown");
  if (!isSignatureValid(snapshot, publicKey)) return fallback("signature_invalid");
  if (snapshot.device_id !== context.deviceId) return fallback("device_mismatch");

  const now = context.now.getTime();
  if (now < Date.parse(snapshot.issued_at) - CLOCK_SKEW_MS) return fallback("snapshot_from_future");
  if (now >= Date.parse(snapshot.valid_until)) return fallback("snapshot_expired", snapshot.fallback_capabilities);

  const grants = snapshot.grants.filter((grant) => grant.expires_at === undefined || now < Date.parse(grant.expires_at));
  return { source: "snapshot", plan: snapshot.plan, capabilities: snapshot.capabilities, grants };
}

/** Game pack premium cần all_premium_packs hoặc grant game_pack còn hạn. */
export function canUseGamePack(decision: EntitlementDecision, gamePackId: string, accessTier: "free" | "premium"): boolean {
  if (accessTier === "free" || decision.capabilities.all_premium_packs) return true;
  return decision.grants.some((grant) => grant.kind === "game_pack" && grant.item_id === gamePackId);
}

/**
 * Capability của một phiên được chốt lúc start và giữ tới khi phiên kết thúc: snapshot hết hạn hay
 * mất cloud giữa phiên không cắt phiên. Phiên mới dùng quyết định mới nhất.
 */
export class SessionEntitlements {
  #pinned: EntitlementDecision | undefined;

  start(decision: EntitlementDecision): EntitlementDecision {
    this.#pinned = decision;
    return decision;
  }

  current(latest: EntitlementDecision): EntitlementDecision {
    return this.#pinned ?? latest;
  }

  end(): void {
    this.#pinned = undefined;
  }
}
