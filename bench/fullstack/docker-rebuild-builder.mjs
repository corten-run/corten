import { spawnSync } from "node:child_process";
import { randomUUID } from "node:crypto";

/** @param {string} command @param {string[]} args @param {number} timeout */
export function runRebuildCommand(command, args, timeout) {
  const result = spawnSync(command, args, { encoding: "utf8", maxBuffer: 256 * 2 ** 20, timeout, killSignal: "SIGKILL" });
  const { error, status, signal, stdout, stderr } = result;
  // The client can exit zero while its descendant still holds an output pipe.
  if (error || status !== 0 || signal) {
    const outcome = error?.message ?? (signal ? `terminated by ${signal}` : `exit ${status}`);
    const tail = ((stdout ?? "") + (stderr ?? "")).trim().slice(-3000);
    throw new Error(`${command} ${args.slice(0, 3).join(" ")}: ${outcome}${tail ? `\n${tail}` : ""}`, { cause: error });
  }
  return { stdout, stderr };
}

/** Bootstrap and remove only a builder whose creation this invocation confirmed.
 * @template T
 * @param {(args: string[]) => unknown} docker
 * @param {string} cores
 * @param {number} memoryCap
 * @param {(name: string) => T} run */
export function withRebuildBuilder(docker, cores, memoryCap, run) {
  const name = `bb-dr-${randomUUID()}`;
  try {
    docker(["buildx", "create", "--name", name, "--driver", "docker-container",
      "--driver-opt", `cpuset-cpus=${cores}`, "--driver-opt", `memory=${memoryCap}`]);
  } catch (cause) {
    throw new Error(`BuildKit builder ${name}: creation unconfirmed; no removal attempted`, { cause });
  }

  let failure;
  try {
    try {
      docker(["buildx", "inspect", "--bootstrap", name]);
    } catch (cause) {
      throw new Error(`BuildKit builder ${name}: bootstrap failed`, { cause });
    }
    return run(name);
  } catch (error) {
    failure = { error };
    throw error;
  } finally {
    try {
      docker(["buildx", "rm", "-f", name]);
    } catch (cause) {
      const cleanup = new Error(`BuildKit builder ${name}: removal unconfirmed`, { cause });
      if (!failure) throw cleanup;
      const reason = failure.error instanceof Error ? failure.error.message : String(failure.error);
      throw new AggregateError([failure.error, cleanup], `${reason}; ${cleanup.message}`, { cause: failure.error });
    }
  }
}
