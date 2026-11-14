/**
 * Sinh fixtures/scenarios/entitlements/*.json.
 *
 * Mỗi lần chạy tạo một cặp khóa Ed25519 tạm: chỉ public key được ghi vào fixture, private key
 * không rời process. Chạy lại sẽ đổi chữ ký; review diff như golden file.
 *
 *   node tools/generate-entitlement-fixtures.ts
 */
import { generateKeyPairSync, sign, type KeyObject } from "node:crypto";
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { canonicalizeJson } from "../tests/canonical-json.ts";
import { BUILT_IN_FREE } from "../tests/entitlement-rules.ts";

const OUTPUT_DIR = fileURLToPath(new URL("../fixtures/scenarios/entitlements", import.meta.url));
const KEY_ID = "fixture-signing-key-2026";
const DEVICE_ID = "device-0001";
const ISSUED_AT = Date.parse("2026-11-15T08:00:00.000Z");
const HOUR = 3600 * 1000;
const PREMIUM_PACK = "pack-animals";

type Json = Record<string, unknown>;
type Phase = "idle" | "session_start" | "during_session" | "session_end";

interface Step {
  readonly at_hours: number;
  readonly phase: Phase;
  readonly expected: { readonly source: "snapshot" | "fallback"; readonly reason?: string; readonly plan: "free" | "pro"; readonly max_platforms: number; readonly can_use_premium_pack: boolean };
}

const PRO = { max_platforms: 3, max_questions_per_session: 500, ai_voice: true, custom_themes: true, all_premium_packs: true };
const iso = (offsetHours: number) => new Date(ISSUED_AT + offsetHours * HOUR).toISOString();

function snapshot(overrides: Json = {}): Json {
  return {
    schema_version: 1,
    snapshot_id: "snapshot-0001",
    account_id: "account-0001",
    device_id: DEVICE_ID,
    plan: "pro",
    plan_expires_at: iso(24 * 30),
    capabilities: PRO,
    fallback_capabilities: BUILT_IN_FREE,
    grants: [],
    issued_at: iso(0),
    valid_until: iso(72),
    ...overrides,
  };
}

function signed(unsigned: Json, privateKey: KeyObject): Json {
  const value = sign(null, new TextEncoder().encode(canonicalizeJson(unsigned)), privateKey).toString("base64url");
  return { ...unsigned, signature: { algorithm: "ed25519", key_id: KEY_ID, canonicalization: "jcs-rfc8785", value } };
}

const pro = { source: "snapshot", plan: "pro", max_platforms: 3, can_use_premium_pack: true } as const;
const free = (reason: string) => ({ source: "fallback", reason, plan: "free", max_platforms: 1, can_use_premium_pack: false }) as const;

function scenarios(privateKey: KeyObject): Json[] {
  const proSnapshot = signed(snapshot(), privateKey);
  const forged = { ...signed(snapshot({ plan: "free", capabilities: BUILT_IN_FREE }), privateKey) };
  forged.plan = "pro";
  forged.capabilities = PRO;
  const step = (at_hours: number, phase: Phase, expected: Step["expected"]): Step => ({ at_hours, phase, expected });

  return [
    { name: "pro-snapshot-active", description: "Snapshot Pro hợp lệ, còn hạn: dùng capability Pro.", snapshot: proSnapshot, steps: [step(1, "idle", pro)] },
    {
      name: "cloud-outage-within-grace",
      description: "Mất cloud 70 giờ (grace 72 giờ): vẫn dùng snapshot cũ, start phiên mới bình thường.",
      snapshot: proSnapshot,
      steps: [step(70, "session_start", pro)],
    },
    {
      name: "snapshot-expired-falls-back-to-free",
      description: "Quá valid_until mà không lấy được snapshot mới: dùng fallback_capabilities (Free) đã ký.",
      snapshot: proSnapshot,
      steps: [step(73, "idle", free("snapshot_expired"))],
    },
    {
      name: "running-session-keeps-capabilities",
      description: "Phiên start lúc snapshot còn hạn, snapshot hết hạn giữa phiên: phiên đang chạy giữ Pro tới khi kết thúc; phiên mới sau đó là Free.",
      snapshot: proSnapshot,
      steps: [
        step(71, "session_start", pro),
        step(75, "during_session", pro),
        step(75, "idle", free("snapshot_expired")),
        step(76, "session_end", free("snapshot_expired")),
        step(76, "session_start", free("snapshot_expired")),
      ],
    },
    {
      name: "plan-expiry-caps-validity",
      description: "Pro hết hạn sau 10 giờ: server đặt valid_until = plan_expires_at, nên offline không kéo dài Pro.",
      snapshot: signed(snapshot({ plan_expires_at: iso(10), valid_until: iso(10) }), privateKey),
      steps: [step(9, "idle", pro), step(11, "idle", free("snapshot_expired"))],
    },
    {
      name: "forged-plan-rejected",
      description: "Client sửa plan free → pro trong snapshot: sai chữ ký, dùng Free đóng gói sẵn.",
      snapshot: forged,
      steps: [step(1, "session_start", free("signature_invalid"))],
    },
    {
      name: "snapshot-of-another-device-rejected",
      description: "Chép snapshot từ máy khác: device_id không khớp, dùng Free.",
      snapshot: signed(snapshot({ device_id: "device-0002" }), privateKey),
      steps: [step(1, "idle", free("device_mismatch"))],
    },
    {
      name: "unknown-signing-key-rejected",
      description: "Snapshot ký bằng khóa Studio không tin: dùng Free.",
      snapshot: { ...proSnapshot, signature: { ...(proSnapshot.signature as Json), key_id: "attacker-key" } },
      steps: [step(1, "idle", free("signature_key_unknown"))],
    },
    {
      name: "snapshot-from-the-future-rejected",
      description: "issued_at sau đồng hồ máy hơn 5 phút (chỉnh giờ để kéo dài grace): dùng Free.",
      snapshot: signed(snapshot({ issued_at: iso(2), valid_until: iso(74) }), privateKey),
      steps: [step(1, "idle", free("snapshot_from_future"))],
    },
    {
      name: "pack-grant-expires",
      description: "Free với grant game pack premium tới giờ thứ 5: trước đó dùng được, sau đó không, snapshot vẫn còn hạn.",
      snapshot: signed(snapshot({ plan: "free", plan_expires_at: undefined, capabilities: BUILT_IN_FREE, grants: [{ kind: "game_pack", item_id: PREMIUM_PACK, expires_at: iso(5) }] }), privateKey),
      steps: [
        step(1, "idle", { source: "snapshot", plan: "free", max_platforms: 1, can_use_premium_pack: true }),
        step(6, "idle", { source: "snapshot", plan: "free", max_platforms: 1, can_use_premium_pack: false }),
      ],
    },
    { name: "no-snapshot-uses-built-in-free", description: "Chưa từng lấy snapshot (cài mới, offline): Free đóng gói sẵn.", snapshot: null, steps: [step(1, "idle", free("no_snapshot"))] },
  ];
}

function main(): void {
  const { privateKey, publicKey } = generateKeyPairSync("ed25519");
  const publicJwk = publicKey.export({ format: "jwk" });
  rmSync(OUTPUT_DIR, { recursive: true, force: true });
  mkdirSync(OUTPUT_DIR, { recursive: true });
  for (const scenario of scenarios(privateKey)) {
    const { name, snapshot: value, ...rest } = scenario as { name: string; snapshot: Json | null } & Json;
    const document = {
      scenario_version: 1,
      description: rest.description,
      trusted_public_keys: { [KEY_ID]: publicJwk.x },
      device_id: DEVICE_ID,
      issued_at: iso(0),
      premium_game_pack_id: PREMIUM_PACK,
      snapshot_text: value === null ? null : `${JSON.stringify(value, null, 2)}\n`,
      steps: rest.steps,
    };
    writeFileSync(join(OUTPUT_DIR, `${name}.json`), `${JSON.stringify(document, null, 2)}\n`);
  }
}

main();
