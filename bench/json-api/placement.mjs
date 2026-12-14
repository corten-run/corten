// Opt-in generator placements selected by JSON_API_LOAD_LAYOUT and recorded for replay.
import assert from "node:assert/strict";
import { isDeepStrictEqual } from "node:util";
import { verifyNativePartition } from "../workloads/native-cpus.mjs";
import { cpuSettings, upstreamWorkerCount } from "./contract.mjs";

const jsonPlacement = (logicalCpus, loadQuota, loadPins) => Object.freeze({
  host: Object.freeze({ size: `c-${logicalCpus}` }),
  loadLayout: `json-c${logicalCpus}-generator-v1`,
  logicalCpus, loadQuota,
  cpuEnv: Object.freeze({ JSON_API_APP_CPUS: "1", JSON_API_API_CPUS: "2-3", JSON_API_LOAD_CPUS: loadPins }),
});
const defaultWidePlacement = jsonPlacement(16, 12, "4-15");
const jsonPlacements = [defaultWidePlacement, jsonPlacement(32, 20, "4-23")];
const placementFor = (loadLayout) => jsonPlacements.find((placement) => placement.loadLayout === loadLayout);

export const layoutKey = "JSON_API_LOAD_LAYOUT";
const definition = (layout) => placementFor(layout);
export const placementEnv = ({ cpuEnv, loadLayout }) => ({ ...cpuEnv, [layoutKey]: loadLayout });
export const c16Layout = defaultWidePlacement.loadLayout;
export const c16Env = Object.freeze(placementEnv(defaultWidePlacement));
export const c16Host = Object.freeze({ size: defaultWidePlacement.host.size, logicalCpus: defaultWidePlacement.logicalCpus });
const roles = ["app", "api", "load"];
// Two generator-side participants, recorded beside the layout. The untimed cold probe keeps
// its default placement, CPUs 4-7 at quota 4, as catalog's c16-generator-v1 does. The load
// resource sampler accounts for every assigned generator CPU at k6's quota.
const budget = ({ quota, cpuset }) => ({ quota, cpuset });
const coldProbeBudget = Object.freeze(budget(cpuSettings({ JSON_API_LOAD_CPUS: "4-7" }).load));

// Without JSON_API_LOAD_LAYOUT this is exactly contract.mjs cpuSettings(env).
export function placementCpus(env) {
  const layout = env[layoutKey];
  if (layout === undefined) return cpuSettings(env);
  const setting = definition(layout);
  assert.ok(setting, `${layoutKey}: unknown JSON API placement`);
  for (const [key, pins] of Object.entries(setting.cpuEnv)) {
    assert.equal(env[key], pins, `${layout} requires ${key}=${pins}`);
  }
  const cpus = cpuSettings(env);
  const quota = setting.loadQuota;
  cpus.load = { ...cpus.load, quota, args: ["--cpus", String(quota), "--cpuset-cpus", cpus.load.cpuset] };
  return cpus;
}

// CPU indices a cpuset names; cpuSettings has already checked its syntax and duplicates.
const cpusetIndices = (cpuset) => cpuset.split(",").flatMap((part) => {
  const [first, last = first] = part.split("-").map(Number);
  return Array.from({ length: last - first + 1 }, (_, i) => first + i);
});

// Each fixed upstream worker needs a CPU of its own. Two workers sharing one CPU each sit
// near 50% of a core, so they pass every per-process and container bound while the CPU is
// saturated. Unpinned, the quota spreads over the host's CPUs, which must be enough.
function requireUpstreamWorkerCpus(api, logicalCpus) {
  if (api.cpuset === null) {
    assert.ok(Number.isSafeInteger(logicalCpus) && logicalCpus >= upstreamWorkerCount,
      `the ${upstreamWorkerCount} upstream workers need at least ${upstreamWorkerCount} logical CPUs; this host has ${logicalCpus}`);
  } else assert.ok(cpusetIndices(api.cpuset).length >= upstreamWorkerCount,
    `JSON_API_API_CPUS must name at least ${upstreamWorkerCount} logical CPUs, one per upstream worker`);
}

// Runner side: refuses before any result folder or container exists. A pin must name CPUs
// this host has, and an opt-in layout also refuses on a host with too few CPUs.
// `hostCpus` counts every online CPU, not just the runner's own affinity: Docker pins
// containers to host CPUs, so a valid pin may lie outside a restricted runner.
export function runnerPlacement(env, logicalCpus, hostCpus = logicalCpus) {
  const cpus = placementCpus(env), loadLayout = env[layoutKey];
  const minimum = loadLayout === undefined ? undefined : definition(loadLayout).logicalCpus;
  if (minimum !== undefined) assert.ok(Number.isSafeInteger(logicalCpus) && logicalCpus >= minimum,
    `${loadLayout} needs ${minimum} logical CPUs; this host has ${logicalCpus}`);
  // This assumes the host's online CPUs are numbered 0..hostCpus-1, so the highest index named
  // must be below the count. A host with offline or sparse CPU numbers needs a pin checked by hand.
  for (const role of roles) {
    const cpuset = cpus[role].cpuset, key = `JSON_API_${role.toUpperCase()}_CPUS`;
    if (cpuset !== null) assert.ok(Number.isSafeInteger(hostCpus) && Math.max(...cpusetIndices(cpuset)) < hostCpus,
      `${key}=${cpuset} names a CPU this host does not have; it has ${hostCpus} logical CPUs`);
  }
  // Unpinned, the upstream container spreads over the host's CPUs, not the runner's own.
  requireUpstreamWorkerCpus(cpus.api, hostCpus);
  if (loadLayout === undefined) return { cpus };
  verifyNativePartition(Object.fromEntries(roles.map((role) => [role, cpus[role].cpuset])), roles, logicalCpus);
  return { loadLayout, cpus, generatorPlacement: generatorPlacement(cpus) };
}

function generatorPlacement(cpus) {
  return { coldProbe: { ...coldProbeBudget }, loadSampler: budget(cpus.load) };
}
export const c16Generator = Object.freeze(generatorPlacement(placementCpus(c16Env)));

export function describePlacement(layout) {
  const setting = definition(layout);
  if (!setting) return;
  return { logicalCpus: setting.logicalCpus, ...generatorPlacement(placementCpus(placementEnv(setting))) };
}

// Docker arguments for the cold probe: the default load set, or 4-7 under either layout.
export function coldProbeCpus(measurement) {
  const { placement, cpus } = recordedPlacement(measurement);
  return placement === "default" ? cpus.load : cpuSettings({ JSON_API_LOAD_CPUS: coldProbeBudget.cpuset }).load;
}

// The quota and CPU set the load resource sampler accounts for: all of k6's assigned CPUs.
export function loadSamplerCpus(measurement) {
  return budget(recordedPlacement(measurement).cpus.load);
}

// Reader side: a result says its placement by an explicit marker, never by quota alone.
export function recordedPlacement(measurement) {
  const { loadLayout, cpus, generatorPlacement: recorded } = measurement ?? {};
  const env = Object.fromEntries(roles.map((role) => [`JSON_API_${role.toUpperCase()}_CPUS`, cpus?.[role]?.cpuset]));
  if (loadLayout !== undefined) {
    assert.ok(definition(loadLayout), "unknown recorded JSON API placement");
    env[layoutKey] = loadLayout;
  }
  const expected = placementCpus(env);
  assert.ok(isDeepStrictEqual(cpus, expected), "recorded CPU quotas or placement differ from the recorded layout");
  // The default never records the field, so its saved bytes do not change; the layout always does.
  if (loadLayout === undefined) assert.ok(!Object.hasOwn(measurement, "generatorPlacement"), "generator placement without a load layout");
  else assert.ok(isDeepStrictEqual(recorded, generatorPlacement(expected)), "recorded cold probe or load sampler placement differs from the recorded layout");
  return { placement: loadLayout ?? "default", cpus: expected,
    ...(loadLayout === undefined ? {} : { generatorPlacement: generatorPlacement(expected) }) };
}
