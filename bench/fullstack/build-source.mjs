import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fixtureGitEnv } from "../../scripts/fixture-git.mjs";

// The build worker, diagnostics and their relative imports.
export const buildWorkerFiles = ["scripts/fixture-git.mjs", ...[
  "build-worker", "build-source", "build-custody", "builds", "apps", "conformance",
  "inventory", "edge", "round", "count-perf", "count-progress",
  "docker-rebuild", "docker-rebuild-builder", "rust-analyzer", "build-diagnostic",
].map((module) => `bench/fullstack/${module}.mjs`)];

function git(/** @type {string} */ checkout, /** @type {string[]} */ args, { timeout = 15_000, env = fixtureGitEnv() } = {}) {
  const r = spawnSync("git", args, { cwd: checkout, env, encoding: "utf8", timeout });
  if (r.status !== 0) throw new Error("Could not read the build checkout");
  return r.stdout.trim();
}

export function readUploadStamp(/** @type {string} */ here) {
  const stamp = join(here, ".build-source");
  if (!existsSync(stamp)) return null;
  const digest = readFileSync(stamp, "utf8").trim();
  if (!/^[a-f0-9]{64}$/.test(digest)) throw new Error("Invalid build source upload stamp");
  return digest;
}

export function readBuildSource(/** @type {string} */ checkout, /** @type {string} */ here) {
  // The older standalone droplet launcher unpacks a working-tree archive without .git.
  if (!existsSync(join(checkout, ".git"))) return { commit: null, uploadSha256: readUploadStamp(here) };
  const commit = git(checkout, ["rev-parse", "--verify", "HEAD"]);
  if (!/^[a-f0-9]{40}$/.test(commit)) throw new Error("Could not identify the build checkout commit");
  if (git(checkout, ["status", "--porcelain", "--untracked-files=no"])) throw new Error("Build from a checkout without tracked changes");
  return { commit, uploadSha256: null };
}

export function archiveBuildTree(/** @type {string} */ checkout, /** @type {string} */ scratch,
  /** @type {string} */ commit, /** @type {string[]} */ paths) {
  const root = join(scratch, "source"), archive = join(scratch, "source.tar");
  mkdirSync(root);
  // Even without --worktree-attributes, archive reads the Git directory's info/attributes.
  // Give it a new repository with only the original object directory available to read.
  const archiveGit = join(scratch, "git"), empty = join(scratch, "empty");
  writeFileSync(empty, "");
  const archiveBase = Object.fromEntries(Object.entries(process.env).filter(([key]) => key.toUpperCase() !== "GIT_ATTR_SOURCE"));
  const env = fixtureGitEnv({ GIT_CONFIG_NOSYSTEM: "1", GIT_CONFIG_GLOBAL: empty,
    GIT_ATTR_NOSYSTEM: "1", GIT_NO_REPLACE_OBJECTS: "1" }, archiveBase);
  git(checkout, ["init", "--bare", "--object-format=sha1", "--template=", archiveGit], { env });
  const objects = git(checkout, ["rev-parse", "--path-format=absolute", "--git-path", "objects"]);
  const archiveEnv = { ...env, GIT_OBJECT_DIRECTORY: objects };
  git(checkout, [`--git-dir=${archiveGit}`, "-c", `core.attributesFile=${empty}`, "archive", "--format=tar",
    `--output=${archive}`, commit, "--", ...(paths.includes(".") ? [] : paths)], { timeout: 120_000, env: archiveEnv });
  const tarEnv = Object.fromEntries(Object.entries(process.env).filter(([key]) => key.toUpperCase() !== "TAR_OPTIONS"));
  const r = spawnSync("tar", ["-xf", archive, "-C", root], { env: tarEnv, encoding: "utf8", timeout: 120_000 });
  if (r.status !== 0) throw new Error("Could not extract the committed build contexts");
  rmSync(archive);
  return root;
}
