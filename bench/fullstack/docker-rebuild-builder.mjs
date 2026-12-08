import { randomUUID } from "node:crypto";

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
