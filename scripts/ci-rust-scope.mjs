import { execFileSync } from "node:child_process";

const sha = /^[0-9a-f]{40}$/;
const guide = "bench/workloads/multicore/README.md";
const note = /^changelog\.d\/(?:pr-[1-9]\d*|branch-[a-z0-9]+(?:-[a-z0-9]+)*)-[1-9]\d*\.md(?![\s\S])/;
const modified = /^:100644 100644 [0-9a-f]+ [0-9a-f]+ M$/;
const added = /^:000000 100644 0+ [0-9a-f]+ A$/;
const changedTree = /^:(?:040000 040000 [0-9a-f]+ [0-9a-f]+ M|000000 040000 0+ [0-9a-f]+ A)$/;
// These package inputs are consumed by the standalone adapter builds, not the Rust jobs.
const serverRefresh = "bench/fullstack/server-refresh.md";
const fullstackGuide = "bench/fullstack/README.md";
const groups = [
  { apps: ["astro"], companion: serverRefresh },
  { apps: ["nuxt"], companion: serverRefresh },
  { apps: ["sveltekit"], companion: fullstackGuide },
  { apps: ["react-router", "tanstack-start"], companion: serverRefresh },
];
const adapters = new Map(groups.flatMap(group => group.apps.flatMap(app => ["package.json", "package-lock.json"]
  .map(file => [`bench/fullstack/apps/${app}/${file}`, group]))));

function allowedDiff(diff, lane) {
  const fields = diff.split("\0");
  if (fields.pop() !== "" || fields.length === 0 || fields.length % 2 !== 0) return false;
  const trees = new Set();
  const parents = new Set();
  let hasGuide = false;
  let group;
  let companion;
  for (let i = 0; i < fields.length; i += 2) {
    const [mode, path] = [fields[i], fields[i + 1]];
    if (changedTree.test(mode)) {
      trees.add(path);
      continue;
    }
    // A move includes a deletion. Never reuse on executable files, symlinks, gitlinks or type changes.
    if (!modified.test(mode) && !added.test(mode)) return false;
    for (let slash = path.lastIndexOf("/"); slash > 0; slash = path.lastIndexOf("/", slash - 1)) {
      parents.add(path.slice(0, slash));
    }
    if (note.test(path)) continue;
    if (lane === "prose-only") {
      if (path !== guide) return false;
      hasGuide = true;
      continue;
    }
    if (!modified.test(mode)) return false;
    const input = adapters.get(path);
    if (input) {
      if (group && group !== input) return false;
      group = input;
    } else if (!companion && (path === fullstackGuide || path === serverRefresh)) {
      companion = path;
    } else return false;
  }
  // Every changed directory must contain an audited change. A file-only diff hides empty trees.
  if (trees.size !== parents.size || [...trees].some(path => !parents.has(path))) return false;
  return lane === "prose-only" ? hasGuide : !!group && (!companion || group.companion === companion);
}

function laneOf(branch) {
  if (typeof branch !== "string") return null;
  if (branch.startsWith("codex/prose-")) return "prose-only";
  return branch.startsWith("codex/bench-input-") ? "bench-inputs-only" : null;
}

export async function canReuseRust(env, cwd, fetchRun = fetch) {
  const { GITHUB_EVENT_NAME, GITHUB_HEAD_REF, GITHUB_SHA, PR_BASE, PR_HEAD, PR_BASE_REF,
    GITHUB_API_URL, GITHUB_REPOSITORY, GITHUB_TOKEN } = env;
  const lane = laneOf(GITHUB_HEAD_REF);
  if (!lane || GITHUB_EVENT_NAME !== "pull_request" || PR_BASE_REF !== "main" || !GITHUB_TOKEN ||
      ![GITHUB_SHA, PR_BASE, PR_HEAD].every(value => typeof value === "string" && sha.test(value))) return false;

  const git = args => execFileSync("git", args, {
    cwd, env, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"],
    maxBuffer: 16 * 1024 * 1024, timeout: 10_000,
  });
  try {
    if (git(["rev-list", "--parents", "-n", "1", "HEAD"]).trim() !== `${GITHUB_SHA} ${PR_BASE} ${PR_HEAD}`) return false;
    if (!allowedDiff(git(["diff-tree", "--no-commit-id", "-r", "-t", "--raw", "--no-renames", "--ignore-submodules=none", "-z", PR_BASE, GITHUB_SHA, "--"]), lane)) return false;

    const url = new URL(`${GITHUB_API_URL}/repos/${GITHUB_REPOSITORY}/actions/workflows/ci.yml/runs`);
    url.search = new URLSearchParams({ branch: "main", event: "push", head_sha: PR_BASE, status: "success" });
    const response = await fetchRun(url, {
      headers: { Accept: "application/vnd.github+json", Authorization: `Bearer ${GITHUB_TOKEN}` },
      redirect: "error", signal: AbortSignal.timeout(10_000),
    });
    if (!response.ok) return false;
    const { workflow_runs: runs } = await response.json();
    return Array.isArray(runs) && runs.some(run => run?.event === "push" && run.head_branch === "main" &&
      run.head_sha === PR_BASE && run.status === "completed" && run.conclusion === "success");
  } catch {
    return false;
  }
}

if (import.meta.main) console.log(await canReuseRust(process.env) ? laneOf(process.env.GITHUB_HEAD_REF) : "run");
