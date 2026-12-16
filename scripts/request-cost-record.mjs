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

function completedStep(job, name, conclusions) {
  const steps = job.steps.filter((step) => step.name === name);
  assert(steps.length === 1 && conclusions.includes(steps[0].conclusion), `missing completed step: ${name}`);
  return steps[0];
}

function stepLines(job, log, name, conclusions) {
  const step = completedStep(job, name, conclusions);
  return log.map((line) => {
    const match = /^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)\.\d+Z (.*)$/.exec(line);
    // The job API timestamps steps to whole seconds; log lines carry fractions.
    return match && step.started_at <= match[1] + "Z" && match[1] + "Z" <= step.completed_at
      ? match[2] : undefined;
  });
}

function report(jobs, read, name, label, title, step = title) {
  const heading = "### " + title;
  const note = message => `\n${heading}\n\n${message}\n`;
  const matches = jobs.filter(job => job.name === name);
  if (!matches.length) return note("Job missing.");
  const [job] = matches;
  assert(matches.length === 1 && Number.isSafeInteger(job.id), `ambiguous ${name} report job`);
  if (job.conclusion === "skipped") return note("Job skipped.");
  // A failed producer can leave part of a table. The fallback runs in a separate step.
  if (job.status !== "completed" || !job.steps.some(s => s.name === step && s.conclusion === "success")) {
    return note("Report unavailable.");
  }
  let log;
  // A log GitHub cannot return loses only this report; a returned log is still checked.
  try { log = read(`actions/jobs/${job.id}/logs`); } catch {
    return note("Log unavailable from GitHub. See the job summary.");
  }
  const lines = stepLines(job, log.split(/\r?\n/), step, ["success"]);
  const prefix = label + " report SHA-256:";
  const ends = lines.flatMap((line, i) => line?.startsWith(prefix) ? [i] : []);
  if (!ends.length) return note("Report not in the log. See the job summary.");
  const first = lines.indexOf(heading);
  assert(first >= 0 && lines.lastIndexOf(heading) === first && ends.length === 1 && ends[0] > first,
    `no unique, complete ${name} report`);
  const block = lines.slice(first, ends[0]);
  assert(block.every(line => line !== undefined), `incomplete log inside the ${name} report`);
  const markdown = block.join("\n") + "\n";
  const digest = createHash("sha256").update(markdown).digest("hex");
  assert(lines[ends[0]] === prefix + " " + digest, `mismatched ${name} report checksum; inspect the job summary`);
  return "\n" + markdown;
}

const usage = "usage: node scripts/request-cost-record.mjs PR_NUMBER [ATTEMPT]";

export function record(number, read = api, requested) {
  assert(/^[1-9]\d*$/.test(number) && (requested === undefined || /^[1-9]\d*$/.test(requested)), usage);
  const json = (path) => JSON.parse(read(path));
  const pr = () => json(`pulls/${number}`);
  const { head, base } = pr();
  assert(sha.test(head.sha), "unknown PR head");
  const runsPath = `actions/workflows/request-cost.yml/runs?event=pull_request&head_sha=${head.sha}`;
  function current() {
    const { total_count, workflow_runs: runs } = json(runsPath);
    assert(total_count === 1 && runs.length === 1, "expected exactly one Request Cost run for this head");
    const [run] = runs;
    assert(run.head_sha === head.sha && Number.isSafeInteger(run.id)
      && Number.isSafeInteger(run.run_attempt) && run.run_attempt > 0, "stale or invalid run");
    const attempt = Number(requested ?? run.run_attempt);
    assert(attempt <= run.run_attempt, `attempt must be between 1 and ${run.run_attempt}`);
    // The run status describes only the latest attempt. Check the selected verdict below.
    assert(attempt < run.run_attempt || run.status === "completed", "unfinished run");
    const [link] = run.pull_requests;
    assert(run.pull_requests.length === 1 && link.number === Number(number) && link.head.sha === head.sha
      && link.base.ref === base.ref && sha.test(link.base.sha), "run is not bound to this PR and target");
    return { id: run.id, base: link.base.sha, attempt, latest: run.run_attempt };
  }
  const run = current();
  const { jobs, total_count } = json(`actions/runs/${run.id}/attempts/${run.attempt}/jobs`);
  assert(jobs.every(job => job.run_id === run.id && job.run_attempt === run.attempt),
    "job does not match the selected run or attempt");
  const verdicts = jobs.filter((job) => job.name === "request-cost");
  assert(total_count === jobs.length && verdicts.length === 1 && verdicts[0].status === "completed"
    && Number.isSafeInteger(verdicts[0].id), "missing unique exact-attempt verdict job");
  const job = verdicts[0];
  assert(["success", "failure"].includes(job.conclusion), "verdict job did not finish with success or failure");
  // Older workflows had no cancellation guard. A later cancellation can follow a checksummed table.
  const guards = job.steps.filter(step => step.name === "Refuse a cancelled verdict");
  assert(!guards.length || (guards.length === 1 && guards[0].conclusion === "skipped"),
    "expected Refuse a cancelled verdict to be skipped");
  const link = `[Request Cost run ${run.id}, attempt ${run.attempt}](https://github.com/${repo}/actions/runs/${run.id}/job/${job.id})`;
  function finish(output) {
    assert.deepEqual(current(), run, "run changed during retrieval");
    const latest = pr();
    assert(latest.head.sha === head.sha && latest.base.ref === base.ref, "PR changed during retrieval");
    const others = [];
    for (let n = 1; n <= run.latest; n++) {
      if (n !== run.attempt) others.push(`\`node scripts/request-cost-record.mjs ${number} ${n}\``);
    }
    return link + "\n\n" + (others.length ? "Other attempts: " + others.join(", ") + "\n\n" : "") + output;
  }
  // Only a successful out-of-scope verdict skips both checkout and comparison.
  if (job.conclusion === "success" &&
      job.steps.some(s => s.name === "The table and the verdict" && s.conclusion === "skipped")) {
    completedStep(job, "Check prerequisites", ["success"]);
    completedStep(job, "Run actions/checkout@v7", ["skipped"]);
    completedStep(job, "The table and the verdict", ["skipped"]);
    completedStep(job, "Require a completed verdict", ["success"]);
    return finish(`Not counted for \`${head.sha}\`: no syscall or allocator byte reports.\n`);
  }
  const log = read(`actions/jobs/${job.id}/logs`).split(/\r?\n/);
  // job.sh builds from HEAD^1 and HEAD^2 of the checked-out PR merge. The run's
  // association identifies the PR but can still name its base before a later push.
  const checkout = stepLines(job, log, "Run actions/checkout@v7", ["success"]);
  const ref = `[command]/usr/bin/git checkout --progress --force refs/remotes/pull/${number}/merge`;
  const tip = "[command]/usr/bin/git log -1 --format=%H";
  const from = checkout.indexOf(ref), at = checkout.indexOf(tip);
  assert(from >= 0 && checkout.lastIndexOf(ref) === from && at > from && checkout.lastIndexOf(tip) === at
    && sha.test(checkout[at + 1]), "no unique checkout of this PR merge");
  const merge = json(`git/commits/${checkout[at + 1]}`);
  assert(merge.sha === checkout[at + 1] && merge.parents.length === 2 && sha.test(merge.parents[0].sha)
    && merge.parents[1].sha === head.sha, "checkout is not a merge of this PR head");
  const mergeBase = json(`compare/${merge.parents[0].sha}...${head.sha}?per_page=1`).merge_base_commit.sha;
  assert(sha.test(mergeBase), "unknown measured merge base");
  const lines = stepLines(job, log, "The table and the verdict", ["success", "failure"]);
  const heading = `## What a request costs: \`${head.sha.slice(0, 9)}\` against \`${mergeBase.slice(0, 9)}\``;
  const first = lines.indexOf(heading);
  const ends = lines.flatMap((line, i) => line?.startsWith(`Run ${run.id}, attempt ${run.attempt}, on `) ? [i] : []);
  assert(first >= 0 && lines.lastIndexOf(heading) === first && ends.length === 1 && ends[0] > first,
    "no unique, complete comparison for this head and merge base");
  const block = lines.slice(first, ends[0] + 1);
  assert(block.every((line) => line !== undefined), "incomplete log inside the comparison");
  const markdown = block.join("\n") + "\n";
  const digest = createHash("sha256").update(markdown).digest("hex");
  assert(lines[ends[0] + 1] === "Request Cost SHA-256: " + digest,
    "missing or mismatched summary checksum; inspect the hosted job summary");
  const syscalls = report(jobs, read, "syscalls", "Syscall", "Native syscall totals (report only)");
  const bytes = report(jobs, read, "requested-bytes", "Allocator bytes",
    "Requested and jemalloc usable (size-class) bytes per request (report only)", "Requested and usable allocator bytes (report only)");
  return finish(`Measured head: \`${head.sha}\`; merge base: \`${mergeBase}\`.\n\n${markdown}${syscalls}${bytes}`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    assert(process.argv.length === 3 || process.argv.length === 4, usage);
    process.stdout.write(record(process.argv[2], api, process.argv[3]));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
