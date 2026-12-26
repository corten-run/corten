import { execFileSync } from "node:child_process";

const sha = /^[0-9a-f]{40}$/;
const guide = "bench/workloads/multicore/README.md";
const note = /^changelog\.d\/(?:pr-[1-9]\d*|branch-[a-z0-9]+(?:-[a-z0-9]+)*)-[1-9]\d*\.md(?![\s\S])/;
const modified = /^:100644 100644 [0-9a-f]+ [0-9a-f]+ M$/;
const added = /^:000000 100644 0+ [0-9a-f]+ A$/;
const changedTree = /^:(?:040000 040000 [0-9a-f]+ [0-9a-f]+ M|000000 040000 0+ [0-9a-f]+ A)$/;
const requestCostLane = "request-cost-only";
// These collectors and fixtures run in Node, not in either Rust release test invocation.
const requestCostFiles = new Set([
  "allocations.mjs", "allocations.test.mjs", "compare.mjs", "compare.test.mjs", "count.mjs",
  "probe.mjs", "probe.test.mjs", "requests.mjs", "requests.test.mjs", "run.test.mjs", "test-answer.mjs",
].map(name => `bench/request-cost/${name}`));
const catalogLane = "catalog-scope-only";
// The Catalog selector, its shared scope module and test, and its guide. No Rust job reads them.
const catalogFiles = new Set(["scripts/catalog-scope.mjs", "scripts/benchmark-scope.mjs",
  "scripts/benchmark-scope.test.mjs", "bench/catalog/README.md"]);
const checksSteps = [
  "Run cargo fmt --all --check",
  "Run cargo run -q -p corten-cli -- fmt --check crates examples bench",
  "Run cargo clippy --workspace --all-features --all-targets -- -D warnings",
  "Clippy corten-run with default features",
  "Clippy corten-run and corten-cli for Windows and macOS",
  "Build public Rust documentation without warnings",
  "Run cargo test --workspace --all-features",
  "Run cargo test -p corten-run --no-default-features",
  "Run cargo test -p corten-run --no-default-features --features compress-rust,json,feed,types,agent,zones,log",
  "Run cargo test -p corten-run --no-default-features --features json --tests",
  "Run cargo check -p corten-run --no-default-features --features agent,feed",
  "Run npm ci",
  "Minimum supported TypeScript checks the runtime and kit scripts",
  "Stub previews, appends and refuses duplicates without rewriting handlers",
  "Pinned compiler checks the template's scripts",
  "corten new writes an app that passes corten check, and so does every kit component in it",
  "The starter with compress-rust builds without a C compiler",
  "Check the library with its minimum Tokio",
  "Verify the matching workspace crates from their package tarballs",
];
const releaseSteps = [
  "Run cargo test --locked --release --workspace --all-features --all-targets",
  "Run the full HTTP/1.1 differential gate",
  "Run the HTTP/1.1 differential gate at more seeds",
];
const exampleSteps = [
  ["smoke (chromium-examples)", "watchlist", "card-market", "seller-desk", "deck-builder"],
  ["smoke (firefox-feeds)", "watchlist", "auction-room", "listings-feed", "Listings Feed resource fixtures"],
  ["smoke (webkit-gallery)", "watchlist", "watchlist under corten dev", "ui-gallery", "corten-site"],
].map(steps => [...steps, "The group accounted for each of its parts"]);
// These package inputs are consumed by the standalone adapter builds, not the Rust jobs.
const serverRefresh = "bench/fullstack/server-refresh.md";
const fullstackGuide = "bench/fullstack/README.md";
const npmInputs = ["package.json", "package-lock.json"];
const groups = [
  { apps: ["astro"], inputs: npmInputs, companions: [serverRefresh] },
  { apps: ["nuxt"], inputs: npmInputs, companions: [serverRefresh] },
  { apps: ["sveltekit"], inputs: npmInputs, companions: [fullstackGuide] },
  { apps: ["react-router", "tanstack-start"], inputs: npmInputs, companions: [serverRefresh] },
  { apps: ["fastapi"], inputs: ["requirements.txt"],
    companions: [serverRefresh, "bench/fullstack/apps/fastapi/README.md"] },
  { apps: ["django"], inputs: ["requirements.txt", "requirements-matched.txt"],
    companions: [serverRefresh, "bench/fullstack/apps/django/production.md"] },
  { apps: ["gin"], inputs: ["go.mod", "go.sum"], companions: [serverRefresh] },
];
const adapters = new Map(groups.flatMap(group => group.apps.flatMap(app => group.inputs
  .map(file => [`bench/fullstack/apps/${app}/${file}`, group]))));
const companionPaths = new Set(groups.flatMap(group => group.companions));

function allowedDiff(diff, lane, ginOnly) {
  const fields = diff.split("\0");
  if (fields.pop() !== "" || fields.length === 0 || fields.length % 2 !== 0) return false;
  const trees = new Set();
  const parents = new Set();
  let hasInput = false;
  let group;
  const companions = [];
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
      hasInput = true;
      continue;
    }
    if (!modified.test(mode)) return false;
    if (lane === requestCostLane || lane === catalogLane) {
      if (!(lane === catalogLane ? catalogFiles : requestCostFiles).has(path)) return false;
      hasInput = true;
      continue;
    }
    const input = adapters.get(path);
    if (input) {
      if (group && group !== input) return false;
      group = input;
    } else if (companionPaths.has(path)) {
      companions.push(path);
    } else return false;
  }
  // Every changed directory must contain an audited change. A file-only diff hides empty trees.
  if (trees.size !== parents.size || [...trees].some(path => !parents.has(path))) return false;
  return lane === "bench-inputs-only" ? !!group && (!ginOnly || group === adapters.get("bench/fullstack/apps/gin/go.mod")) &&
    companions.every(path => group.companions.includes(path)) : hasInput;
}

function laneOf(branch) {
  if (typeof branch !== "string") return null;
  if (branch.startsWith("codex/prose-")) return "prose-only";
  if (branch.startsWith("codex/request-cost-")) return requestCostLane;
  if (branch.startsWith("codex/catalog-scope-")) return catalogLane;
  return branch.startsWith("codex/bench-input-") ? "bench-inputs-only" : null;
}

const passed = record => record?.status === "completed" && record.conclusion === "success";
const positiveInteger = x => Number.isSafeInteger(x) && x > 0;

async function ranJobs(api, base, run, read, expected) {
  if (!positiveInteger(run.id) || !positiveInteger(run.run_attempt)) return false;
  const url = new URL(`${api}/actions/runs/${run.id}/attempts/${run.run_attempt}/jobs`);
  url.searchParams.set("per_page", "100");
  const response = await read(url);
  if (!response.ok) return false;
  const { jobs, total_count } = await response.json();
  if (!Array.isArray(jobs) || jobs.length !== total_count) return false;
  return expected.every(([jobName, ...stepNames]) => {
    const matches = jobs.filter(job => job?.name === jobName);
    if (matches.length !== 1) return false;
    const [job] = matches;
    if (!passed(job) || job.run_id !== run.id || job.run_attempt !== run.run_attempt || job.head_sha !== base ||
        !Array.isArray(job.steps)) return false;
    return stepNames.every(name => {
      const steps = job.steps.filter(step => step?.name === name);
      return steps.length === 1 && passed(steps[0]);
    });
  });
}

async function canReuse(env, cwd, fetchRun, ginOnly) {
  const { GITHUB_EVENT_NAME, GITHUB_HEAD_REF, GITHUB_SHA, PR_BASE, PR_HEAD, PR_BASE_REF,
    GITHUB_API_URL, GITHUB_REPOSITORY, GITHUB_TOKEN } = env;
  const lane = laneOf(GITHUB_HEAD_REF);
  if (!lane || (ginOnly && lane !== "bench-inputs-only") ||
      GITHUB_EVENT_NAME !== "pull_request" || PR_BASE_REF !== "main" || !GITHUB_TOKEN ||
      ![GITHUB_SHA, PR_BASE, PR_HEAD].every(value => typeof value === "string" && sha.test(value))) return false;

  const git = args => execFileSync("git", args, {
    cwd, env, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"],
    maxBuffer: 16 * 1024 * 1024, timeout: 10_000,
  });
  try {
    if (git(["rev-list", "--parents", "-n", "1", "HEAD"]).trim() !== `${GITHUB_SHA} ${PR_BASE} ${PR_HEAD}`) return false;
    if (!allowedDiff(git(["diff-tree", "--no-commit-id", "-r", "-t", "--raw", "--no-renames", "--ignore-submodules=none", "-z", PR_BASE, GITHUB_SHA, "--"]), lane, ginOnly)) return false;

    const api = `${GITHUB_API_URL}/repos/${GITHUB_REPOSITORY}`;
    const url = new URL(`${api}/actions/workflows/ci.yml/runs`);
    url.search = new URLSearchParams({ branch: "main", event: "push", head_sha: PR_BASE, status: "success" });
    const read = url => fetchRun(url, {
      headers: { Accept: "application/vnd.github+json", Authorization: `Bearer ${GITHUB_TOKEN}` },
      redirect: "error", signal: AbortSignal.timeout(10_000),
    });
    const response = await read(url);
    if (!response.ok) return false;
    const { workflow_runs: runs } = await response.json();
    const run = Array.isArray(runs) && runs.find(run => run?.event === "push" && run.head_branch === "main" &&
      run.head_sha === PR_BASE && passed(run));
    if (!run) return false;
    if (ginOnly) return await ranJobs(api, PR_BASE, run, read, exampleSteps);
    if (lane === catalogLane) {
      return await ranJobs(api, PR_BASE, run, read, [["rust-checks", ...checksSteps], ["rust-release", ...releaseSteps]]);
    }
    return lane !== requestCostLane || await ranJobs(api, PR_BASE, run, read, [["rust-release", ...releaseSteps]]);
  } catch {
    return false;
  }
}

// The steps each Rust job's base attempt must have passed, for the test that holds them to the workflow.
export const reusedSteps = { "rust-checks": checksSteps, "rust-release": releaseSteps };
export const catalogReuseFiles = [...catalogFiles];

export function canReuseRust(env, cwd, fetchRun = fetch) {
  return canReuse(env, cwd, fetchRun, false);
}

export function canReuseGinExamples(env, cwd, fetchRun = fetch) {
  return canReuse(env, cwd, fetchRun, true);
}

if (import.meta.main) console.log(await canReuseRust(process.env) ? laneOf(process.env.GITHUB_HEAD_REF) : "run");
