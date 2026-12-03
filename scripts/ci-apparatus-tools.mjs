import { execFileSync } from "node:child_process";
import { appendFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const workflow = ".github/workflows/benchmark-evidence.yml";
const candidateCount = 4;
const sha256 = /^[0-9a-f]{64}$/;
const fullSha = /^[0-9a-f]{40}$/;
const positiveInteger = value => Number.isSafeInteger(value) && value > 0;

export async function selectApparatusTools(get, repository, repositoryId, key) {
  if (typeof repository !== "string" || !/^[a-z\d_.-]+\/[a-z\d_.-]+$/i.test(repository) ||
      !positiveInteger(repositoryId) || typeof key !== "string" || !sha256.test(key)) return null;
  const api = `repos/${repository}/actions`;
  const { workflow_runs: runs } = await get(`${api}/workflows/benchmark-evidence.yml/runs`, {
    branch: "main", event: "push", status: "success", per_page: String(candidateCount),
  });
  if (!Array.isArray(runs)) return null;
  for (const run of runs.slice(0, candidateCount)) {
    if (run?.path !== workflow || run.event !== "push" || run.head_branch !== "main" ||
        run.status !== "completed" || run.conclusion !== "success" ||
        run.repository?.id !== repositoryId || run.head_repository?.id !== repositoryId ||
        !positiveInteger(run.id) || !positiveInteger(run.run_attempt) ||
        typeof run.head_sha !== "string" || !fullSha.test(run.head_sha)) continue;
    const name = `evidence-git-v1-${key}-${run.run_attempt}`;
    const { total_count: count, artifacts } = await get(`${api}/runs/${run.id}/artifacts`, {
      name, per_page: "1",
    });
    if (count !== 1 || !Array.isArray(artifacts) || artifacts.length !== 1) continue;
    const [artifact] = artifacts;
    const origin = artifact?.workflow_run;
    if (artifact?.name !== name || artifact.expired !== false ||
        !positiveInteger(artifact.id) || !positiveInteger(artifact.size_in_bytes) ||
        typeof artifact.digest !== "string" || !artifact.digest.startsWith("sha256:") ||
        !sha256.test(artifact.digest.slice(7)) ||
        origin?.id !== run.id || origin.head_branch !== "main" ||
        origin.head_sha !== run.head_sha || origin.repository_id !== repositoryId ||
        origin.head_repository_id !== repositoryId) continue;
    return { artifact: artifact.id, run: run.id };
  }
  return null;
}

function githubGet(endpoint, query) {
  const args = Object.entries(query).flatMap(([key, value]) => ["-f", `${key}=${value}`]);
  return JSON.parse(execFileSync("gh", ["api", "-X", "GET", endpoint, ...args], {
    encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], timeout: 8000, maxBuffer: 1024 * 1024,
  }));
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { GITHUB_REPOSITORY, GITHUB_REPOSITORY_ID, GITHUB_OUTPUT } = process.env;
  let match;
  try {
    match = await selectApparatusTools(githubGet, GITHUB_REPOSITORY, Number(GITHUB_REPOSITORY_ID), process.argv[2]);
  } catch {
    console.log("Benchmark Evidence artifact lookup unavailable; using signed Git source");
  }
  if (match) {
    appendFileSync(GITHUB_OUTPUT, `artifact=${match.artifact}\nrun=${match.run}\n`);
  }
}
