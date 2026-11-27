/**
 * Reference implementation của quy tắc xác minh content package trước khi activate
 * (contracts README, mục "Xác minh package"). Chỉ dùng để kiểm chứng scenario fixtures;
 * apps/studio/runtime (package_verification) và services/core-api tự implement và chạy cùng scenarios.
 */
import { createHash, createPublicKey, verify } from "node:crypto";
import { canonicalizeJson } from "./canonical-json.ts";

export type VerificationRejectReason =
  | "manifest_size_mismatch"
  | "manifest_checksum_mismatch"
  | "manifest_invalid"
  | "signature_key_unknown"
  | "signature_invalid"
  | "package_identity_mismatch"
  | "studio_version_too_old"
  | "file_missing"
  | "file_size_mismatch"
  | "file_checksum_mismatch"
  | "content_invalid";

export type VerificationDecision =
  | { readonly decision: "activate" }
  | { readonly decision: "reject"; readonly reason: VerificationRejectReason };

export interface PublishedChange {
  readonly package_id: string;
  readonly game_pack_id: string;
  readonly game_pack_version: string;
  readonly manifest_sha256: string;
  readonly manifest_size_bytes: number;
  readonly minimum_studio_version: string;
}

export interface PackageDownload {
  readonly manifestBytes: Uint8Array;
  /** Byte đã tải, theo `path` trong manifest. */
  readonly files: ReadonlyMap<string, Uint8Array>;
}

export interface VerificationContext {
  readonly publishedChange: PublishedChange;
  /** key_id → Ed25519 public key 32 byte, base64url. Đóng gói sẵn trong Studio, không tải từ Cloud. */
  readonly trustedPublicKeys: ReadonlyMap<string, string>;
  readonly studioVersion: string;
  readonly isValidManifest: (manifest: unknown) => boolean;
  readonly isValidContent: (content: unknown) => boolean;
}

interface ManifestFile {
  readonly path: string;
  readonly role: string;
  readonly asset_id?: string;
  readonly size_bytes: number;
  readonly sha256: string;
}

interface Manifest {
  readonly package_id: string;
  readonly game_pack_id: string;
  readonly game_pack_version: string;
  readonly minimum_studio_version: string;
  readonly question_count: number;
  readonly total_size_bytes: number;
  readonly files: readonly ManifestFile[];
  readonly signature: { readonly key_id: string; readonly value: string };
}

interface PackageContent {
  readonly game_pack_id: string;
  readonly game_pack_version: string;
  readonly questions: readonly { readonly image_asset_id?: string }[];
}

const ACTIVATE: VerificationDecision = { decision: "activate" };

function reject(reason: VerificationRejectReason): VerificationDecision {
  return { decision: "reject", reason };
}

export function sha256Hex(bytes: Uint8Array): string {
  return createHash("sha256").update(bytes).digest("hex");
}

/** Bytes được ký: JCS của manifest sau khi bỏ field `signature`. */
export function manifestSigningInput(manifest: Record<string, unknown>): Uint8Array {
  const { signature: _signature, ...unsigned } = manifest;
  return new TextEncoder().encode(canonicalizeJson(unsigned));
}

export function compareSemanticVersions(left: string, right: string): number {
  const leftParts = left.split(".").map(Number);
  const rightParts = right.split(".").map(Number);
  for (let index = 0; index < 3; index += 1) {
    const difference = (leftParts[index] ?? 0) - (rightParts[index] ?? 0);
    if (difference !== 0) return Math.sign(difference);
  }
  return 0;
}

function parseJson(bytes: Uint8Array): unknown {
  try {
    return JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes));
  } catch {
    return undefined;
  }
}

function isSignatureValid(manifest: Manifest, publicKey: string): boolean {
  const key = createPublicKey({ key: { kty: "OKP", crv: "Ed25519", x: publicKey }, format: "jwk" });
  const signingInput = manifestSigningInput(manifest as unknown as Record<string, unknown>);
  return verify(null, signingInput, key, Buffer.from(manifest.signature.value, "base64url"));
}

function hasIdentityOf(manifest: Manifest, change: PublishedChange): boolean {
  return (
    manifest.package_id === change.package_id &&
    manifest.game_pack_id === change.game_pack_id &&
    manifest.game_pack_version === change.game_pack_version &&
    manifest.minimum_studio_version === change.minimum_studio_version
  );
}

/** Ràng buộc chéo mà JSON Schema không diễn đạt được. */
function isManifestConsistent(manifest: Manifest): boolean {
  const paths = new Set(manifest.files.map((file) => file.path));
  const assetIds = manifest.files.flatMap((file) => (file.asset_id === undefined ? [] : [file.asset_id]));
  const totalSize = manifest.files.reduce((sum, file) => sum + file.size_bytes, 0);
  return (
    paths.size === manifest.files.length &&
    new Set(assetIds).size === assetIds.length &&
    totalSize === manifest.total_size_bytes
  );
}

function verifyFiles(manifest: Manifest, files: ReadonlyMap<string, Uint8Array>): VerificationRejectReason | undefined {
  for (const file of manifest.files) {
    const bytes = files.get(file.path);
    if (bytes === undefined) return "file_missing";
    if (bytes.byteLength !== file.size_bytes) return "file_size_mismatch";
    if (sha256Hex(bytes) !== file.sha256) return "file_checksum_mismatch";
  }
  return undefined;
}

function isContentConsistent(manifest: Manifest, download: PackageDownload, context: VerificationContext): boolean {
  const questionsFile = manifest.files.find((file) => file.role === "questions");
  const bytes = questionsFile === undefined ? undefined : download.files.get(questionsFile.path);
  const content = bytes === undefined ? undefined : parseJson(bytes);
  if (content === undefined || !context.isValidContent(content)) return false;

  const packageContent = content as PackageContent;
  const imageAssetIds = new Set(
    manifest.files.filter((file) => file.role === "image").map((file) => file.asset_id),
  );
  return (
    packageContent.game_pack_id === manifest.game_pack_id &&
    packageContent.game_pack_version === manifest.game_pack_version &&
    packageContent.questions.length === manifest.question_count &&
    packageContent.questions.every(
      (question) => question.image_asset_id === undefined || imageAssetIds.has(question.image_asset_id),
    )
  );
}

/**
 * Thứ tự kiểm tra cố định để mọi ngôn ngữ trả cùng reason: checksum manifest → schema →
 * chữ ký → identity → Studio version → nhất quán manifest → từng file → nội dung câu hỏi.
 */
export function verifyPackage(download: PackageDownload, context: VerificationContext): VerificationDecision {
  const change = context.publishedChange;
  if (download.manifestBytes.byteLength !== change.manifest_size_bytes) return reject("manifest_size_mismatch");
  if (sha256Hex(download.manifestBytes) !== change.manifest_sha256) return reject("manifest_checksum_mismatch");

  const parsed = parseJson(download.manifestBytes);
  if (parsed === undefined || !context.isValidManifest(parsed)) return reject("manifest_invalid");
  const manifest = parsed as Manifest;

  const publicKey = context.trustedPublicKeys.get(manifest.signature.key_id);
  if (publicKey === undefined) return reject("signature_key_unknown");
  if (!isSignatureValid(manifest, publicKey)) return reject("signature_invalid");

  if (!hasIdentityOf(manifest, change)) return reject("package_identity_mismatch");
  if (compareSemanticVersions(context.studioVersion, manifest.minimum_studio_version) < 0) {
    return reject("studio_version_too_old");
  }
  if (!isManifestConsistent(manifest)) return reject("manifest_invalid");

  const fileFailure = verifyFiles(manifest, download.files);
  if (fileFailure !== undefined) return reject(fileFailure);

  if (!isContentConsistent(manifest, download, context)) return reject("content_invalid");
  return ACTIVATE;
}
