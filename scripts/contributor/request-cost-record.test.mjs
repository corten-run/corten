import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import test from "node:test";
import { record } from "../request-cost-record.mjs";

const head = { sha: "a".repeat(40) };
const base = { ref: "main", sha: "b".repeat(40) };
const ancestor = "c".repeat(40);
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
    [`compare/${base.sha}...${head.sha}?per_page=1`]: { merge_base_commit: { sha: ancestor } },
    "actions/runs/4/attempts/1/jobs": { total_count: 1,
      jobs: [{ id: 9, name: "request-cost", status: "completed", steps: [step] }] },
    "actions/jobs/9/logs": [...table, "Request Cost SHA-256: " + digest]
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
for (const [reason, change] of [
  ["second run", (r, p) => { if (p.includes("workflows/")) r[p].total_count++; }],
  ["rerun during read", (r, p, n) => { if (p.includes("workflows/") && n === 2) r[p].workflow_runs[0].run_attempt++; }],
  ["wrong PR", (r, p) => { if (p.includes("workflows/")) r[p].workflow_runs[0].pull_requests[0].number++; }],
  ["missing PR association", (r, p) => { if (p.includes("workflows/")) r[p].workflow_runs[0].pull_requests = []; }],
  ["head moved", (r, p, n) => { if (p === "pulls/1" && n === 2) r[p] = { base, head: base }; }],
  ["truncated before footer", (r, p) => { if (p.endsWith("/logs")) r[p] = r[p].split("\r\n").slice(0, -2).join("\r\n"); }],
  ["historical or missing checksum", (r, p) => { if (p.endsWith("/logs")) r[p] = r[p].split("\r\n").slice(0, -1).join("\r\n"); }],
  ["omitted interior section", (r, p) => { if (p.endsWith("/logs")) r[p] = r[p].split("\r\n").filter(l => !l.includes("### Allocations")).join("\r\n"); }],
  ["altered reading", (r, p) => { if (p.endsWith("/logs")) r[p] = r[p].replace("idle readings", "different readings"); }],
  ["wrong step time", (r, p) => { if (p.endsWith("/logs")) r[p] = r[p].replaceAll("00:00:01", "00:00:09"); }],
  ["ambiguous heading", (r, p) => { if (p.endsWith("/logs")) r[p] += "\r\n" + r[p].split("\r\n")[0]; }],
]) {
  test("no record: " + reason, () => assert.throws(() => record("1", reader(change))));
}
