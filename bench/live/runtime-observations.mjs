import assert from "node:assert/strict";
import { runtimeImageId, validRuntimeObservation } from "../catalog/apparatus.mjs";
import { observeRuntime } from "../catalog/runtime-version.mjs";

const schema = "native-live-runtime-observations/v1";
export const liveRuntimeSources = Object.freeze([
  "bench/live/runtime-observations.mjs", "bench/catalog/runtime-version.mjs", "bench/catalog/apparatus.mjs",
]);
const exact = (value, keys) => value && typeof value === "object" && !Array.isArray(value)
  && Object.keys(value).length === keys.length && keys.every((key) => Object.hasOwn(value, key));
const containerIdentity = (id) => typeof id === "string" && /^[0-9a-f]{64}$/.test(id);

export async function observeLiveRuntime(app, { imageId, containerId }, { inspect, exec }) {
  const observation = await observeRuntime(({ image, argv, timeout, maxStdoutBytes }) => {
    const unbound = () => Object.assign(new Error("Live runtime image is not bound"), { code: "CATALOG_PROBE_UNBOUND" });
    if (!containerIdentity(containerId)) throw unbound();
    const bound = () => {
      let info;
      try { info = inspect(containerId); } catch {}
      if (info?.Id !== containerId || info.Image !== image || info.State?.Running !== true) throw unbound();
    };
    bound();
    const command = app === "phoenix" ? ["/app/bin/native_live", ...argv.slice(1)] : argv;
    const result = exec(["exec", containerId, ...command], { timeout, maxBuffer: maxStdoutBytes, killSignal: "SIGKILL" });
    if (result.error?.code === "ETIMEDOUT") throw { exit: { expired: true } };
    if (result.error?.code === "ENOBUFS") throw { code: "CATALOG_STDOUT_LIMIT" };
    if (result.error || result.signal !== null || result.status !== 0 || typeof result.stdout !== "string")
      throw new Error("Live runtime command failed");
    if (Buffer.byteLength(result.stdout) > maxStdoutBytes) throw { code: "CATALOG_STDOUT_LIMIT" };
    bound();
    return result.stdout.trim();
  }, { app, image: imageId });
  return { imageId, containerId, observation };
}

export function liveRuntimeReceipt({ group, round, commit, runtimeObservationSources: sources }, apps) {
  return { schema, group, round, commit, sources, apps };
}

export function verifyLiveRuntimeReceipt(receipt, plan, expected) {
  assert.ok(exact(receipt, ["schema", "group", "round", "commit", "sources", "apps"]) && receipt.schema === schema
    && receipt.group === plan.group && receipt.round === plan.round && receipt.commit === plan.commit
    && exact(receipt.apps, [...expected.keys()]), "Live runtime observation round or inventory differs");
  assert.ok(exact(plan.runtimeObservationSources, liveRuntimeSources) && exact(receipt.sources, liveRuntimeSources)
    && liveRuntimeSources.every((path) => typeof receipt.sources[path] === "string" && /^[0-9a-f]{64}$/.test(receipt.sources[path])
      && receipt.sources[path] === plan.runtimeObservationSources[path]), "Live runtime observation sources differ");
  for (const [app, { imageId, containerId, interrupted }] of expected) {
    const row = receipt.apps[app];
    assert.ok(exact(row, ["imageId", "containerId", "observation"]) && runtimeImageId(imageId)
      && containerIdentity(containerId) && row.imageId === imageId && row.containerId === containerId,
    "Live runtime observation image or container differs");
    const observation = row.observation;
    assert.ok(validRuntimeObservation(observation, app, imageId) || (interrupted && exact(observation, ["status", "reason"])
      && observation.status === "unavailable" && observation.reason === "capture-not-completed"),
    "Live runtime observation fields differ");
  }
  return receipt.apps;
}
