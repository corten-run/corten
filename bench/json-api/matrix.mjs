import assert from "node:assert/strict";
import { descriptor, payloads, timingPlan } from "./contract.mjs";
import { verifyPriming } from "./evidence.mjs";
import { withPhaseCleanup } from "./phase.mjs";
import { life } from "./production.mjs";

export async function primeUpstream(payload, { summary, previous, upstreams, active, network, loadArgs, mount,
  upstreamSnapshot, inspect, own, remove, cleanupFailure, request = fetch }) {
  const upstream = upstreams[payload], k6 = `${summary.runId}-prime`, seconds = 5, vus = 64;
  assert.ok(!active.has(`${summary.runId}-app`), "app still present before priming");
  const before = (await upstreamSnapshot(payload)).upstreamControl;
  assert.deepEqual(before, previous.workers[payload].control, "upstream changed before priming");
  assert.deepEqual(before.requests, previous.reads[payload] ?? {}, "upstream reads before priming");
  const startedAt = Date.now();
  assert.ok(startedAt >= previous.end, "priming overlaps app teardown");
  // Once the primer starts, the old read baseline is no longer valid, even on failure.
  delete previous.reads[payload];
  // Observe k6's threshold exit (99) too. The workers' receipts decide whether both were primed.
  const { exit } = await withPhaseCleanup(() => own(["run", "--network", network, ...loadArgs, "--memory", "2g", ...mount,
    summary.tools.k6.imageId, "run", "--quiet", "--no-usage-report", "-e", `DURATION=${seconds}s`, "-e", `BASE=http://${upstream.name}:8080`,
    "-e", `VUS=${vus}`, "-e", "MODE=prime", "-e", `PAYLOAD=${payload}`, "/bench/json-api/load.js"], k6, { observeExit: true }),
    () => remove(k6), cleanupFailure(k6));
  const primed = (await upstreamSnapshot(payload)).upstreamControl;
  const response = await request(`${upstream.url}/__${payloads[payload].path}/control`, {
    method: "POST", headers: { "Content-Type": "application/json" }, body: "{}", redirect: "manual", signal: AbortSignal.timeout(5000) });
  assert.equal(response.status, 200);
  const reset = await response.json();
  const workerReads = verifyPriming(before, primed, reset);
  assert.deepEqual(life(await inspect(upstream.name)), previous.lives[payload], "upstream replaced during priming");
  assert.deepEqual((await upstreamSnapshot(payload)).upstreamControl, reset, "upstream changed after priming reset");
  const endedAt = Date.now();
  assert.ok(endedAt >= startedAt, "clock moved backwards during priming");
  previous.workers[payload].control = reset;
  previous.reads[payload] = reset.requests;
  previous.end = endedAt;
  summary.untimedPriming[payload] = { seconds, vus, workerReads, k6ExitCode: exit.code };
}

// All members stay selected even when a native build or endpoint is missing.
// Never time a successful subset of an unqualified group.
export async function executeMatrix(options, io, plan = timingPlan(options)) {
  assert.deepEqual(plan, timingPlan(options), "effective timing plan differs from deterministic registry plan");
  let qualified = true;
  for (const app of options.apps) for (const payload of descriptor().payloads) {
    try { await io.prepare(app, payload); } catch (error) { qualified = false; await io.failure(app, payload, "build/image", error); }
  }
  for (const profile of descriptor().cases) for (const app of options.apps) {
    try { qualified = (await io.check(app, profile)) && qualified; }
    catch (error) { qualified = false; await io.failure(app, profile.key, "JSON qualification", error); }
  }
  await io.gate(qualified);
  const primed = new Set();
  if (!options.checkOnly && qualified) for (const item of plan) {
    const { payload, source } = item.profile;
    if (source === "api" && !primed.has(payload)) {
      // A failed prime invalidates the pair for all apps, not just the first one.
      await io.prime(payload);
      primed.add(payload);
    }
    try { await io.measure(item); } catch (error) { await io.failure(item.app, item.profile.key, `timing pass ${item.pass}`, error); }
  }
  return qualified;
}
