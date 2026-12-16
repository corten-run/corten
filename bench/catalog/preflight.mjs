// One fixed qualification attempt, using the unchanged native warmup/sat256 recipe.
import assert from "node:assert/strict";
import { workerHeadroom } from "./apparatus.mjs";
import { cpuSettings } from "./contract.mjs";

export const preflightCases = ["fixture", "api"].map((source) => ({ app: "corten", source, target: "page" }));
export function admission(summary, observed) {
  assert.equal(observed.metrics.outcome, "passed", "apparatus preflight request/drop failure");
  const { cpus, loadLayout } = summary.measurement;
  const env = Object.fromEntries(["app", "api", "load"].map(role => [`CATALOG_${role.toUpperCase()}_CPUS`, cpus[role].cpuset]));
  const { load } = cpuSettings(env, loadLayout);
  assert.equal(cpus.load.quota, load.quota, "preflight generator quota differs from layout");
  assert.ok(observed.resources[`${summary.runId}-k6`].cpuMaxPct < load.quota * 80, "preflight generator has no headroom");
  workerHeadroom(observed.workerPeaks, observed.resources[`${summary.runId}-upstream`].cpuMaxPct);
}
