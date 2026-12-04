import { execFileSync } from "node:child_process";
import { appendFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const workflow = ".github/workflows/benchmark-evidence.yml";
const artifactCount = 20;
const fallbackCount = 4;
const sha256 = /^[0-9a-f]{64}$/;
const fullSha = /^[0-9a-f]{40}$/;
const positiveInteger = value => Number.isSafeInteger(value) && value > 0;

function trustedRun(run, repositoryId) {
  return run?.path === workflow && run.event === "push" && run.head_branch === "main" &&
    run.status === "completed" && run.conclusion === "success" &&
    run.repository?.id === repositoryId && run.head_repository?.id === repositoryId &&
    positiveInteger(run.id) && positiveInteger(run.run_attempt) &&
    typeof run.head_sha === "string" && fullSha.test(run.head_sha);
}

function artifactOrigin(artifact, name, repositoryId) {
  const origin = artifact?.workflow_run;
  if (artifact?.name !== name || artifact.expired !== false ||
      !positiveInteger(artifact.id) || !positiveInteger(artifact.size_in_bytes) ||
      typeof artifact.digest !== "string" || !artifact.digest.startsWith("sha256:") ||
      !sha256.test(artifact.digest.slice(7)) || !positiveInteger(origin?.id) ||
      origin.head_branch !== "main" || origin.repository_id !== repositoryId ||
      origin.head_repository_id !== repositoryId || typeof origin.head_sha !== "string" ||
      !fullSha.test(origin.head_sha)) return null;
  return origin;
}

export async function selectApparatusTools(get, repository, repositoryId, key) {
  if (typeof repository !== "string" || !/^[a-z\d_.-]+\/[a-z\d_.-]+$/i.test(repository) ||
      !positiveInteger(repositoryId) || typeof key !== "string" || !sha256.test(key)) return null;
  const api = `repos/${repository}/actions`;
  const nameFor = attempt => `evidence-git-v1-${key}-${attempt}`;
  // Look for actual first-attempt exports, not just runs that happened to finish successfully.
  // A successful run that skipped tooling must not push a retained install out of the window.
  const { artifacts: first } = await get(`${api}/artifacts`, { name: nameFor(1), per_page: String(artifactCount) });
  if (!Array.isArray(first)) return null;
  for (const artifact of first.slice(0, artifactCount)) {
    const origin = artifactOrigin(artifact, nameFor(1), repositoryId);
    if (!origin) continue;
    const run = await get(`${api}/runs/${origin.id}`, {});
    if (trustedRun(run, repositoryId) && run.run_attempt === 1 &&
        origin.id === run.id && origin.head_sha === run.head_sha) {
      return { artifact: artifact.id, run: run.id, sha256: artifact.digest.slice(7) };
    }
  }
  // A burst of PR artifacts can hide a main export, and successful reruns have
  // separate names. Try a few recent main pushes, requiring each exact attempt.
  const { workflow_runs: runs } = await get(`${api}/workflows/benchmark-evidence.yml/runs`, {
    branch: "main", event: "push", status: "success", per_page: String(fallbackCount),
  });
  if (!Array.isArray(runs)) return null;
  for (const run of runs.slice(0, fallbackCount)) {
    if (!trustedRun(run, repositoryId)) continue;
    const name = nameFor(run.run_attempt);
    const { total_count: count, artifacts } = await get(`${api}/runs/${run.id}/artifacts`, {
      name, per_page: "1",
    });
    if (count !== 1 || !Array.isArray(artifacts) || artifacts.length !== 1) continue;
    const [artifact] = artifacts;
    const origin = artifactOrigin(artifact, name, repositoryId);
    if (origin?.id !== run.id || origin.head_sha !== run.head_sha) continue;
    return { artifact: artifact.id, run: run.id, sha256: artifact.digest.slice(7) };
  }
  return null;
}

function githubGet(endpoint, query, deadline) {
  const remaining = Math.floor(deadline - performance.now());
  if (remaining < 1) throw new Error("Artifact lookup deadline passed");
  const args = Object.entries(query).flatMap(([key, value]) => ["-f", `${key}=${value}`]);
  return JSON.parse(execFileSync("gh", ["api", "-X", "GET", endpoint, ...args], {
    encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], timeout: Math.min(6000, remaining), maxBuffer: 1024 * 1024,
  }));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { GITHUB_REPOSITORY, GITHUB_REPOSITORY_ID, GITHUB_OUTPUT } = process.env;
  let match;
  try {
    const deadline = performance.now() + 18_000;
    match = await selectApparatusTools((endpoint, query) => githubGet(endpoint, query, deadline),
      GITHUB_REPOSITORY, Number(GITHUB_REPOSITORY_ID), process.argv[2]);
  } catch {
    console.log("Benchmark Evidence artifact lookup unavailable; using signed Git source");
  }
  if (match) {
    appendFileSync(GITHUB_OUTPUT, `artifact=${match.artifact}\nrun=${match.run}\nsha256=${match.sha256}\n`);
  }
}
