import assert from "node:assert/strict";
import { liveGroup } from "./registry.mjs";

export { liveGroup };

export const liveActorCpus = Object.freeze({ application: "1", browser: "4-7" });

export const liveApplication = Object.freeze({ cpu: 1, memoryBytes: 2 ** 30 });

export const hardeningActorCpus = Object.freeze({ application: "1", upstream: "2", proxy: "3", apparatus: "4-5", command: "6-7" });

export const hardeningCpuGate = "bench/hardening/cpu-gate.mjs";

export const hardeningGateMs = 6000;

export const hardeningRoleCpu = (role) => hardeningActorCpus[
  ["applicationDirect", "applicationEdge"].includes(role) ? "application" : role === "qualification" ? "apparatus" : role];

export function cpuRanges(cpus) {
  assert.match(cpus, /^(0|[1-9]\d*)(?:-(0|[1-9]\d*))?(?:,(0|[1-9]\d*)(?:-(0|[1-9]\d*))?)*\n?$/);
  const ranges = [];
  for (const range of cpus.trim().split(",")) {
    const [start, end = start] = range.split("-").map(Number), previous = ranges.at(-1);
    assert.ok(Number.isSafeInteger(start) && Number.isSafeInteger(end) && start > (previous?.[1] ?? -1) && end >= start);
    if (previous && start - previous[1] === 1) previous[1] = end;
    else ranges.push([start, end]);
  }
  return ranges;
}

export function cpuSetWithin(actual, cpuset) {
  const allowed = cpuRanges(cpuset);
  return cpuRanges(actual).every(([start, end]) => allowed.some(([first, last]) => start >= first && end <= last));
}

export function verifyNativePartition(cpus, roles, cpuCount = 4096) {
  assert.ok(cpus && roles.every((role) => typeof cpus[role] === "string" && cpus[role]), "native CPU partition absent");
  assert.deepEqual(Object.keys(cpus).sort(), [...roles].sort(), "unexpected native CPU role");
  const used = new Set();
  for (const role of roles) {
    assert.match(cpus[role], /^(?:0|[1-9]\d*)(?:-(?:0|[1-9]\d*))?(?:,(?:0|[1-9]\d*)(?:-(?:0|[1-9]\d*))?)*$/);
    let previous = -1;
    for (const part of cpus[role].split(",")) {
      const [first, last = first] = part.split("-").map(Number);
      assert.ok(Number.isSafeInteger(first) && first > previous && last >= first && last < cpuCount, "invalid native CPU range for the host");
      assert.ok(first > 0, "control CPU0 overlaps native CPUs");
      for (let cpu = first; cpu <= last; cpu++) {
        assert.ok(!used.has(cpu), "native CPU roles overlap"); used.add(cpu);
      }
      previous = last;
    }
  }
}
