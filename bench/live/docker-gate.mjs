import { execFileSync } from "node:child_process";
import { closeSync, constants, fstatSync, openSync } from "node:fs";

export const browserDockerGateEnv = "CORTEN_BROWSER_DOCKER_GATE";
export { containerState } from "../workloads/native-host.mjs";
export const browserDockerGateChildFd = 4;

export function browserDockerGateIdentity(fd) {
  if (process.platform === "linux") try {
    const info = fstatSync(fd, { bigint: true });
    if (info.isFile() && info.uid === BigInt(process.getuid()) && info.nlink === 1n
      && (info.mode & 0o7777n) === 0o600n) return `${info.dev}:${info.ino}`;
  } catch { /* Report only the fixed refusal. */ }
  throw new Error("Browser Docker gate anchor unavailable");
}

function reopenBrowserDockerGate({ fd, identity }) {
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

export function lockBrowserDocker(gate) {
  const fd = reopenBrowserDockerGate(gate);
  try {
    // flock exits after acquiring. The caller holds the lock until close.
    execFileSync("/usr/bin/flock", ["-x", "-E", "75", "-w", "2", "0"], {
      stdio: [fd, "ignore", "ignore"], timeout: 2250, killSignal: "SIGKILL",
    });
    return () => closeSync(fd);
  } catch (error) {
    closeSync(fd);
    if (error.status === 75 || error.code === "ETIMEDOUT") throw new Error("Browser Docker gate acquisition timed out");
    throw new Error("Browser Docker gate acquisition failed");
  }
}
