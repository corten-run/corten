// Permanent small regressions for independent review findings, not qualification.
import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve, sep } from "node:path";
import test from "node:test";
import { inspect } from "node:util";
import { fixedFixture } from "./fixed-test-fixtures.mjs";
import { readFixedStream, readFixedStreamSync } from "./fixed-stream.mjs";
import { joinFixedPrototype } from "./fixed-prototype.mjs";
import { deriveTimedObservation, timedPhaseSchema } from "./timed-outcomes.mjs";
import { loadConfig } from "./contract.mjs";

function directory(t) {
  const folder = mkdtempSync(join(tmpdir(), "json-fixed-review-"));
  t.after(() => { assert.ok(resolve(folder).startsWith(resolve(tmpdir()) + sep)); rmSync(folder, { recursive: true, force: true }); });
  return folder;
}
test("successor review F2: timed replay binds complete stderr bytes", async (t) => {
  const file = join(directory(t), "events.jsonl"), f = fixedFixture();
  writeFileSync(file, f.bytes());
  const stream = await readFixedStream(file);
  const raw = { schema: timedPhaseSchema, phase: "fixed", config: loadConfig({ duration: 1, rate: 3 }, "fixed"),
    k6: f.summary, clock: f.clock, command: { ...f.command, stderrBytes: 67 }, logs: "", events: stream.receipt };
  assert.throws(() => deriveTimedObservation(raw, "fixed", { duration: 1, warmup: 1, rate: 3 }, { stream }), /stderr.*bytes/);
});

test("raw stream field names cannot stand in for two required fields", (t) => {
  const file = join(directory(t), "events.jsonl"), f = fixedFixture();
  writeFileSync(file, f.bytes());
  assert.equal(readFixedStreamSync(file).receipt.events, f.entries.length);
  const metric = f.entries.find((entry) => entry.type === "Metric");
  const { submetrics, thresholds, ...fields } = metric.data;
  metric.data = { ...fields, "submetrics,thresholds": [submetrics, thresholds] };
  writeFileSync(file, f.bytes());
  assert.throws(() => readFixedStreamSync(file), { message: "event fields differ" });
});

test("saved stream parse and type refusals do not reflect raw content", (t) => {
  const file = join(directory(t), "events.jsonl"), canary = "SAVED_STREAM_TEXT_CANARY";
  const f = fixedFixture(), metric = f.entries.find((entry) => entry.type === "Metric");
  for (const [raw, message] of [
    [`${canary}\n`, "invalid raw event JSON"],
    [JSON.stringify({ ...metric, type: canary }) + "\n", "unknown raw output record"],
  ]) {
    writeFileSync(file, raw);
    assert.throws(() => readFixedStreamSync(file), (error) => error.message === message && !inspect(error).includes(canary));
  }
});

test("successor review F1: fixed percentiles independently match all raw samples", async (t) => {
  const file = join(directory(t), "events.jsonl"), f = fixedFixture();
  writeFileSync(file, f.bytes());
  const stream = await readFixedStream(file);
  for (const name of ["p(50)", "p(95)", "p(99)"]) f.summary.metrics.http_req_duration[name] = 0;
  assert.throws(() => joinFixedPrototype(f, stream), /percentile/);
});

test("fixed raw quantiles replay k6 interpolation and bounded typed-vector growth in both readers", async (t) => {
  const folder = directory(t), file = join(folder, "latencies.jsonl"), f = fixedFixture();
  let index = 0;
  for (const entry of f.entries) if (entry.type === "Point" && entry.metric === "http_req_duration") entry.data.value = [1, 4, 19][index++];
  f.summary.metrics.http_req_duration = { avg: 8, max: 19, "p(50)": 4, "p(95)": 17.5, "p(99)": 18.7 };
  writeFileSync(file, f.bytes());
  assert.equal(joinFixedPrototype(f, await readFixedStream(file)).requests, 3);
  assert.equal(joinFixedPrototype(f, readFixedStreamSync(file)).requests, 3);
  const metric = f.entries.find(e => e.metric === "http_req_duration" && e.type === "Metric");
  const point = f.entries.find(e => e.metric === "http_req_duration" && e.type === "Point");
  const lines = [metric, ...Array.from({ length: 1100 }, (_, value) => ({ ...point, data: { ...point.data, value } }))];
  writeFileSync(file, lines.map(e => JSON.stringify(e) + "\n").join(""));
  assert.equal(readFixedStreamSync(file).latency.p95, 1099 * 0.95);
});

test("review: every custom clock counter count and rate joins raw evidence independently", async (t) => {
  const folder = directory(t);
  for (const responses of [["ok", "ok", "ok"], ["ok", "timeout", "http429"], ["ok", "ok", "ok", "ok"]]) {
    const f = fixedFixture({ responses }); writeFileSync(join(folder, "events"), f.bytes());
    const stream = await readFixedStream(join(folder, "events"));
    assert.equal(joinFixedPrototype(f, stream).requests, responses.length);
    for (const name of ["json_started", "json_ok", "json_timeout", "json_http_error", "json_invalid", "json_start_capped"]) {
      for (const field of ["count", "rate"]) {
        const clock = structuredClone(f.clock); clock.metrics[name].values[field]++;
        assert.throws(() => joinFixedPrototype({ ...f, clock }, stream), undefined, `${name}.${field}`);
      }
    }
  }
});

test("review: latency average joins the sum and point count, not just max and order", async (t) => {
  const folder = directory(t), f = fixedFixture(); writeFileSync(join(folder, "events"), f.bytes());
  const stream = await readFixedStream(join(folder, "events"));
  f.summary.metrics.http_req_duration.avg = 0;
  assert.throws(() => joinFixedPrototype(f, stream), /latency.*(average|mean)/);
});
