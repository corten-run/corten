import assert from "node:assert/strict";
import test from "node:test";
import { mkdtempSync, readFileSync, writeFileSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { workerRound } from "./workers-fixture.mjs";
import { collectLoadLimits, collectTimedPhase, loadTimeoutSlackSeconds, verifyTimedPhase, workerControlTimeoutMs } from "./timed.mjs";
import { observationMaxSeconds, observationSlackSeconds } from "./upstream-workers.mjs";
import { releaseMs } from "./output.mjs";
import { parseArgs } from "./contract.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const failure = { app: "fastapi", source: "api", pass: 1, phase: "sat256", timeouts: 1 };
function scratch() { return mkdtempSync(join(here, ".worker-test-")); }
function remove(path) { assert.equal(dirname(path), here); rmSync(path, { recursive: true, force: true }); }
const info = (p) => ({ Id: p.id, Name: p.name, Image: p.image, RestartCount: p.restarts, Path: p.path, Args: p.args,
  State: p.state, HostConfig: p.budget, Config: { Entrypoint: p.entrypoint, Cmd: p.command, Env: p.env, Labels: { "run.corten.catalog": p.owner } },
  NetworkSettings: { Networks: Object.fromEntries(p.networks.map((n) => [n, {}])) }, Mounts: p.mounts });

test("wide producer reconciles the last missing kernel read with the final native exit", async () => {
  const f = workerRound(null, { wideGenerator: true }), prefix = "api/fastapi/p1-page", phase = "sat256";
  const readJson = (key) => f.reader.readJson(`${prefix}/${key}`);
  const subject = { app: "fastapi", source: "api", target: "page", phase, seconds: f.summary.options.duration, instance: readJson("container.json") };
  const key = `${phase}-boundary.json`, boundary = readJson(key), load = boundary.after.load;
  const { pid, observations } = boundary.loadLimits;
  for (const code of ["ENOENT", "ESRCH"]) {
    let reads = 0;
    const inspect = async (args) => {
      assert.deepEqual(args, ["inspect", "--format", "{{json .State}}", load.id]);
      return JSON.stringify({ Running: true, Status: "running", Pid: pid, StartedAt: load.state.StartedAt });
    };
    boundary.loadLimits = await collectLoadLimits(inspect, f.summary, subject, load.id, (id, livePid) => {
      assert.equal(id, load.id); assert.equal(livePid, pid);
      if (++reads === observations.length) throw Object.assign(new Error("load process finished"), { code });
      return observations[reads - 1];
    });
    assert.equal(reads, observations.length);
    assert.equal(verifyTimedPhase(f.summary, subject, { readJson: (name) => name === key ? boundary : readJson(name),
      readText: (name) => f.reader.readText(`${prefix}/${name}`) }).metrics.outcome, "passed");
  }
});

test("worker-aware producer retains native exit99, exact worker raw observations and secondary cleanup errors", async () => {
  const f = workerRound(failure), prefix = "api/fastapi/p1-page", phase = "sat256";
  const proof = f.reader.readJson(`${prefix}/${phase}-cpu-counters.json`), boundary = f.reader.readJson(`${prefix}/${phase}-boundary.json`);
  const worker = f.reader.readJson(`${prefix}/${phase}-workers.json`), now = Date.now;
  for (const broken of [false, true]) {
    const raw = scratch(); let started = false, reads = 0, removed = false, clock = proof.startedAt;
    Date.now = () => clock;
    const context = { summary: f.summary, raw, cpus: f.summary.measurement.cpus, k6Image: "synthetic", mount: [], owned: async () => {},
      upstreamControl: async (value) => {
        if (value?.observation === "begin") return { processes: worker.processes.map(({ identity }) => ({ identity })) };
        if (value?.observation === "end") { if (broken) throw new Error("worker observation lost"); return { processes: worker.processes }; }
        return value === undefined ? worker.after : worker.before;
      },
      inspect: async (name) => info(boundary[started ? "after" : "before"][name.endsWith("-k6") ? "load" : name.endsWith("-upstream") ? "upstream" : "runtime"]),
      cpu: async () => ({ ids: proof.ids, values: ++reads === 1 ? proof.before : proof.after }),
      sampleStats: () => ({ stop: async () => {
        for (const suffix of ["-stats.log", "-stats.log.json"]) writeFileSync(join(raw, phase + suffix), f.reader.readText(`${prefix}/${phase}${suffix}`));
        if (broken) throw new Error("sampler incomplete");
      } }),
      docker: async (args) => {
        if (args[0] === "start") {
          started = true; clock = proof.finishedAt; writeFileSync(join(raw, `${phase}.log`), "synthetic native exit99\n");
          throw Object.assign(new Error("exit99"), { exit: boundary.exit });
        }
        assert.equal(args[0], "cp"); writeFileSync(join(raw, `${phase}.json`), f.reader.readText(`${prefix}/${phase}.json`));
      },
      remove: async () => { removed = true; if (broken) throw new Error("cleanup failed"); },
    };
    const subject = { app: "fastapi", source: "api", target: "page", phase, seconds: f.summary.options.duration,
      instance: f.reader.readJson(`${prefix}/container.json`) };
    try {
      if (broken) {
        await assert.rejects(collectTimedPhase(context, subject), /apparatus failed/);
        const saved = JSON.parse(readFileSync(join(raw, `${phase}-boundary.json`)));
        assert.equal(saved.exit.code, 99);
        for (const stage of ["sampler stop", "worker sampler stop", "load cleanup"]) assert.ok(saved.errors.some((e) => e.stage === stage));
      } else {
        const { metrics: measured } = await collectTimedPhase(context, subject); assert.equal(measured.outcome, "failed"); assert.equal(measured.timeouts, 1);
        const observed = JSON.parse(readFileSync(join(raw, `${phase}-workers.json`))); assert.equal(observed.processes.length, 3);
      }
      assert.equal(removed, true);
    } finally { Date.now = now; remove(raw); }
  }
});

test("a k6 timeout and its stop end before the workers' own observation deadline", () => {
  // The deadline starts when the workers take "begin", up to one control timeout before
  // `docker start -a`. That command is stopped at its timeout and settles within the release
  // bound; "end" is sent at once, before the load-limit and sampler drains, and bounded by the
  // control timeout. Otherwise the deadline exits the upstream every later cell shares.
  const latestEndMs = workerControlTimeoutMs + loadTimeoutSlackSeconds * 1000 + releaseMs + workerControlTimeoutMs;
  assert.ok(observationSlackSeconds * 1000 > latestEndMs, `${observationSlackSeconds} s deadline before a ${latestEndMs} ms end`);
  assert.throws(() => parseArgs(["c1", "--duration", String(observationMaxSeconds + 1)], {}), /duration/);
  const runner = readFileSync(join(here, "run.mjs"), "utf8");
  assert.ok(runner.includes("signal: AbortSignal.timeout(workerControlTimeoutMs)"), "run.mjs no longer bounds worker control requests");
});

test("the timed phase begins the workers' observation after its CPU read and ends it before draining samplers", async () => {
  const f = workerRound(failure), prefix = "api/fastapi/p1-page", phase = "sat256", order = [];
  const proof = f.reader.readJson(`${prefix}/${phase}-cpu-counters.json`), boundary = f.reader.readJson(`${prefix}/${phase}-boundary.json`);
  const worker = f.reader.readJson(`${prefix}/${phase}-workers.json`), raw = scratch(), now = Date.now;
  let started = false, reads = 0, clock = proof.startedAt;
  Date.now = () => clock;
  const context = { summary: f.summary, raw, cpus: f.summary.measurement.cpus, k6Image: "synthetic", mount: [], owned: async () => {},
    upstreamControl: async (value) => {
      if (value?.observation) order.push(value.observation);
      if (value?.observation === "begin") return { processes: worker.processes.map(({ identity }) => ({ identity })) };
      if (value?.observation === "end") return { processes: worker.processes };
      return value === undefined ? worker.after : worker.before;
    },
    inspect: async (name) => info(boundary[started ? "after" : "before"][name.endsWith("-k6") ? "load" : name.endsWith("-upstream") ? "upstream" : "runtime"]),
    cpu: async () => { order.push(++reads === 1 ? "CPU before" : "CPU after"); return { ids: proof.ids, values: reads === 1 ? proof.before : proof.after }; },
    sampleStats: () => ({ stop: async () => {
      order.push("sampler drained");
      for (const suffix of ["-stats.log", "-stats.log.json"]) writeFileSync(join(raw, phase + suffix), f.reader.readText(`${prefix}/${phase}${suffix}`));
    } }),
    docker: async (args) => {
      if (args[0] === "start") {
        order.push("k6 settled"); started = true; clock = proof.finishedAt; writeFileSync(join(raw, `${phase}.log`), "synthetic native exit99\n");
        throw Object.assign(new Error("exit99"), { exit: boundary.exit });
      }
      writeFileSync(join(raw, `${phase}.json`), f.reader.readText(`${prefix}/${phase}.json`));
    },
    remove: async () => {},
  };
  const subject = { app: "fastapi", source: "api", target: "page", phase, seconds: f.summary.options.duration,
    instance: f.reader.readJson(`${prefix}/container.json`) };
  try { await collectTimedPhase(context, subject); }
  finally { Date.now = now; remove(raw); }
  assert.deepEqual(order, ["CPU before", "begin", "k6 settled", "end", "sampler drained", "CPU after"]);
});
