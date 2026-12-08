import assert from "node:assert/strict";
import { runtimeEngine, runtimeImageId, validRuntimeObservation } from "../catalog/apparatus.mjs";
import { observeRuntime } from "../catalog/runtime-version.mjs";

const schema = "mixed-native-runtime-observations/v1";
const group = "mixed-production";
const exact = (value, keys) => value && typeof value === "object" && !Array.isArray(value)
  && Object.keys(value).length === keys.length && keys.every(key => Object.hasOwn(value, key));
const matches = (value, pattern) => typeof value === "string" && pattern.exec(value)?.[0] === value;
const unique = (values) => Array.isArray(values) && values.length > 0 && new Set(values).size === values.length;

// Binds to a finished local reuse run; it does not verify the underlying run or execute a saved command.
function binding(summary) {
  const { round, runId, inventory, options, provenance, apps, finishedAt, cleanupFailures } = summary ?? {};
  const { commit, dirty, nativeSource } = provenance ?? {};
  const prefix = `mixed-${round}-`;
  assert.ok(summary?.schema === "mixed-native-run/v1" && summary.group === group && matches(round, /^w[1-9]\d*$/)
    && typeof runId === "string" && runId.startsWith(prefix) && matches(runId.slice(prefix.length), /^[a-f0-9]{8}$/)
    && options?.build === false && options.measure === false && typeof finishedAt === "string"
    && Number.isFinite(Date.parse(finishedAt)) && Array.isArray(cleanupFailures) && cleanupFailures.length === 0
    && matches(commit, /^[0-9a-f]{40}$/) && dirty === ""
    && nativeSource?.kind === "checkout" && nativeSource.commit === commit && nativeSource.dirty === false,
  "Mixed runtime observation requires a finished clean local image-reuse run");

  const selected = options.apps;
  assert.ok(unique(inventory) && inventory.every(app => matches(app, /^[a-z][a-z0-9-]*$/))
    && exact(apps, inventory) && unique(selected) && selected.every(app => inventory.includes(app))
    && inventory.every(app => apps[app]?.selected === selected.includes(app)),
  "Mixed runtime observation selection differs from the native summary");

  const images = new Map();
  for (const app of selected) {
    const image = apps[app].image;
    assert.ok(image === undefined || runtimeImageId(image?.id) && image.buildCommit === commit && image.buildDirty === "false",
      "Mixed runtime observation image differs from the clean build");
    images.set(app, image?.id ?? null);
  }
  return { round, runId, commit, images };
}

export async function collectMixedRuntimeReceipt(summary, runImage) {
  const { round, runId, commit, images } = binding(summary);
  const rows = [];
  for (const [app, imageId] of images) {
    const observation = await observeRuntime(probe => runImage(app, probe, commit), { app, image: imageId });
    rows.push([app, { imageId, observation }]);
  }
  const receipt = { schema, group, round, runId, commit, apps: Object.fromEntries(rows) };
  verifyMixedRuntimeReceipt(receipt, summary);
  return receipt;
}

export function verifyMixedRuntimeReceipt(receipt, summary) {
  const { round, runId, commit, images } = binding(summary);
  assert.ok(exact(receipt, ["schema", "group", "round", "runId", "commit", "apps"]) && receipt.schema === schema
    && receipt.group === group && receipt.round === round && receipt.runId === runId && receipt.commit === commit
    && exact(receipt.apps, [...images.keys()]),
  "Mixed runtime observation round or inventory differs");
  for (const [app, imageId] of images) {
    const row = receipt.apps[app], observation = row?.observation;
    assert.ok(exact(row, ["imageId", "observation"]) && row.imageId === imageId
      && validRuntimeObservation(observation, app, imageId)
      && (imageId !== null || observation.status === "unavailable"
        && observation.reason === (runtimeEngine(app) ? "unbound-image" : "no-runtime-probe")),
    "Mixed runtime observation fields or image binding differ");
  }
  return receipt.apps;
}
