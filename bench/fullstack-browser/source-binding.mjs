import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";
import { groupNames, runnerFor } from "../workloads/registry.mjs";
import { deploymentSha256 } from "../workloads/deployments.mjs";
import { sourceRoots as clientSourceRoots } from "../client-heavy/contract.mjs";

const root = fileURLToPath(new URL("../../", import.meta.url));
const git = (args, input) => execFileSync("git", args, { cwd: root, input, windowsHide: true,
  env: { ...process.env, GIT_NO_REPLACE_OBJECTS: "1", GIT_NO_LAZY_FETCH: "1", GIT_TERMINAL_PROMPT: "0" },
  maxBuffer: 64 * 1024 * 1024, stdio: ["pipe", "pipe", "pipe"] });
const loadedCommit = git(["rev-parse", "HEAD"]).toString().trim();
const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const freeze = (value) => {
  if (value && typeof value === "object") { Object.values(value).forEach(freeze); Object.freeze(value); }
  return value;
};
export const sourceRoots = Object.freeze([...new Set(["Cargo.toml", "Cargo.lock", "package.json", "package-lock.json", ".dockerignore", ".gitignore",
  "rust-toolchain.toml", "rust-toolchain", "README.md", "CONTRIBUTING.md", "AGENTS.md", "docs", "bench", "crates", "scripts", "examples/card-market", ...clientSourceRoots])]);
// Native client v2 snapshots every tracked input under its exported roots,
// including historical browser/results files. Those bytes are inputs, not the
// current untracked output. Keep the ordinary result exclusion elsewhere.
const isSource = (path) => clientSourceRoots.some((root) => path === root || path.startsWith(`${root}/`))
  || !path.split("/").some((part) => ["results", "evidence", "work", "node_modules", "target"].includes(part));
/** Hash committed Git bytes, not platform-dependent CRLF checkouts. No network or writes. */
export function captureSources(commit) {
  const selectors = ["BENCH_APPS", "BENCH_TIER", "BENCH_EDGE", "PROFILE"].filter((key) => process.env[key]);
  assert.equal(selectors.length, 0, `unset legacy selection/profile overrides before binding: ${selectors.join(", ")}`);
  assert.match(commit ?? "", /^[a-f0-9]{40}$/, "full measured commit required");
  assert.equal(git(["rev-parse", "HEAD"]).toString().trim(), commit, "measured commit must be current HEAD");
  assert.equal(commit, loadedCommit, "HEAD changed since module load; reload the contract module");
  const status = git(["status", "--porcelain=v1", "-z", "--untracked-files=all"]).toString();
  assert.equal(status, "", "binding requires a clean committed checkout, including untracked files");
  const entries = git(["ls-tree", "-r", "-z", commit, "--", ...sourceRoots]).toString().split("\0").filter(Boolean)
    .map((row) => {
      const [meta, path] = row.split("\t");
      const [mode, type, blob] = meta.split(" ");
      assert.ok(path && !/[\r\n\\:]/.test(path), "unsafe source path");
      return { mode, type, blob, path };
    }).filter(({ path }) => isSource(path));
  for (const entry of entries) assert.ok(["100644", "100755"].includes(entry.mode) && entry.type === "blob", "source links/submodules are not supported");
  const paths = entries.map((e) => e.path);
  assert.ok(paths.includes("bench/fullstack-browser/source-binding.mjs"), "source binding must itself be committed");
  for (const group of groupNames) assert.ok(paths.includes(runnerFor(group).entry), `missing native runner ${group}`);
  const bytes = git(["cat-file", "--batch"], entries.map((e) => `${e.blob}\n`).join(""));
  let offset = 0;
  const files = entries.map((entry) => {
    const end = bytes.indexOf(10, offset);
    assert.ok(end >= offset, "missing source object header");
    const [blob, type, sizeText] = bytes.subarray(offset, end).toString().split(" ");
    const size = Number(sizeText);
    assert.ok(blob === entry.blob && type === "blob" && Number.isSafeInteger(size) && size >= 0, "source object differs");
    offset = end + 1;
    const body = bytes.subarray(offset, offset + size);
    assert.ok(body.length === size && bytes[offset + size] === 10, "truncated source object");
    offset += size + 1;
    return { path: entry.path, mode: entry.mode, sha256: sha256(body) };
  });
  assert.equal(offset, bytes.length, "extra source bytes");
  assert.equal(git(["rev-parse", "HEAD"]).toString().trim(), commit, "HEAD changed while hashing sources");
  assert.equal(git(["status", "--porcelain=v1", "-z", "--untracked-files=all"]).toString(), "", "checkout changed while hashing sources");
  return freeze({ commit, files, sha256: deploymentSha256(files), byteConvention: "committed Git blob bytes (before checkout conversion)" });
}
