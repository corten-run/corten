import { execFileSync } from "node:child_process";

const sha = /^[0-9a-f]{40}$/;
const guide = "bench/workloads/multicore/README.md";
const note = /^changelog\.d\/(?:pr-[1-9]\d*|branch-[a-z0-9]+(?:-[a-z0-9]+)*)-[1-9]\d*\.md(?![\s\S])/;

function proseDiff(diff) {
  const fields = diff.split("\0");
  if (fields.pop() !== "" || fields.length === 0 || fields.length % 2 !== 0) return false;
  let hasGuide = false;
  for (let i = 0; i < fields.length; i += 2) {
    const [mode, path] = [fields[i], fields[i + 1]];
    // Both names of a move show up as separate records. No deletions, executable files,
    // symlinks, gitlinks, or type changes can qualify through a Markdown-looking name.
    if (!/^:(?:100644 100644 [0-9a-f]+ [0-9a-f]+ M|000000 100644 0+ [0-9a-f]+ A)$/.test(mode)) return false;
    if (path === guide) hasGuide = true;
    else if (!note.test(path)) return false;
  }
  return hasGuide;
}

export async function canReuseRust(env, cwd, fetchRun = fetch) {
  const { GITHUB_EVENT_NAME, GITHUB_SHA, PR_BASE, PR_HEAD, PR_BASE_REF,
    GITHUB_API_URL, GITHUB_REPOSITORY, GITHUB_TOKEN } = env;
  if (GITHUB_EVENT_NAME !== "pull_request" || PR_BASE_REF !== "main" || !GITHUB_TOKEN ||
      ![GITHUB_SHA, PR_BASE, PR_HEAD].every(value => typeof value === "string" && sha.test(value))) return false;

  const git = args => execFileSync("git", args, {
    cwd, env, encoding: "utf8", stdio: ["ignore", "pipe", "ignore"],
    maxBuffer: 16 * 1024 * 1024, timeout: 10_000,
  });
  try {
    if (git(["rev-list", "--parents", "-n", "1", "HEAD"]).trim() !== `${GITHUB_SHA} ${PR_BASE} ${PR_HEAD}`) return false;
    if (!proseDiff(git(["diff", "--raw", "--no-renames", "--ignore-submodules=none", "-z", PR_BASE, GITHUB_SHA, "--"]))) return false;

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

if (import.meta.main) console.log(await canReuseRust(process.env) ? "prose-only" : "run");
