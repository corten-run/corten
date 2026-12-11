import { observeRuntime } from "../catalog/runtime-version.mjs";
import { ownedResources, runClock } from "./alert-probe-run.mjs";
import { runtimeObservationsSchema } from "./raw-contract.mjs";

const runtimeOwner = "run.corten.marketplace.runtime";
const noProxy = ["HTTP", "HTTPS", "NO", "FTP", "ALL"].flatMap(prefix =>
  ["--env", `${prefix}_PROXY=`, "--env", `${prefix.toLowerCase()}_proxy=`]);
const unbound = () => Object.assign(new Error("Marketplace runtime probe container not bound"), { code: "CATALOG_PROBE_UNBOUND" });
const cleanupUnconfirmed = () => new Error("Marketplace runtime probe cleanup unconfirmed");

// Only call after the last timed pass. Docker output is private; retain just the normalized rows.
export async function captureRuntimeObservations(summary, docker, {
  stamp = () => new Date().toISOString(),
  clock = runClock({ total: summary.options.apps.length * 30 + 30, reserve: 30, now: () => performance.now() }),
} = {}) {
  const { commit, runId, options, apps } = summary;
  const startedAt = stamp();
  let owned, needsTeardown = false;
  async function settleProbes() {
    if (!needsTeardown) return;
    needsTeardown = false;
    if (!(await owned.teardown()).complete) throw cleanupUnconfirmed();
  }
  async function probe(app, { image, argv: [entrypoint, ...args], timeout, maxStdoutBytes }, created) {
    // Use a separate label from the timed runner's resources, including for the attempt scan.
    owned ??= ownedResources({ docker, runId, owner: runtimeOwner, clock, timeout: 5000,
      labels: ["--label", "agent.owner=codex", "--label", `agent.task=${runId}`],
      // Preserve the original thrown command for observeRuntime's classification, not its text.
      describe: () => "runtime probe cleanup unconfirmed" });
    needsTeardown = true;
    const id = await owned.container([
      "--pull=never", "--network=none", "--no-healthcheck", "--log-driver=none", "--cap-drop=ALL",
      // FrankenPHP carries this capability on the executable, including its version command.
      ...(entrypoint === "frankenphp" ? ["--cap-add=NET_BIND_SERVICE"] : []), "--security-opt=no-new-privileges",
      ...noProxy, "--cpus=1", "--memory=256m", "--pids-limit=256", "--entrypoint", entrypoint, image, ...args,
    ], `${runId}-runtime-${app}`);
    created(id);
    const before = await owned.inspect(id);
    if (before.Image !== image || before.State?.Status !== "created") throw unbound();
    const output = await owned.docker(["start", "-a", id], { timeout, maxStdoutBytes });
    const after = await owned.inspect(id);
    if (after.Image !== image || after.State?.Status !== "exited" || after.State.ExitCode !== 0) throw unbound();
    return output;
  }
  const rows = [];
  try {
    for (const app of options.apps) {
      const image = apps[app].imageId;
      let container;
      const observation = await observeRuntime((spec) => probe(app, spec, (id) => { container = id; }), { app, image });
      // An ordinary probe failure allows the next app; a probe not confirmed removed does not.
      if (container && !(await owned.remove(container))) throw cleanupUnconfirmed();
      // A create with no ID may still have made a container. Reconcile it by its attempt label
      // before allowing the next probe, using the same bounded cleanup as the final sweep.
      if (owned?.record.unacknowledged.some(({ outcome }) => outcome !== "removed")) await settleProbes();
      rows.push([app, { imageId: image, observation }]);
    }
  } finally {
    await settleProbes();
  }
  return { schema: runtimeObservationsSchema, commit, runId, startedAt, finishedAt: stamp(), apps: Object.fromEntries(rows) };
}
