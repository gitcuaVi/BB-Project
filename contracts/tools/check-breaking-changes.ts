/**
 * CI gate: schema đã phát hành (contracts/compat/released-schemas.json) không được đổi theo cách
 * breaking so với git ref gốc. Muốn đổi breaking thì tạo file `<name>.v<major+1>.schema.json`.
 *
 *   node tools/check-breaking-changes.ts --base <git-ref>
 *
 * Không có `--base` thì dùng biến môi trường CONTRACT_BASE_REF, rồi `HEAD~1`.
 */
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { findBreakingChanges, type BreakingChange } from "./schema-compatibility.ts";

const CONTRACTS_ROOT = fileURLToPath(new URL("..", import.meta.url));
const RELEASED_LIST = "compat/released-schemas.json";
/** Commit toàn số 0 GitHub gửi khi push branch mới: không có bản gốc để so. */
const NULL_SHA = /^0+$/;

interface ReleasedList {
  readonly released: readonly string[];
}

function parseBaseRef(argv: readonly string[]): string {
  const flagIndex = argv.indexOf("--base");
  const fromFlag = flagIndex >= 0 ? argv[flagIndex + 1] : undefined;
  return fromFlag ?? process.env.CONTRACT_BASE_REF ?? "HEAD~1";
}

/** Nội dung file ở `ref`, `undefined` nếu file chưa tồn tại ở ref đó. */
function readAtRef(ref: string, contractsRelativePath: string): string | undefined {
  try {
    return execFileSync("git", ["show", `${ref}:contracts/${contractsRelativePath}`], {
      cwd: CONTRACTS_ROOT,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    });
  } catch (cause) {
    const stderr = String((cause as { stderr?: unknown }).stderr ?? "");
    if (/does not exist|exists on disk, but not in/.test(stderr)) return undefined;
    throw new Error(`git show ${ref}:contracts/${contractsRelativePath} failed: ${stderr.trim()}`, { cause });
  }
}

function readReleased(text: string, origin: string): readonly string[] {
  const parsed = JSON.parse(text) as Partial<ReleasedList>;
  if (!Array.isArray(parsed.released) || !parsed.released.every((item) => typeof item === "string")) {
    throw new Error(`${origin}: "released" must be an array of schema paths`);
  }
  return parsed.released;
}

export function checkAgainst(baseRef: string): string[] {
  const problems: string[] = [];
  const released = readReleased(readFileSync(join(CONTRACTS_ROOT, RELEASED_LIST), "utf8"), RELEASED_LIST);

  const baseListText = readAtRef(baseRef, RELEASED_LIST);
  if (baseListText !== undefined) {
    for (const schemaPath of readReleased(baseListText, `${baseRef}:${RELEASED_LIST}`)) {
      if (!released.includes(schemaPath)) problems.push(`${schemaPath}: removed from released list (cannot un-release)`);
    }
  }

  for (const schemaPath of released) {
    const currentPath = join(CONTRACTS_ROOT, "json-schema", schemaPath);
    if (!existsSync(currentPath)) {
      problems.push(`${schemaPath}: released schema file was deleted`);
      continue;
    }
    const baseText = readAtRef(baseRef, `json-schema/${schemaPath}`);
    if (baseText === undefined) continue; // Phát hành lần đầu trong thay đổi này.
    const changes: BreakingChange[] = findBreakingChanges(JSON.parse(baseText), JSON.parse(readFileSync(currentPath, "utf8")));
    for (const change of changes) problems.push(`${schemaPath} ${change.path}: ${change.reason}`);
  }
  return problems;
}

function main(): void {
  const baseRef = parseBaseRef(process.argv.slice(2));
  if (NULL_SHA.test(baseRef)) {
    process.stdout.write(`No base commit (${baseRef}); skipping breaking-change check.\n`);
    return;
  }
  const problems = checkAgainst(baseRef);
  if (problems.length > 0) {
    process.stderr.write(
      `Breaking changes in released contracts vs ${baseRef}. Add a new major version file instead:\n  ${problems.join("\n  ")}\n`,
    );
    process.exitCode = 1;
    return;
  }
  process.stdout.write(`No breaking changes in released contracts vs ${baseRef}.\n`);
}

if (process.argv[1] !== undefined && fileURLToPath(import.meta.url) === process.argv[1]) {
  main();
}
