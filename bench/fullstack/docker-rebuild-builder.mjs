import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { constants } from "node:os";

/** The client did not acknowledge command completion. A descendant can still hold its pipes. */
export class RebuildCommandUnsettled extends Error {
  /** @param {string} message @param {ErrorOptions} [options] @param {string} [buildOutcome] */
  constructor(message, options, buildOutcome) {
    super(message, options);
    this.buildOutcome = buildOutcome;
  }
}

/** @param {string} command @param {string[]} args @param {number} timeout */
export function runRebuildCommand(command, args, timeout, env = process.env) {
  const result = spawnSync(command, args, { env, encoding: "utf8", maxBuffer: 256 * 2 ** 20, timeout, killSignal: "SIGKILL" });
  const { error, status, signal, stdout, stderr } = result;
  // The client can exit zero while its descendant still holds an output pipe.
  if (error || status !== 0 || signal) {
    // Docker can force-stop the Buildx plugin and exit 1 without waiting for it. A failed
    // build command gives no acknowledgement that daemon work stopped, regardless of status.
    if (args[0] === "buildx" && args[1] === "build") {
      const code = /** @type {NodeJS.ErrnoException | undefined} */ (error)?.code;
      const outcome = code === "ETIMEDOUT" ? "client timeout" : code === "ENOBUFS" ? "client output limit" :
        error ? "client error" : signal && Object.hasOwn(constants.signals, signal) ? `client signal ${signal}` :
          Number.isInteger(status) ? `client exit ${status}` : "client outcome unavailable";
      throw new RebuildCommandUnsettled(`Buildx build: ${outcome}`, { cause: error }, outcome);
    }
    const outcome = error?.message ?? (signal ? `terminated by ${signal}` : `exit ${status}`);
    const tail = ((stdout ?? "") + (stderr ?? "")).trim().slice(-3000);
    const Failure = error || signal || status === null ? RebuildCommandUnsettled : Error;
    throw new Failure(`${command} ${args.slice(0, 3).join(" ")}: ${outcome}${tail ? `\n${tail}` : ""}`, { cause: error });
  }
  return { stdout, stderr };
}

/** @typedef {(args: string[], timeout?: number) => string} Docker */

/** The caller must retain its pending marker and scratch and stop later builds. */
export class RebuildCustodyError extends AggregateError {}

export class UnsupportedRebuildEndpoint extends Error {}

/** @param {string[]} args @param {{stdout: string, stderr: string}} output */
export function rebuildDockerOutput([kind, action], { stdout, stderr }) {
  if (kind === "buildx" && action === "build") return stdout + stderr;
  if ((kind === "container" || kind === "volume") && (action === "ls" || action === "inspect") && stderr.trim()) {
    throw new Error("Docker resource query returned warnings");
  }
  return stdout;
}

const ownerKey = "org.corten.rebuild.owner";
const ownerEnv = "CORTEN_REBUILD_OWNER";
const fullId = /^[0-9a-f]{64}$/;
const rows = (/** @type {string} */ output) => output.trim().split(/\r?\n/).filter(Boolean);
const resourceTimeout = 30_000;

/** Capture the effective local socket, not a context name whose target or selection may change. */
export function pinRebuildDocker() {
  const { stdout, stderr } = runRebuildCommand("docker",
    ["context", "inspect", "--format", '{{(index .Endpoints "docker").Host}}'], resourceTimeout);
  const endpoint = stdout.trim();
  if (stderr.trim() || !/^(?:unix:\/\/\/|npipe:\/\/\/\/\.\/pipe\/)[^\x00-\x1f\x7f]+$/.test(endpoint)) {
    throw new UnsupportedRebuildEndpoint("Docker rebuild needs a confirmed local Unix socket or Windows named pipe");
  }
  const env = Object.fromEntries(Object.entries(process.env).filter(([key]) =>
    !["DOCKER_CONTEXT", "DOCKER_HOST", "DOCKER_TLS", "DOCKER_TLS_VERIFY", "DOCKER_CERT_PATH", "BUILDX_CONFIG"].includes(key.toUpperCase())));
  env.DOCKER_HOST = endpoint;
  const readId = () => {
    const { stdout, stderr } = runRebuildCommand("docker", ["info", "--format", "{{.ID}}"], resourceTimeout, env);
    const id = stdout.trim();
    if (stderr.trim() || !/^[a-z0-9:-]{5,128}$/i.test(id)) throw new Error("Docker Engine identity unavailable");
    return id;
  };
  const id = readId();
  return { endpoint, id, env, verify() {
    try { assert.ok(readId() === id); }
    catch (cause) { throw new RebuildCustodyError([cause], "Docker rebuild Engine identity changed or is unconfirmed", { cause }); }
  } };
}

/** @param {Docker} docker @param {string[]} args */
const resource = (docker, args) => {
  try { return docker(args, resourceTimeout); }
  catch (cause) { throw new Error(`builder ${args[0]} ${args[1]} unconfirmed`, { cause }); }
};
const inspect = (/** @type {Docker} */ docker, /** @type {string} */ kind, /** @type {string} */ key) => {
  const output = resource(docker, [kind, "inspect", "--format", "{{json .}}", key]);
  try { return JSON.parse(output); } catch { throw new Error(`invalid builder ${kind} inspection`); }
};

/** Use a private Buildx store. Never ask Buildx to delete by daemon name.
 * @template T
 * @param {Docker} docker
 * @param {{endpoint: string, verify: () => void}} daemon
 * @param {string} cores
 * @param {number} memoryCap
 * @param {(plan: {name: string, container: string, volume: string, token: string}) => void} savePlan
 * @param {(builder: {name: string, id: string, verify: () => void}) => T} run */
export function withRebuildBuilder(docker, daemon, cores, memoryCap, savePlan, run) {
  const token = randomUUID(), name = `bb-dr-${token}`;
  const container = `buildx_buildkit_${name}0`, volume = `${container}_state`;
  const namedContainer = () => {
    const found = rows(resource(docker, ["container", "ls", "--all", "--no-trunc", "--filter", `name=^/${container}$`, "--format", "{{.ID}}"]));
    assert.ok(found.length <= 1 && found.every((id) => fullId.test(id)), "uncertain builder container listing");
    return found[0];
  };
  const containerExists = (/** @type {string} */ id) => {
    const found = rows(resource(docker, ["container", "ls", "--all", "--no-trunc", "--filter", `id=${id}`, "--format", "{{.ID}}"]));
    assert.ok(found.length <= 1 && found.every((value) => value === id), "uncertain builder ID listing");
    return found.length !== 0;
  };
  // Docker CLI listings do not expose all Engine volume-driver warnings. Only local-driver
  // state is in scope; a returned name never proves ownership without an exact inspection.
  const volumeExists = () => {
    const found = rows(resource(docker, ["volume", "ls", "--filter", `name=^${volume}$`, "--format", "{{.Name}}"]));
    assert.ok(found.length <= 1 && found.every((value) => value === volume), "uncertain builder state listing");
    return found.length !== 0;
  };
  const ownedVolume = () => {
    const info = inspect(docker, "volume", volume);
    assert.ok(info?.Name === volume && info.Driver === "local" && info.Scope === "local" &&
      info.Labels?.[ownerKey] === token && typeof info.CreatedAt === "string" && info.CreatedAt.length > 0,
    "builder state volume ownership unconfirmed");
    return info.CreatedAt;
  };
  const ownedContainer = (/** @type {string} */ id, /** @type {boolean} */ running) => {
    const info = inspect(docker, "container", id);
    const marks = info?.Config?.Env;
    const mounts = info?.Mounts;
    assert.ok(info?.Id === id && info.Name === `/${container}` && Array.isArray(marks) &&
      marks.filter((value) => typeof value === "string" && value.startsWith(`${ownerEnv}=`)).length === 1 && marks.includes(`${ownerEnv}=${token}`) &&
      Array.isArray(mounts) && mounts.filter((mount) => mount?.Destination === "/var/lib/buildkit").length === 1 &&
      mounts.some((mount) => mount?.Destination === "/var/lib/buildkit" && mount.Type === "volume" && mount.Name === volume) &&
      (!running || info.State?.Running === true), "builder container ownership unconfirmed");
    return info.State?.StartedAt;
  };

  try {
    daemon.verify();
    assert.ok(!namedContainer() && !volumeExists(), "builder resources already exist");
  } catch (cause) {
    throw new Error("builder preflight refused before registration", { cause });
  }
  try {
    savePlan({ name, container, volume, token });
  } catch (cause) {
    throw new RebuildCustodyError([cause], `BuildKit builder ${name}: builder note save unconfirmed; no registration attempted`, { cause });
  }
  try {
    daemon.verify();
  } catch (cause) {
    throw new Error("builder Engine could not be confirmed before registration", { cause });
  }
  try {
    docker(["buildx", "create", "--name", name, "--driver", "docker-container",
      "--driver-opt", `cpuset-cpus=${cores}`, "--driver-opt", `memory=${memoryCap}`, "--driver-opt", `env.${ownerEnv}=${token}`, daemon.endpoint]);
  } catch (cause) {
    throw new RebuildCustodyError([cause], `BuildKit builder ${name}: creation unconfirmed; no removal attempted`, { cause });
  }

  let failure, id, createdAt, startedAt;
  try {
    try {
      daemon.verify();
      resource(docker, ["volume", "create", "--driver", "local", "--label", `${ownerKey}=${token}`, volume]);
      createdAt = ownedVolume();
      // Creating the volume takes a daemon round trip. Recheck the Engine and the name just
      // before bootstrap. Docker has no conditional create, so a container that takes the name
      // after this check reaches the ownership check below, which refuses and keeps custody.
      daemon.verify();
      assert.ok(!namedContainer(), "builder container name taken before bootstrap");
      docker(["buildx", "inspect", "--bootstrap", name]);
      const found = namedContainer();
      assert.ok(found, "builder did not produce its named container");
      startedAt = ownedContainer(found, true);
      assert.ok(ownedVolume() === createdAt, "builder state volume changed");
      id = found;
    } catch (cause) {
      throw new RebuildCustodyError([cause], `BuildKit builder ${name}: bootstrap or ownership unconfirmed; daemon resources retained`, { cause });
    }
    assert.ok(typeof startedAt === "string" && /^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d{1,9})?Z$/.test(startedAt) &&
      Number.isFinite(Date.parse(startedAt)), "builder start time unavailable");
    return run({ name, id, verify() {
      daemon.verify();
      assert.ok(namedContainer() === id, "builder container changed");
      assert.ok(ownedContainer(id, true) === startedAt, "builder start changed during the diagnostic");
      assert.ok(ownedVolume() === createdAt, "builder state volume changed");
    } });
  } catch (error) {
    failure = { error };
    throw error;
  } finally {
    // An unacknowledged bootstrap or measured build can finish late. Buildx can bootstrap
    // again during a build, so even a verified ID and empty post-remove list would not
    // establish that deleting resources and releasing custody are safe.
    if (id && !(failure?.error instanceof RebuildCustodyError)) try {
      daemon.verify();
      const current = namedContainer();
      if (current) {
        assert.ok(current === id, "builder container changed");
        ownedContainer(id, false);
        assert.ok(ownedVolume() === createdAt, "builder state volume changed");
        resource(docker, ["container", "rm", "--force", "--volumes", id]);
      }
      assert.ok(!containerExists(id) && !namedContainer(), "builder container removal unconfirmed");
      daemon.verify();
      if (volumeExists()) {
        assert.ok(ownedVolume() === createdAt, "builder state volume changed");
        // Docker volumes have no ID or conditional remove. Use the fresh ownership check and
        // never force removal: a mount acquired in the meantime makes the daemon refuse it.
        resource(docker, ["volume", "rm", volume]);
      }
      assert.ok(!volumeExists(), "builder state removal unconfirmed");
      daemon.verify();
    } catch (cause) {
      const cleanup = new Error(`BuildKit builder ${name}: removal unconfirmed`, { cause });
      if (!failure) throw new RebuildCustodyError([cleanup], cleanup.message, { cause });
      const reason = failure.error instanceof Error ? failure.error.message : String(failure.error);
      throw new RebuildCustodyError([failure.error, cleanup], `${reason}; ${cleanup.message}`, { cause: failure.error });
    }
  }
}
