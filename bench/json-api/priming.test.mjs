import assert from "node:assert/strict";
import test from "node:test";
import { descriptor, parseArgs, timingPlan } from "./contract.mjs";
import * as matrix from "./matrix.mjs";
import * as evidence from "./evidence.mjs";
import { life } from "./production.mjs";
import { workerControl } from "./test-fixtures.mjs";

test("prime each pair immediately before its first API case, never a fixture or a rejected matrix", async () => {
  const group = descriptor(), options = parseArgs(["j1", "--group", "json-api"]);
  for (const fault of ["none", "check-only", "unqualified", "load", "cleanup", "missing worker", "restart"]) {
    const calls = [], previous = { end: 0, lives: {}, reads: {}, workers: {} };
    const upstreams = {}, controls = {}, summary = { runId: "j1", tools: { k6: { imageId: "image" } }, untimedPriming: {} };
    for (const payload of group.payloads) {
      upstreams[payload] = { name: payload, url: "http://local" };
      controls[payload] = workerControl({ epoch: 7 });
      previous.workers[payload] = { control: controls[payload], samples: ["prior"] };
      previous.lives[payload] = life({ Id: payload, State: {} });
    }
    const io = {
      async prepare() {}, async check() { return fault !== "unqualified"; }, async gate(ok) { calls.push(ok); },
      async measure(item) {
        calls.push(item);
        previous.reads[item.profile.payload] = {};
      },
      failure() { calls.push("case failure"); },
      prime: payload => matrix.primeUpstream(payload, {
        summary, previous, upstreams, active: new Set(), network: "net", loadArgs: ["--cpus", "20"], mount: ["-v", "bench:/bench:ro"],
        async upstreamSnapshot(p) { return { upstreamControl: controls[p] }; },
        async inspect(name) { return { Id: fault === "restart" && name === "marketplace-v2" ? "other" : name, State: {} }; },
        async own(args, name, opts) {
          calls.push(["prime", payload]);
          assert.equal(name, "j1-prime");
          assert.deepEqual(args, ["run", "--network", "net", "--cpus", "20", "--memory", "2g", "-v", "bench:/bench:ro",
            "image", "run", "--quiet", "--no-usage-report", "-e", "DURATION=5s", "-e", `BASE=http://${payload}:8080`,
            "-e", "VUS=64", "-e", "MODE=prime", "-e", `PAYLOAD=${payload}`, "/bench/json-api/load.js"]);
          assert.deepEqual(opts, { observeExit: true });
          if (fault === "load") throw Error("k6 failed");
          const c = controls[payload] = workerControl({ epoch: 7, requests: { key: 3 }, completed: { 200: 3 } });
          if (fault !== "missing worker") {
            c.requests = { key: 5 };
            Object.assign(c.workers[1], { requests: { key: 2 }, completed: { 200: 2 } });
          }
          return { exit: { code: payload === "catalog-v1" ? 99 : 0 } };
        },
        async remove(name) { calls.push(["remove", name]); if (fault === "cleanup") throw Error("cleanup failed"); },
        cleanupFailure: () => () => {},
        async request(url, init) {
          calls.push(["reset", url, init.method, init.body]);
          controls[payload] = workerControl({ epoch: 8 });
          return Response.json(controls[payload]);
        },
      }),
    };
    const run = matrix.executeMatrix({ ...options, checkOnly: fault === "check-only" }, io);
    if (["check-only", "unqualified"].includes(fault)) {
      await run; assert.deepEqual(calls, [fault === "check-only"]); continue;
    }
    const expected = [true];
    for (const item of timingPlan(options)) {
      const { payload, source } = item.profile;
      if (source === "api" && item.pass === 1 && item.app === group.apps[0]) {
        expected.push(["prime", payload], ["remove", "j1-prime"]);
        if (["load", "cleanup"].includes(fault)) break;
        expected.push(["reset", `http://local/__${payload.split("-")[0]}/control`, "POST", "{}"]);
        if (fault === "missing worker" || (fault === "restart" && payload === "marketplace-v2")) break;
      }
      expected.push(item);
    }
    if (fault === "none") await run;
    else await assert.rejects(run, /k6 failed|cleanup failed|each upstream worker|upstream replaced/);
    assert.deepEqual(calls, expected);
    if (fault !== "none") {
      const failed = fault === "restart" ? "marketplace-v2" : "catalog-v1";
      assert.ok(!Object.hasOwn(previous.reads, failed));
      evidence.verifyTerminalReads(previous, { ...previous.reads, [failed]: { key: 5 } });
      if (failed === "marketplace-v2") assert.throws(() => evidence.verifyTerminalReads(previous, {}), /upstream reads after/);
      continue;
    }
    for (const payload of group.payloads) {
      assert.deepEqual(summary.untimedPriming[payload], { seconds: 5, vus: 64, workerReads: [3, 2], k6ExitCode: payload === "catalog-v1" ? 99 : 0 });
      assert.deepEqual(previous.workers[payload], { control: workerControl({ epoch: 8 }), samples: ["prior"] });
    }
    assert.ok(previous.end > 0);
    assert.throws(() => evidence.verifyTerminalReads(previous, {}), /upstream reads after/);
  }
});
