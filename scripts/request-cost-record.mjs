// Author-side reader. Never run downloaded code or write to the PR.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { pathToFileURL } from "node:url";

const repo = "corten-run/corten";
const sha = /^[0-9a-f]{40}$/;
const api = (path) => execFileSync("gh", ["api", `repos/${repo}/${path}`], {
  encoding: "utf8", maxBuffer: 32 * 1024 * 1024,
});

export function record(number, read = api) {
  assert(/^[1-9]\d*$/.test(number), "usage: node scripts/request-cost-record.mjs PR_NUMBER");
  const json = (path) => JSON.parse(read(path));
  const pr = () => json(`pulls/${number}`);
  const { head, base } = pr();
  assert(sha.test(head.sha), "unknown PR head");
  const runsPath = `actions/workflows/request-cost.yml/runs?event=pull_request&head_sha=${head.sha}`;
  function current() {
    const { total_count, workflow_runs: runs } = json(runsPath);
    assert(total_count === 1 && runs.length === 1, "expected exactly one Request Cost run for this head");
    const [run] = runs;
    assert(run.head_sha === head.sha && run.status === "completed" && run.run_attempt === 1
      && Number.isSafeInteger(run.id), "unfinished, stale or repeated run; inspect the attempts individually");
    const [link] = run.pull_requests;
    assert(run.pull_requests.length === 1 && link.number === Number(number) && link.head.sha === head.sha
      && link.base.ref === base.ref && sha.test(link.base.sha), "run is not bound to this PR and target");
    return { id: run.id, base: link.base.sha };
  }
  const run = current();
  const mergeBase = json(`compare/${run.base}...${head.sha}?per_page=1`).merge_base_commit.sha;
  assert(sha.test(mergeBase), "unknown measured merge base");
  const { jobs, total_count } = json(`actions/runs/${run.id}/attempts/1/jobs`);
  assert(total_count === 1 && jobs.length === 1 && jobs[0].name === "request-cost"
    && jobs[0].status === "completed" && Number.isSafeInteger(jobs[0].id), "missing exact-attempt job");
  const job = jobs[0];
  const steps = job.steps.filter((step) => step.name === "The table and the verdict");
  assert(steps.length === 1 && ["success", "failure"].includes(steps[0].conclusion),
    "the comparison step did not finish");
  const lines = read(`actions/jobs/${job.id}/logs`).split(/\r?\n/).map((line) => {
    const match = /^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)\.\d+Z (.*)$/.exec(line);
    // The job API timestamps steps to whole seconds; log lines carry fractions.
    return match && steps[0].started_at <= match[1] + "Z" && match[1] + "Z" <= steps[0].completed_at
      ? match[2] : undefined;
  });
  const heading = `## What a request costs: \`${head.sha.slice(0, 9)}\` against \`${mergeBase.slice(0, 9)}\``;
  const first = lines.indexOf(heading);
  const ends = lines.flatMap((line, i) => line?.startsWith(`Run ${run.id}, attempt 1, on `) ? [i] : []);
  assert(first >= 0 && lines.lastIndexOf(heading) === first && ends.length === 1 && ends[0] > first,
    "no unique, complete comparison for this head and merge base");
  const block = lines.slice(first, ends[0] + 1);
  assert(block.every((line) => line !== undefined), "incomplete log inside the comparison");
  const markdown = block.join("\n") + "\n";
  const digest = createHash("sha256").update(markdown).digest("hex");
  assert(lines[ends[0] + 1] === "Request Cost SHA-256: " + digest,
    "missing or mismatched summary checksum; inspect the hosted job summary");
  assert.deepEqual(current(), run, "run changed during retrieval");
  const latest = pr();
  assert(latest.head.sha === head.sha && latest.base.ref === base.ref, "PR changed during retrieval");
  return `[Request Cost run ${run.id}, attempt 1](https://github.com/${repo}/actions/runs/${run.id}/job/${job.id})\n\nMeasured head: \`${head.sha}\`; merge base: \`${mergeBase}\`.\n\n${markdown}`;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    assert(process.argv.length === 3, "usage: node scripts/request-cost-record.mjs PR_NUMBER");
    process.stdout.write(record(process.argv[2]));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
