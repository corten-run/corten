// The receipt records installed versions after load, not build inputs or host versions.
import assert from "node:assert/strict";
import { runtimeImageId, validRuntimeObservation } from "../catalog/apparatus.mjs";

export const runtimeObservationsFile = "runtime-observations.json";
export const runtimeObservationsSchema = "marketplace-runtime-observations/v1";

const exact = (value, keys) => value !== null && typeof value === "object" && !Array.isArray(value)
  && Object.keys(value).length === keys.length && keys.every(key => Object.hasOwn(value, key));

function milliseconds(value) {
  if (typeof value !== "string") return NaN;
  const ms = Date.parse(value);
  return Number.isFinite(ms) && new Date(ms).toISOString() === value ? ms : NaN;
}

export function verifyRuntimeObservations(receipt, summary, { lastRunEnd, cleanupStart }) {
  assert.ok(exact(receipt, ["schema", "commit", "runId", "startedAt", "finishedAt", "apps"])
    && receipt.schema === runtimeObservationsSchema && receipt.commit === summary.commit
    && receipt.runId === summary.runId, "Marketplace runtime observation envelope differs");

  const started = milliseconds(receipt.startedAt), finished = milliseconds(receipt.finishedAt);
  assert.ok(started >= milliseconds(lastRunEnd) && started <= finished && finished <= milliseconds(cleanupStart),
    "Marketplace runtime observations must follow load and precede final cleanup");

  const apps = summary.options.apps;
  assert.ok(apps.length > 0 && new Set(apps).size === apps.length && exact(receipt.apps, apps),
    "Marketplace runtime observation inventory differs");
  for (const app of apps) {
    const row = receipt.apps[app], image = summary.apps[app].imageId;
    assert.ok(runtimeImageId(image) && exact(row, ["imageId", "observation"]) && row.imageId === image
      && validRuntimeObservation(row.observation, app, image), "Marketplace runtime observation fields or image binding differ");
  }
  return receipt.apps;
}
