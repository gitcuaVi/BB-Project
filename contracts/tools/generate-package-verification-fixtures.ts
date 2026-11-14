/**
 * Sinh fixtures/scenarios/package-verification/*.json.
 *
 * Mỗi lần chạy tạo một cặp khóa Ed25519 tạm thời: chỉ public key được ghi vào fixture,
 * private key không bao giờ rời process. Chạy lại sẽ đổi chữ ký/public key; review diff như golden file.
 *
 *   node tools/generate-package-verification-fixtures.ts
 */
import { generateKeyPairSync, sign, type KeyObject } from "node:crypto";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { manifestSigningInput, sha256Hex } from "../tests/package-verification-rules.ts";

const OUTPUT_DIR = fileURLToPath(new URL("../fixtures/scenarios/package-verification", import.meta.url));
const SIGNING_KEY_ID = "fixture-signing-key-2026";
const STUDIO_VERSION = "1.2.0";

type Json = Record<string, unknown>;

interface PackageFile {
  readonly path: string;
  readonly bytes: Uint8Array;
}

interface ScenarioInput {
  readonly name: string;
  readonly description: string;
  readonly manifest: Json;
  readonly files: readonly PackageFile[];
  readonly expectedReason?: string;
  readonly studioVersion?: string;
  readonly trustedKeyIds?: readonly string[];
  readonly manifestText?: string;
  readonly publishedChangeOverrides?: Json;
}

const encoder = new TextEncoder();

function questionsContent(questionCount: number): Uint8Array {
  const questions = [
    {
      question_id: "question-lighter",
      question_type: "exact_word",
      topic: "Học tiếng Anh",
      prompt: "Cái bật lửa tiếng Anh là gì?",
      answer: "LIGHTER",
      display_pattern: "L_G____",
      duration_ms: 10000,
      base_score: 100,
      difficulty: "normal",
      explanation: "Lighter có nghĩa là cái bật lửa.",
      is_enabled: true,
    },
    {
      question_id: "question-chair-choice",
      question_type: "multiple_choice",
      prompt: "Cái ghế tiếng Anh là gì?",
      answer: "B",
      choices: [
        { choice_key: "A", label: "TABLE" },
        { choice_key: "B", label: "CHAIR" },
      ],
      duration_ms: 8000,
      base_score: 80,
      difficulty: "easy",
      is_enabled: true,
    },
    {
      question_id: "question-cat-image",
      question_type: "image_word",
      prompt: "Con vật trong hình tiếng Anh là gì?",
      answer: "CAT",
      display_pattern: "C__",
      image_asset_id: "asset-cat-image",
      duration_ms: 10000,
      base_score: 100,
      difficulty: "easy",
      is_enabled: true,
    },
  ].slice(0, questionCount);
  return encoder.encode(
    `${JSON.stringify({ schema_version: 1, game_pack_id: "pack-household-objects", game_pack_version: "1.4.0", questions }, null, 2)}\n`,
  );
}

const IMAGE_BYTES = Uint8Array.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x66, 0x69, 0x78, 0x74, 0x75, 0x72, 0x65]);

function baseFiles(questionCount = 3): PackageFile[] {
  return [
    { path: "questions.json", bytes: questionsContent(questionCount) },
    { path: "images/cat.png", bytes: IMAGE_BYTES },
  ];
}

function unsignedManifest(files: readonly PackageFile[], overrides: Json = {}): Json {
  const [questions, image] = files;
  if (questions === undefined || image === undefined) throw new Error("base package needs two files");
  const fileEntries = [
    { path: questions.path, role: "questions", media_type: "application/json", size_bytes: questions.bytes.byteLength, sha256: sha256Hex(questions.bytes) },
    { path: image.path, role: "image", asset_id: "asset-cat-image", media_type: "image/png", size_bytes: image.bytes.byteLength, sha256: sha256Hex(image.bytes) },
  ];
  return {
    schema_version: 1,
    package_id: "pkg-household-objects-1.4.0",
    game_pack_id: "pack-household-objects",
    game_pack_version: "1.4.0",
    title: "Đồ vật trong nhà",
    category: { category_id: "category-english", title: "Học tiếng Anh" },
    published_at: "2026-11-10T08:00:00.000Z",
    minimum_studio_version: "1.0.0",
    content_schema_version: 1,
    question_count: 3,
    total_size_bytes: fileEntries.reduce((sum, file) => sum + file.size_bytes, 0),
    files: fileEntries,
    ...overrides,
  };
}

function signManifest(manifest: Json, privateKey: KeyObject): Json {
  const signature = sign(null, manifestSigningInput(manifest), privateKey).toString("base64url");
  return {
    ...manifest,
    signature: { algorithm: "ed25519", key_id: SIGNING_KEY_ID, canonicalization: "jcs-rfc8785", value: signature },
  };
}

function publishedChange(manifestText: string, manifest: Json, overrides: Json = {}): Json {
  const manifestBytes = encoder.encode(manifestText);
  return {
    change_id: "change-0042",
    change_type: "package_published",
    game_pack_id: manifest.game_pack_id,
    package_id: manifest.package_id,
    game_pack_version: manifest.game_pack_version,
    changed_at: "2026-11-10T08:00:01.000Z",
    manifest_sha256: sha256Hex(manifestBytes),
    manifest_size_bytes: manifestBytes.byteLength,
    minimum_studio_version: manifest.minimum_studio_version,
    ...overrides,
  };
}

function writeScenario(input: ScenarioInput, publicKey: string): void {
  const servedManifestText = `${JSON.stringify(input.manifest, null, 2)}\n`;
  const scenario = {
    scenario_version: 1,
    description: input.description,
    studio_version: input.studioVersion ?? STUDIO_VERSION,
    trusted_public_keys: Object.fromEntries((input.trustedKeyIds ?? [SIGNING_KEY_ID]).map((keyId) => [keyId, publicKey])),
    published_change: publishedChange(servedManifestText, input.manifest, input.publishedChangeOverrides),
    manifest_text: input.manifestText ?? servedManifestText,
    files: input.files.map((file) => ({ path: file.path, content_base64: Buffer.from(file.bytes).toString("base64") })),
    expected_decision: input.expectedReason === undefined ? "activate" : "reject",
    ...(input.expectedReason === undefined ? {} : { expected_reason: input.expectedReason }),
  };
  writeFileSync(join(OUTPUT_DIR, `${input.name}.json`), `${JSON.stringify(scenario, null, 2)}\n`);
}

function buildScenarios(privateKey: KeyObject): ScenarioInput[] {
  const files = baseFiles();
  const manifest = signManifest(unsignedManifest(files), privateKey);
  const servedText = `${JSON.stringify(manifest, null, 2)}\n`;
  const [questions, image] = files;
  if (questions === undefined || image === undefined) throw new Error("base package needs two files");

  const tamperedImage = Uint8Array.from(IMAGE_BYTES);
  tamperedImage[tamperedImage.length - 1] = 0x00;

  const swappedAnswerFiles = [{ path: questions.path, bytes: encoder.encode(new TextDecoder().decode(questions.bytes).replace("\"B\"", "\"A\"")) }, image];
  const unsignedSwapped = unsignedManifest(swappedAnswerFiles);
  const forgedManifest = { ...unsignedSwapped, signature: manifest.signature };

  return [
    { name: "valid-package-activates", description: "Manifest khớp checksum sync, chữ ký hợp lệ, mọi file khớp: được activate.", manifest, files },
    {
      name: "tampered-file-rejected",
      description: "Asset bị sửa (cùng kích thước) sau khi publish: sai sha256 nên bị từ chối trước khi activate.",
      manifest,
      files: [questions, { path: image.path, bytes: tamperedImage }],
      expectedReason: "file_checksum_mismatch",
    },
    {
      name: "interrupted-download-rejected",
      description: "Download bị ngắt giữa chừng để lại file thiếu byte: không activate; resume bằng Range rồi xác minh lại.",
      manifest,
      files: [questions, { path: image.path, bytes: IMAGE_BYTES.slice(0, 8) }],
      expectedReason: "file_size_mismatch",
    },
    {
      name: "missing-file-rejected",
      description: "Thiếu file được manifest liệt kê: không activate package thiếu.",
      manifest,
      files: [questions],
      expectedReason: "file_missing",
    },
    {
      name: "manifest-modified-after-sync-rejected",
      description: "Byte manifest tải về khác checksum đã nhận từ sync (cùng kích thước): từ chối trước khi đọc nội dung.",
      manifest,
      files,
      manifestText: servedText.replace("Đồ vật trong nhà", "Đồ vật trong nhá"),
      expectedReason: "manifest_checksum_mismatch",
    },
    {
      name: "forged-manifest-signature-rejected",
      description: "Đáp án bị đổi và manifest được tính lại checksum nhưng giữ chữ ký cũ: chữ ký không hợp lệ.",
      manifest: forgedManifest,
      files: swappedAnswerFiles,
      expectedReason: "signature_invalid",
    },
    {
      name: "unknown-signing-key-rejected",
      description: "Manifest ký bằng key_id không có trong danh sách public key tin cậy của Studio.",
      manifest,
      files,
      trustedKeyIds: ["other-signing-key"],
      expectedReason: "signature_key_unknown",
    },
    {
      name: "studio-version-too-old-rejected",
      description: "Studio cũ hơn minimum_studio_version: không activate.",
      manifest,
      files,
      studioVersion: "0.9.5",
      expectedReason: "studio_version_too_old",
    },
    {
      name: "package-identity-mismatch-rejected",
      description: "Sync báo package khác với manifest đã ký (manifest hợp lệ nhưng sai package): từ chối.",
      manifest,
      files,
      publishedChangeOverrides: { package_id: "pkg-household-objects-1.5.0", game_pack_version: "1.5.0" },
      expectedReason: "package_identity_mismatch",
    },
    {
      name: "question-count-mismatch-rejected",
      description: "Manifest đã ký khai 3 câu hỏi nhưng file questions chỉ có 2: nội dung không nhất quán.",
      manifest: signManifest(unsignedManifest(baseFiles(2)), privateKey),
      files: baseFiles(2),
      expectedReason: "content_invalid",
    },
    {
      name: "inconsistent-total-size-rejected",
      description: "Manifest đã ký nhưng total_size_bytes không bằng tổng size_bytes của file.",
      manifest: signManifest(unsignedManifest(files, { total_size_bytes: 1 }), privateKey),
      files,
      expectedReason: "manifest_invalid",
    },
  ];
}

function main(): void {
  const { privateKey, publicKey } = generateKeyPairSync("ed25519");
  const publicJwk = publicKey.export({ format: "jwk" });
  if (typeof publicJwk.x !== "string") throw new Error("Ed25519 public key export must contain x");
  mkdirSync(OUTPUT_DIR, { recursive: true });
  for (const scenario of buildScenarios(privateKey)) {
    writeScenario(scenario, publicJwk.x);
  }
}

main();
