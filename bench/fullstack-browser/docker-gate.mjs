import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { closeSync, constants, fstatSync, openSync } from "node:fs";

export { browserDockerGateEnv } from "./docker-gate-channel.mjs";

const containerId = /^[a-f0-9]{64}$/;

export { containerState } from "../workloads/native-host.mjs";

const dockerZeroTime = "0001-01-01T00:00:00.000000000Z";

function dockerUtcTime(value) {
  const match = typeof value === "string" && /^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)(?:\.(\d{1,9}))?Z$/.exec(value);
  if (!match) return null;
  const time = `${match[1]}.${(match[2] ?? "").padEnd(9, "0")}Z`, at = Date.parse(time);
  // Date.parse normalizes an impossible calendar date (February 29 of a common
  // year becomes March 1); only a date that round-trips is evidence.
  return Number.isFinite(at) && new Date(at).toISOString().slice(0, 19) === match[1] ? time : null;
}

function stoppedDockerState(state, endedAt, earliest) {
  if ((state.Status !== "exited" && state.Status !== "removing") || state.Pid !== 0
    || ["Running", "Paused", "Restarting", "Dead"].some((key) => state[key] !== false)
    || typeof state.OOMKilled !== "boolean" || !Number.isSafeInteger(state.ExitCode) || state.ExitCode < 0) return false;
  const start = dockerUtcTime(state.StartedAt), finish = dockerUtcTime(state.FinishedAt);
  if (!start || !finish || start <= dockerZeroTime || finish < start) return false;
  // Docker's timestamps have nanoseconds, but the observation bounds have
  // milliseconds. A finish in the bound's last millisecond is still in it.
  const at = Date.parse(finish);
  return at >= earliest && at <= endedAt;
}

export function browserRemovalStopped({ restartCount, state }) {
  if (restartCount !== 0) return false;
  if (state.Status === "exited") return stoppedDockerState(state, Infinity, -Infinity);
  return state.Status === "created" && state.Pid === 0 && state.ExitCode === 0
    && ["Running", "Paused", "Restarting", "OOMKilled", "Dead"].every((key) => state[key] === false)
    && [state.StartedAt, state.FinishedAt].every((time) => /^0001-01-01T00:00:00(?:\.0+)?Z$/.test(time));
}

export const browserDockerGateChildFd = 4;

export function browserDockerGateIdentity(fd) {
  if (process.platform === "linux") try {
    const info = fstatSync(fd, { bigint: true });
    if (info.isFile() && info.uid === BigInt(process.getuid()) && info.nlink === 1n
      && (info.mode & 0o7777n) === 0o600n) return `${info.dev}:${info.ino}`;
  } catch { /* Report only the fixed refusal. */ }
  throw new Error("Browser Docker gate anchor unavailable");
}

export function reopenBrowserDockerGate({ fd, identity }) {
  let opened;
  try {
    // Reopen, not dup: independent open file descriptions must contend.
    if (!Number.isSafeInteger(fd) || fd < 3 || browserDockerGateIdentity(fd) !== identity) throw new Error();
    opened = openSync(`/proc/self/fd/${fd}`, constants.O_RDONLY | constants.O_NONBLOCK);
    if (browserDockerGateIdentity(opened) !== identity) throw new Error();
    return opened;
  } catch {
    if (opened !== undefined) closeSync(opened);
    throw new Error("Browser Docker gate anchor unavailable");
  }
}

class BrowserSampleDeadline extends Error {
  constructor(code, message = "Browser sample continuity deadline exceeded", options) {
    super(message, options);
    this.code = code;
  }
}

export function lockBrowserDocker(gate, removal = false, deadline, reserveMs = 0) {
  const fd = reopenBrowserDockerGate(gate);
  const timedOut = "Browser Docker gate acquisition timed out";
  const timeoutError = () => removal ? new Error(timedOut) : new BrowserSampleDeadline("deadline-lock-wait", timedOut);
  let acquired = false;
  try {
    const remaining = removal && deadline === undefined ? 2250 : deadline - performance.now();
    if (!Number.isFinite(remaining) || remaining < 1) throw timeoutError();
    const immediate = !removal && remaining - reserveMs < 1;
    const waitMs = Math.floor(remaining - (immediate ? 0 : reserveMs));
    const timing = immediate ? ["-n"] : ["-w", removal && deadline === undefined ? "2" : String(waitMs / 1000)];
    // flock exits after acquiring. The caller alone holds the lock until close.
    try {
      execFileSync("/usr/bin/flock", [removal ? "-x" : "-s", "-E", "75", ...timing, "0"], {
        stdio: [fd, "ignore", "ignore"], timeout: waitMs, killSignal: "SIGKILL",
      });
    } catch (error) {
      if (error.status === 75 || error.code === "ETIMEDOUT") throw timeoutError();
      throw new Error("Browser Docker gate acquisition failed");
    }
    if (deadline !== undefined && performance.now() >= deadline - (immediate ? 0 : reserveMs)) throw timeoutError();
    acquired = true;
    return () => closeSync(fd);
  } finally {
    if (!acquired) closeSync(fd);
  }
}
