// Checks that every shipped crate root forbids `unsafe` (docs/design.md#rule-no-unsafe). Cargo
// says what the workspace is (`cargo metadata --no-deps`): its members, and each target's kind and
// root file. Every library, proc-macro, binary and build-script root of a member under `crates/`
// has `#![forbid(unsafe_code)]` on a line of its own, which no `allow` in the crate, its manifest
// or `-A` can override. What it does not understand is a failure, never a skip: a target of a kind
// it does not know, no member under `crates/`, or no cargo. The workspace `deny` and the members'
// `[lints] workspace = true` are a convention it does not check. Its tests read recorded metadata
// (`no-unsafe.metadata.json`), and fail when it no longer matches the live workspace; the failure
// says how to write it again (`node scripts/checks/no-unsafe.mjs --record`). Run by npm run check (in CI,
// the smoke job's benchmark-checks group).
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";

/** The kinds of target whose root file is a crate root of shipped code. */
const ROOT_KINDS = new Set(["lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro", "bin", "custom-build"]);
/** The kinds of target that are not shipped code: any kind in neither set fails. */
const OTHER_KINDS = new Set(["test", "example", "bench"]);

/** The command that writes the recorded metadata the tests read again from the live workspace. */
export const RECORD = "node scripts/checks/no-unsafe.mjs --record";

/** Whether `text` has `#![forbid(unsafe_code)]` on a line of its own. @param {string} text */
const forbids = (text) => /^#!\[forbid\(([^)]*,\s*)?unsafe_code\s*(,[^)]*)?\)\]\s*$/m.test(text);

/**
 * @typedef {{ kind: string[], name: string, src_path: string }} Target
 * @typedef {{ id: string, name: string, manifest_path: string, targets: Target[] }} Package
 * @typedef {{ workspace_root: string, workspace_members: string[], packages: Package[] }} Metadata
 */

/**
 * What breaks the rule in the workspace `metadata` describes, reading each file by its path from
 * the workspace's root with `read` (null when it is missing), and how many members and crate
 * roots it checked.
 * @param {Metadata} metadata @param {(path: string) => string | null} read
 * @returns {{ problems: string[], members: number, roots: number }}
 */
export function check(metadata, read) {
  const found = [];
  let roots = 0;
  /** A path Cargo gives, from the workspace's root, with `/`. @param {string} path */
  const local = (path) => relative(metadata.workspace_root, path).split(sep).join("/").replaceAll("\\", "/");
  const ids = new Set(metadata.workspace_members);
  const members = metadata.packages.filter(({ id }) => ids.has(id));
  if (members.length !== ids.size) found.push("cargo metadata: a workspace member has no package");
  for (const { name, manifest_path, targets } of members) {
    for (const target of targets) {
      const unknown = target.kind.filter((k) => !ROOT_KINDS.has(k) && !OTHER_KINDS.has(k));
      if (unknown.length) found.push(`${local(manifest_path)}: ${name}'s target ${target.name} is of a kind this check does not know (${unknown.join(", ")})`);
    }
  }
  const shipped = members.filter(({ manifest_path }) => local(manifest_path).startsWith("crates/"));
  if (shipped.length === 0) found.push("cargo metadata: no member under crates/, so no shipped crate is checked");
  for (const { name, manifest_path, targets } of shipped) {
    const own = targets.filter(({ kind }) => kind.some((k) => ROOT_KINDS.has(k)));
    if (own.length === 0) found.push(`${local(manifest_path)}: ${name} has no library, binary or build-script target`);
    for (const target of own) {
      const path = local(target.src_path);
      const text = read(path);
      roots++;
      if (text === null) found.push(`${path}: the root of ${name}'s ${target.kind.join("+")} target ${target.name} is missing`);
      else if (!forbids(text)) found.push(`${path}: no #![forbid(unsafe_code)] at the root of ${name}'s ${target.kind.join("+")} target ${target.name}`);
    }
  }
  return { problems: found, members: members.length, roots };
}

/**
 * `cargo metadata --format-version 1 --no-deps` of the workspace at `root`, or why there is none
 * (cargo missing or failing).
 * @param {string} root @returns {{ metadata: Metadata | null, failure: string | null }}
 */
export function metadataOf(root) {
  const run = spawnSync("cargo", ["metadata", "--format-version", "1", "--no-deps"], { cwd: root, encoding: "utf8", maxBuffer: 64 << 20 });
  if (run.error) {
    const missing = /** @type {NodeJS.ErrnoException} */ (run.error).code === "ENOENT";
    return { metadata: null, failure: missing ? "cargo is not installed; this check reads the workspace with cargo metadata, so it cannot pass without it" : `cargo metadata could not run: ${run.error.message}` };
  }
  if (run.status !== 0) return { metadata: null, failure: `cargo metadata failed: ${run.stderr.trim()}` };
  return { metadata: /** @type {Metadata} */ (JSON.parse(run.stdout)), failure: null };
}

/**
 * `metadata` as the tests keep it: its root written `/repo`, each member's name, manifest and
 * targets other than tests, paths with `/`. @param {Metadata} metadata @returns {Metadata}
 */
export function recorded(metadata) {
  const root = metadata.workspace_root;
  const at = (/** @type {string} */ path) => `/repo/${relative(root, path).split(sep).join("/").replaceAll("\\", "/")}`;
  const id = (/** @type {string} */ id) => id.replace(/^path\+file:\/\/[^#]*?\/(crates|examples)\//, "path+file:///repo/$1/");
  return {
    workspace_root: "/repo",
    workspace_members: metadata.workspace_members.map(id),
    packages: metadata.packages
      .filter((p) => metadata.workspace_members.includes(p.id))
      .map((p) => ({
        id: id(p.id),
        name: p.name,
        manifest_path: at(p.manifest_path),
        targets: p.targets.filter(({ kind }) => !kind.includes("test")).map((t) => ({ kind: t.kind, name: t.name, src_path: at(t.src_path) })),
      })),
  };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const root = fileURLToPath(new URL("../..", import.meta.url));
  const { metadata, failure } = metadataOf(root);
  if (metadata === null) {
    console.error(`no-unsafe: ${failure}`);
    process.exit(1);
  }
  if (process.argv[2] === "--record") {
    writeFileSync(join(root, "scripts/checks/no-unsafe.metadata.json"), `${JSON.stringify(recorded(metadata), null, 2)}\n`);
    console.log("no-unsafe: wrote scripts/checks/no-unsafe.metadata.json");
    process.exit(0);
  }
  const { problems, members, roots } = check(metadata, (path) => (existsSync(join(root, path)) ? readFileSync(join(root, path), "utf8") : null));
  if (problems.length) {
    console.error(problems.join("\n"));
    process.exit(1);
  }
  console.log(`no-unsafe: ${members} members, and the ${roots} library, proc-macro, binary and build-script roots under crates/ forbid unsafe_code`);
}
