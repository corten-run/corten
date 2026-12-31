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
function verdictLog(rows) {
  const digest = createHash("sha256").update(rows.join("\n") + "\n").digest("hex");
  return checkoutLog + "\r\n" + [...rows, "Request Cost SHA-256: " + digest]
    .map(line => "2026-11-21T00:00:01.6200000Z " + line).join("\r\n");
}
const step = { name: "The table and the verdict", conclusion: "failure",
  started_at: "2026-11-21T00:00:01Z", completed_at: "2026-11-21T00:00:01Z" };
const syscalls = [
  "### Native syscall totals (report only)", "",
  "| Build | Case | Syscall | Calls in 1,000 requests | Calls/request |", "| --- | --- | --- | ---: | ---: |",
  "| base | `get` | **Total** | 3000 | 3 |",
  "| head | `get` | unavailable (probe, wire or trace not verified) | unavailable | unavailable |",
];
const bytes = [
  "### Requested and jemalloc usable (size-class) bytes per request (report only)", "",
  "| Case | Requested | Usable |", "| --- | ---: | ---: |", "| `get` | 121 | 128 |",
];
function reports(change = () => {}, source = reader) {
  return source((r, p) => {
    if (!p.endsWith("/jobs")) return;
    const { run_id, run_attempt } = r[p].jobs[0];
    for (const [id, name, title, label, rows] of [
      [13, "syscalls", "Native syscall totals (report only)", "Syscall", syscalls],
      [14, "requested-bytes", "Requested and usable allocator bytes (report only)", "Allocator bytes", bytes],
    ]) {
      r[p].jobs.push({ id, name, run_id, run_attempt, status: "completed", conclusion: "success",
        steps: [{ ...step, name: title, conclusion: "success" }] });
      const hash = createHash("sha256").update(rows.join("\n") + "\n").digest("hex");
      r[`actions/jobs/${id}/logs`] = ["install tools", ...rows, label + " report SHA-256: " + hash, "cleanup"]
        .map(line => "2026-11-21T00:00:01.1000000Z " + line).join("\r\n");
    }
    r[p].total_count = r[p].jobs.length;
    change(r, r[p].jobs);
  });
}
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
      jobs: [{ id: 9, name: "request-cost", run_id: 4, run_attempt: 1, status: "completed", conclusion: "failure", steps: [
        { name: "Run actions/checkout@v7", conclusion: "success", started_at: "2026-11-21T00:00:00Z", completed_at: "2026-11-21T00:00:00Z" },
        { ...step }, { name: "Refuse a cancelled verdict", conclusion: "skipped" }] }] },
    "actions/jobs/9/logs": verdictLog(table),
  };
  const calls = new Map();
  return (path) => {
    assert(Object.hasOwn(replies, path));
    calls.set(path, (calls.get(path) ?? 0) + 1);
    change(replies, path, calls.get(path));
    return typeof replies[path] === "string" ? replies[path] : JSON.stringify(replies[path]);
  };
}

const second = [...table.slice(0, -1), "Run 4, attempt 2, on another CPU, settings."];
function rerun(change = () => {}) {
  return reader((r, p, n) => {
    if (p.includes("workflows/") && n === 1) {
      r[p].workflow_runs[0].run_attempt = 2;
      const list = structuredClone(r["actions/runs/4/attempts/1/jobs"]);
      list.jobs[0].id = 10;
      list.jobs[0].run_attempt = 2;
      r["actions/runs/4/attempts/2/jobs"] = list;
      r["actions/jobs/10/logs"] = verdictLog(second);
    }
    change(r, p, n);
  });
}

const missing = "\n### Native syscall totals (report only)\n\nJob missing.\n" +
  "\n### Requested and jemalloc usable (size-class) bytes per request (report only)\n\nJob missing.\n";
test("retains the whole comparison, including whitespace, missed counts and refusals, without report jobs", () => {
  const output = record("1", reader());
  assert.equal(output.slice(output.indexOf("## What")), table.join("\n") + "\n" + missing);
  assert(output.includes(head.sha) && output.includes(ancestor) && output.includes("/runs/4/job/9"));
});
test("defaults to the latest attempt and names the command for the earlier one", () => {
  const output = record("1", rerun());
  assert(output.startsWith("[Request Cost run 4, attempt 2]") && output.includes("/runs/4/job/10"));
  assert(output.includes("node scripts/request-cost-record.mjs 1 1"));
  assert.equal(output.slice(output.indexOf("## What")), second.join("\n") + "\n" + missing);
});
test("can read a completed earlier attempt even while the latest is running", () => {
  const running = () => rerun((r, p) => {
    if (p.includes("workflows/")) r[p].workflow_runs[0].status = "in_progress";
  });
  const output = record("1", running(), "1");
  assert(output.startsWith("[Request Cost run 4, attempt 1]") && output.includes("/runs/4/job/9"));
  assert(output.includes("node scripts/request-cost-record.mjs 1 2"));
  assert.equal(output.slice(output.indexOf("## What")), table.join("\n") + "\n" + missing);
  assert.throws(() => record("1", running()), /unfinished/);
  assert.throws(() => record("1", rerun((r, p) => {
    if (p.endsWith("/jobs")) r[p].jobs[0].status = "in_progress";
  }), 1), /verdict job/);
});
test("refuses a cancelled earlier verdict while the latest attempt runs", () => {
  assert.throws(() => record("1", rerun((r, p) => {
    if (p.includes("workflows/")) r[p].workflow_runs[0].status = "in_progress";
    if (p.endsWith("/jobs")) r[p].jobs[0].conclusion = "cancelled";
  }), 1), /verdict job/);
});
test("refuses a checksummed comparison if the cancellation guard ran", () => {
  for (const conclusion of ["failure", "success"]) {
    assert.throws(() => record("1", reader((r, p) => {
      if (p.endsWith("/jobs")) r[p].jobs[0].steps.at(-1).conclusion = conclusion;
    })), /cancelled verdict/);
  }
});
test("prints a failed comparison with a skipped cancellation guard or an older workflow without it", () => {
  for (const legacy of [false, true]) {
    const output = record("1", reader((r, p) => {
      if (legacy && p.endsWith("/jobs")) r[p].jobs[0].steps.pop();
    }));
    assert(output.includes(table.join("\n")));
  }
});
test("refuses a verdict or report from another run or an earlier attempt", () => {
  for (const name of ["request-cost", "syscalls", "requested-bytes"]) {
    for (const wrong of [{ run_id: 5 }, { run_attempt: 1 }]) {
      assert.throws(() => record("1", reports((r, jobs) => {
        Object.assign(jobs.find(job => job.name === name), wrong);
      }, rerun)), /run or attempt/);
    }
  }
});
test("refuses invalid or out-of-range attempts", () => {
  for (const attempt of [0, 3, "no", "1.5"]) {
    assert.throws(() => record("1", rerun(), attempt), /usage|attempt must/);
  }
});
test("refuses a checksummed verdict from the wrong attempt", () => {
  assert.throws(() => record("1", rerun((r, p) => {
    if (p === "actions/jobs/10/logs") r[p] = verdictLog(table);
  }), "2"), /no unique, complete comparison/);
});
test("a new rerun invalidates even an explicitly selected earlier attempt", () => {
  assert.throws(() => record("1", rerun((r, p, n) => {
    if (p.includes("workflows/") && n === 2) r[p].workflow_runs[0].run_attempt++;
  }), "1"), /run changed during retrieval/);
});
test("uses the checked-out parents even if the PR association names an older base", () => {
  const output = record("1", reader((r, p) => {
    if (p.includes("workflows/")) r[p].workflow_runs[0].pull_requests[0].base = { ...base, sha: "e".repeat(40) };
  }));
  assert(output.includes(ancestor));
  assert.equal(output.slice(output.indexOf("## What")), table.join("\n") + "\n" + missing);
});
test("retains the same proof from the unique verdict after preparation and two readers", () => {
  const updated = [...table.slice(0, -1), "~~~json", '[{"part":"kept"},{"part":"turnover"}]', "~~~", "",
    "Run 4, attempt 1, on the paired readers listed above."];
  const output = record("1", reader((r, p) => {
    if (p.endsWith("/jobs")) {
      const binding = { run_id: 4, run_attempt: 1 };
      r[p].jobs.unshift({ ...binding, id: 10, name: "prepare" }, { ...binding, id: 11, name: "read (kept)" },
        { ...binding, id: 12, name: "read (turnover)" });
      r[p].total_count = r[p].jobs.length;
    }
    if (p.endsWith("/logs")) r[p] = verdictLog(updated);
  }));
  assert.equal(output.slice(output.indexOf("## What")), updated.join("\n") + "\n" + missing);
  assert(output.includes("/runs/4/job/9"));
});
test("appends both exact reports, including unavailable rows, from the same attempt and step", () => {
  const output = record("1", reports(r => {
    r["actions/jobs/13/logs"] += "\r\n2026-11-21T00:00:02.0000000Z " + syscalls[0];
  }));
  assert.equal(output.slice(output.indexOf("## What")), [...table, "", ...syscalls, "", ...bytes].join("\n") + "\n");
});
test("a failed diagnostic discards partial output without losing the other report", () => {
  const output = record("1", reports((r, jobs) => {
    jobs[1].steps[0].conclusion = "failure";
    r["actions/jobs/13/logs"] = r["actions/jobs/13/logs"].split("Syscall report SHA-256:")[0] +
      "Native syscall totals unavailable. The separate diagnostic did not complete.";
  }));
  assert(output.includes(syscalls[0] + "\n\nReport unavailable."));
  assert(!output.includes("3000"));
  assert(output.endsWith(bytes.join("\n") + "\n"));
});
test("old logs without report checksums point to the job summaries, never unchecked rows", () => {
  const output = record("1", reports(r => {
    r["actions/jobs/13/logs"] = "2026-11-21T00:00:01.0000000Z install tools";
    r["actions/jobs/14/logs"] = r["actions/jobs/14/logs"].split("Allocator bytes report SHA-256:")[0];
  }));
  for (const title of [syscalls[0], bytes[0]]) assert(output.includes(title + "\n\nReport not in the log. See the job summary."));
  assert(!output.includes("121 | 128"));
});
for (const [id, missingTitle, kept] of [[13, () => syscalls[0], () => bytes], [14, () => bytes[0], () => syscalls]]) {
  test(`a diagnostic log GitHub cannot return (job ${id}) keeps the verdict and the other report`, () => {
    const output = record("1", reports(r => { delete r[`actions/jobs/${id}/logs`]; }));
    assert(output.startsWith("[Request Cost run 4") && output.includes(table.join("\n")));
    assert(output.includes(missingTitle() + "\n\nLog unavailable from GitHub. See the job summary."));
    assert(output.includes(kept().join("\n") + "\n"));
  });
}
test("a skipped diagnostic needs no log", () => {
  const output = record("1", reports((r, jobs) => {
    jobs[2].conclusion = "skipped";
    delete r["actions/jobs/14/logs"];
  }));
  assert(output.includes(bytes[0] + "\n\nJob skipped."));
});
test("a successful scope skip has no checkout, verdict table or diagnostics", () => {
  const output = record("1", reader((r, p) => {
    if (!p.endsWith("/jobs")) return;
    const job = r[p].jobs[0];
    job.conclusion = "success";
    for (const s of job.steps) s.conclusion = "skipped";
    job.steps.push({ name: "Check prerequisites", conclusion: "success" },
      { name: "Require a completed verdict", conclusion: "success" });
    delete r["actions/jobs/9/logs"];
  }));
  assert.match(output, /Not counted.*no syscall or allocator byte reports/);
});
test("no record for changed, incomplete or ambiguous diagnostic output", () => {
  for (const change of [
    r => { r["actions/jobs/13/logs"] = r["actions/jobs/13/logs"].replace("3000", "3001"); },
    r => { r["actions/jobs/14/logs"] = r["actions/jobs/14/logs"].replace("121 | 128", "121 | 129"); },
    r => { r["actions/jobs/13/logs"] = r["actions/jobs/13/logs"].replace("01.1000000Z | base", "02.1000000Z | base"); },
    r => { r["actions/jobs/14/logs"] += "\r\n2026-11-21T00:00:01.0000000Z " + bytes[0]; },
  ]) assert.throws(() => record("1", reports(change)), /report/);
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
