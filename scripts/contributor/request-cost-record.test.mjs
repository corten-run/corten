import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import test from "node:test";
import { record } from "../request-cost-record.mjs";

const head = { sha: "a".repeat(40) };
const base = { ref: "main", sha: "b".repeat(40) };
const ancestor = "c".repeat(40);
const merge = "d".repeat(40);
const checkoutLog = ["[command]/usr/bin/git checkout --progress --force refs/remotes/pull/1/merge",
  "[command]/usr/bin/git log -1 --format=%H", merge].map((line) => "2026-11-21T00:00:00.1000000Z " + line).join("\r\n");
const table = [
  "## What a request costs: `aaaaaaaaa` against `ccccccccc`", "",
  "**Does not pass as counted:**", "", "### Instructions a request", "", "### Allocations a request",
  "", "### Memory idle connections hold", "  | settings, counts and idle readings |  ",
  "", "### Runs that gave no figure", "- refusal", "", "Run 4, attempt 1, on CPU, settings.",
];
const digest = createHash("sha256").update(table.join("\n") + "\n").digest("hex");
const step = { name: "The table and the verdict", conclusion: "failure",
  started_at: "2026-11-21T00:00:01Z", completed_at: "2026-11-21T00:00:01Z" };
function reader(change = () => {}) {
  const replies = {
    "pulls/1": { head, base },
    [`actions/workflows/request-cost.yml/runs?event=pull_request&head_sha=${head.sha}`]: {
      total_count: 1, workflow_runs: [{ id: 4, head_sha: head.sha, status: "completed",
        run_attempt: 1, pull_requests: [{ number: 1, head, base }] }],
    },
    [`git/commits/${merge}`]: { sha: merge, parents: [base, head] },
    [`compare/${base.sha}...${head.sha}?per_page=1`]: { merge_base_commit: { sha: ancestor } },
    "actions/runs/4/attempts/1/jobs": { total_count: 1,
      jobs: [{ id: 9, name: "request-cost", status: "completed", steps: [
        { name: "Run actions/checkout@v7", conclusion: "success", started_at: "2026-11-21T00:00:00Z", completed_at: "2026-11-21T00:00:00Z" }, step] }] },
    "actions/jobs/9/logs": checkoutLog + "\r\n" + [...table, "Request Cost SHA-256: " + digest]
      .map((line) => "2026-11-21T00:00:01.6200000Z " + line).join("\r\n"),
  };
  const calls = new Map();
  return (path) => {
    assert(Object.hasOwn(replies, path));
    calls.set(path, (calls.get(path) ?? 0) + 1);
    change(replies, path, calls.get(path));
    return typeof replies[path] === "string" ? replies[path] : JSON.stringify(replies[path]);
  };
}

test("retains the whole comparison, including whitespace, missed counts and refusals", () => {
  const output = record("1", reader());
  assert.equal(output.slice(output.indexOf("## What")), table.join("\n") + "\n");
  assert(output.includes(head.sha) && output.includes(ancestor) && output.includes("/runs/4/job/9"));
});
test("uses the checked-out parents even if the PR association names an older base", () => {
  const output = record("1", reader((r, p) => {
    if (p.includes("workflows/")) r[p].workflow_runs[0].pull_requests[0].base = { ...base, sha: "e".repeat(40) };
  }));
  assert(output.includes(ancestor));
  assert.equal(output.slice(output.indexOf("## What")), table.join("\n") + "\n");
});
test("retains the same proof from the unique verdict after preparation and two readers", () => {
  const updated = [...table.slice(0, -1), "~~~json", '[{"part":"kept"},{"part":"turnover"}]', "~~~", "",
    "Run 4, attempt 1, on the paired readers listed above."];
  const checksum = createHash("sha256").update(updated.join("\n") + "\n").digest("hex");
  const output = record("1", reader((r, p) => {
    if (p.endsWith("/jobs")) {
      r[p].jobs.unshift({ id: 10, name: "prepare" }, { id: 11, name: "read (kept)" }, { id: 12, name: "read (turnover)" });
      r[p].total_count = r[p].jobs.length;
    }
    if (p.endsWith("/logs")) r[p] = checkoutLog + "\r\n" + [...updated, "Request Cost SHA-256: " + checksum]
      .map(line => "2026-11-21T00:00:01.6200000Z " + line).join("\r\n");
  }));
  assert.equal(output.slice(output.indexOf("## What")), updated.join("\n") + "\n");
  assert(output.includes("/runs/4/job/9"));
});
for (const [reason, change] of [
  ["second run", (r, p) => { if (p.includes("workflows/")) r[p].total_count++; }],
  ["rerun during read", (r, p, n) => { if (p.includes("workflows/") && n === 2) r[p].workflow_runs[0].run_attempt++; }],
  ["wrong PR", (r, p) => { if (p.includes("workflows/")) r[p].workflow_runs[0].pull_requests[0].number++; }],
  ["missing PR association", (r, p) => { if (p.includes("workflows/")) r[p].workflow_runs[0].pull_requests = []; }],
  ["head moved", (r, p, n) => { if (p === "pulls/1" && n === 2) r[p] = { base, head: base }; }],
  ["missing verdict", (r, p) => { if (p.endsWith("/jobs")) r[p].jobs[0].name = "read (kept)"; }],
  ["duplicate verdict", (r, p) => {
    if (p.endsWith("/jobs")) { r[p].jobs.push({ ...r[p].jobs[0], id: 12 }); r[p].total_count++; }
  }],
  ["partial jobs list", (r, p) => { if (p.endsWith("/jobs")) r[p].total_count++; }],
  ["truncated before footer", (r, p) => { if (p.endsWith("/logs")) r[p] = r[p].split("\r\n").slice(0, -2).join("\r\n"); }],
  ["historical or missing checksum", (r, p) => { if (p.endsWith("/logs")) r[p] = r[p].split("\r\n").slice(0, -1).join("\r\n"); }],
  ["omitted interior section", (r, p) => { if (p.endsWith("/logs")) r[p] = r[p].split("\r\n").filter(l => !l.includes("### Allocations")).join("\r\n"); }],
  ["altered reading", (r, p) => { if (p.endsWith("/logs")) r[p] = r[p].replace("idle readings", "different readings"); }],
  ["wrong step time", (r, p) => { if (p.endsWith("/logs")) r[p] = r[p].replaceAll("00:00:01", "00:00:09"); }],
  ["ambiguous heading", (r, p) => { if (p.endsWith("/logs")) r[p] += "\r\n" + r[p].split("\r\n").find(l => l.includes("## What")); }],
  ["wrong checkout ref", (r, p) => { if (p.endsWith("/logs")) r[p] = r[p].replace("pull/1/merge", "pull/2/merge"); }],
  ["missing checkout", (r, p) => { if (p.endsWith("/logs")) r[p] = r[p].replace(checkoutLog, ""); }],
  ["ambiguous checkout", (r, p) => { if (p.endsWith("/logs")) r[p] += "\r\n" + checkoutLog; }],
  ["checkout SHA outside checkout step", (r, p) => { if (p.endsWith("/logs")) r[p] = r[p].replace("00:00:00.1000000Z " + merge, "00:00:09.1000000Z " + merge); }],
  ["mismatched Git commit", (r, p) => { if (p.startsWith("git/commits/")) r[p].sha = ancestor; }],
  ["not a two-parent merge", (r, p) => { if (p.startsWith("git/commits/")) r[p].parents.push(head); }],
  ["wrong head parent", (r, p) => { if (p.startsWith("git/commits/")) r[p].parents[1] = base; }],
]) {
  test("no record: " + reason, () => assert.throws(() => record("1", reader(change))));
}
