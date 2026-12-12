import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

export const liveWorkloadEndFile = "live-workload-end.json";

export const liveWorkloadEndSchema = "benchmark-live-workload-end/v2";

export function processIdentity(stat) {
  const match = /^(\d+) \((.*)\) ([A-Za-z]) (.*)$/.exec(stat.trim());
  assert.ok(match); const rest = match[4].split(" ");
  assert.match(rest[18] ?? "", /^\d+$/);
  return { pid: Number(match[1]), startTicks: rest[18], comm: match[2] };
}

const uptime = () => readFileSync("/proc/uptime", "utf8");

const bootId = () => readFileSync("/proc/sys/kernel/random/boot_id", "utf8").trim();

const t = (value) => {
  if (typeof value !== "string") return null;
  const match = /^(\d{1,12})\.(\d{2}) \d{1,15}\.\d{2}\n$/.exec(value);
  return match && BigInt(match[1] + match[2]);
};

export function liveWorkloadClock() {
  try {
    const boot = bootId(), raw = uptime(), monoNs = String(process.hrtime.bigint());
    return t(raw) !== null ? { bootId: boot, uptime: raw, monoNs } : undefined;
  } catch { return undefined; }
}

export function processStat(stat) {
  if (typeof stat !== "string") return null;
  const match = /^([1-9]\d*) \(([\s\S]*)\) ([A-Za-z]) ((?:-?\d+ )*-?\d+)\n?$/.exec(stat);
  if (!match) return null;
  const fields = match[4].split(" "), pid = Number(match[1]);
  if (!Number.isSafeInteger(pid) || fields.length < 49 || !/^(0|[1-9]\d*)$/.test(fields[5])
    || !/^(0|[1-9]\d*)$/.test(fields[18])) return null;
  const flags = BigInt(fields[5]);
  if (flags > 0xffffffffn) return null;
  // Linux include/linux/sched.h PF_KTHREAD, exposed in /proc/PID/stat field 9.
  return { pid, parentPid: Number(fields[0]), startTicks: fields[18], kernelThread: (flags & 0x00200000n) !== 0n,
    comm: match[2], state: match[3] };
}
