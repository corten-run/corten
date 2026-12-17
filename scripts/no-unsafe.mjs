// Checks that Corten's code keeps out `unsafe` (docs/design.md#rule-no-unsafe). Cargo says what
// the workspace is (`cargo metadata --no-deps`): its members, and each target's root file. Every
// member's manifest takes the workspace lints, and the workspace's denies `unsafe_code`; Cargo
// does not report lints, so those two are read from the manifests, strictly: one form passes and
// any other fails. Every library, proc-macro, binary and build-script root of a member under
// `crates/` has `#![forbid(unsafe_code)]` on a line of its own, which nothing in it can override.
// What it does not understand is a failure, never a skip: a target of a kind it does not know, or
// a warning from Cargo about lints or a manifest key it did not use. Run by npm run check (in CI,
// the smoke job's benchmark-checks group); it fails where cargo is missing.
import { spawnSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";

/** The kinds of target whose root file is a crate root of shipped code. */
const ROOT_KINDS = new Set(["lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro", "bin", "custom-build"]);
/** The kinds of target that are not shipped code: any kind in neither set fails. */
const OTHER_KINDS = new Set(["test", "example", "bench"]);

/**
 * A manifest's lines that say something: not blank and not a whole-line comment, trimmed, or
 * null when it has a multi-line string, in which a line that looks like a header may not be one.
 * @param {string} text @returns {string[] | null}
 */
function meaningful(text) {
  if (text.includes('"""') || text.includes("'''")) return null;
  return text.split(/\r?\n/).map((line) => line.trim()).filter((line) => line !== "" && !line.startsWith("#"));
}

/**
 * Whether `text` sets `key = value` in table `header` in the one form this check reads: the bare
 * header on a line of its own, the setting on the next line that says something, and no other
 * line that names `word`. @param {string} text @param {string} header @param {string} setting @param {RegExp} word
 */
function strictly(text, header, setting, word) {
  const lines = meaningful(text);
  if (lines === null) return false;
  const named = lines.flatMap((line, at) => (word.test(line) ? [at] : []));
  const at = lines.indexOf(header);
  return at >= 0 && lines[at + 1] === setting && named.every((i) => i === at || i === at + 1);
}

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
  const workspace = read("Cargo.toml");
  if (workspace === null || !strictly(workspace, "[workspace.lints.rust]", 'unsafe_code = "deny"', /workspace\.lints|unsafe[-_]code/i)) {
    found.push('Cargo.toml: not [workspace.lints.rust] then unsafe_code = "deny" on the next line, the one form this check reads');
  }
  const ids = new Set(metadata.workspace_members);
  const members = metadata.packages.filter(({ id }) => ids.has(id));
  if (members.length !== ids.size) found.push("cargo metadata: a workspace member has no package");
  const shipped = members.filter(({ manifest_path }) => local(manifest_path).startsWith("crates/"));
  if (shipped.length === 0) found.push("cargo metadata: no member under crates/, so no shipped crate is checked");
  for (const { name, manifest_path, targets } of members) {
    const manifest = local(manifest_path);
    for (const target of targets) {
      const unknown = target.kind.filter((k) => !ROOT_KINDS.has(k) && !OTHER_KINDS.has(k));
      if (unknown.length) found.push(`${manifest}: ${name}'s target ${target.name} is of a kind this check does not know (${unknown.join(", ")})`);
    }
    const text = read(manifest);
    if (text === null || !strictly(text, "[lints]", "workspace = true", /lints/)) {
      found.push(`${manifest}: not [lints] then workspace = true on the next line, the one form this check reads, so ${name} may not take the workspace's unsafe_code lint`);
    }
  }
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
 * `cargo metadata --format-version 1 --no-deps` of the workspace at `root`: what it printed, or
 * why it cannot be used (cargo missing or failing, or warning about lints or an unused manifest
 * key), and the other warnings it printed.
 * @param {string} root @returns {{ metadata: Metadata | null, failure: string | null, warnings: string[] }}
 */
export function metadataOf(root) {
  const run = spawnSync("cargo", ["metadata", "--format-version", "1", "--no-deps"], { cwd: root, encoding: "utf8", maxBuffer: 64 << 20 });
  if (/** @type {NodeJS.ErrnoException | undefined} */ (run.error)?.code === "ENOENT") {
    return { metadata: null, failure: "cargo is not installed; this check reads the workspace with cargo metadata, so it cannot pass without it", warnings: [] };
  }
  const warnings = run.stderr.split("\n").filter((line) => /^warning:/.test(line));
  if (run.error || run.status !== 0) return { metadata: null, failure: `cargo metadata failed: ${run.error ?? run.stderr.trim()}`, warnings };
  const bad = warnings.filter((line) => /lint|unused manifest key|unused key/i.test(line));
  if (bad.length) return { metadata: null, failure: `cargo metadata warned about lints or a manifest key it did not use:\n${bad.join("\n")}`, warnings };
  return { metadata: /** @type {Metadata} */ (JSON.parse(run.stdout)), failure: null, warnings };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const root = fileURLToPath(new URL("..", import.meta.url));
  const { metadata, failure, warnings } = metadataOf(root);
  for (const warning of warnings) console.error(`no-unsafe: cargo metadata: ${warning}`);
  if (metadata === null) {
    console.error(`no-unsafe: ${failure}`);
    process.exit(1);
  }
  const { problems, members, roots } = check(metadata, (path) => (existsSync(join(root, path)) ? readFileSync(join(root, path), "utf8") : null));
  if (problems.length) {
    console.error(problems.join("\n"));
    process.exit(1);
  }
  console.log(`no-unsafe: the workspace denies unsafe_code, ${members} members take its lints, ${roots} crate roots under crates/ forbid it`);
}