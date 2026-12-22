import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { leanApps, leanProfile, recordedLeanApps, probeCpu } from "./contract.mjs";
import { records } from "./fixtures.mjs";
import { verifyRecordAttempt } from "./record-attempt.mjs";
import { isDeepStrictEqual } from "node:util";
import { workerCommand, verifyControl } from "./apparatus.mjs";
import { receiptPrefix } from "./check.mjs";

export const upstreamImage = "node:26.15.1-trixie-slim@sha256:a74d637856659a6f5bb7e8e815a0c9c0be1901711ae0d0279c1e8a53e8d0c27e";
export const checkerImage = `mcr.microsoft.com/playwright:v${JSON.parse(readFileSync(new URL("../../package.json", import.meta.url))).devDependencies["@playwright/test"]}-noble`;
export function imageCommandEvidence(image) {
  assert.ok(image?.Config && typeof image.Config === "object" && !Array.isArray(image.Config), "image configuration missing");
  return { Entrypoint: image.Config.Entrypoint ?? null, Cmd: image.Config.Cmd ?? null };
}
// Keep only fields used for replay, never unrelated image environment or health logs.
export function checkBoundaryEvidence(info) {
  return { Id: info.Id, Image: info.Image, RestartCount: info.RestartCount, Path: info.Path, Args: info.Args,
    networks: Object.keys(info.NetworkSettings?.Networks ?? {}).sort(),
    mounts: info.Mounts.map(({ Type, Source, Destination, RW }) => ({ Type, Source, Destination, RW })),
    State: Object.fromEntries(["Status", "Running", "OOMKilled", "Dead", "Paused", "Restarting", "ExitCode", "Error", "StartedAt", "FinishedAt"].map((key) => [key, info.State[key]])),
    HostConfig: Object.fromEntries(["NanoCpus", "CpusetCpus", "Memory", "NetworkMode"].map((key) => [key, info.HostConfig[key]])),
    Config: { Entrypoint: info.Config.Entrypoint ?? null, Cmd: info.Config.Cmd ?? null, Labels: { "run.corten.catalog": info.Config.Labels?.["run.corten.catalog"] },
      Env: info.Config.Env?.filter((e) => ["CATALOG_SOURCE", "CATALOG_FIXTURE_PATH", "API_BASE", "PROFILE"].includes(e.split("=")[0])) ?? [] } };
}
export function containerEvidence(info) {
  return { id: info.Id, imageId: info.Image, startedAt: info.State.StartedAt,
    quotaNanoCpus: info.HostConfig.NanoCpus, cpuset: info.HostConfig.CpusetCpus,
    memoryBytes: info.HostConfig.Memory,
    source: info.Config.Env.find((s) => s.startsWith("CATALOG_SOURCE="))?.slice(15),
    runId: info.Config.Labels?.["run.corten.catalog"] };
}

// Called by both the producer and saved replay. An assertion string is not proof.
export function verifyFailedCheck(attempt, source) {
  assert.equal(attempt.source, source);
  verifyRecordAttempt(attempt, records(), "/api/catalog");
  assert.equal(attempt.control?.reset?.method, "POST"); assert.equal(attempt.control.reset.path, "/__catalog/control");
  assert.deepEqual(attempt.control.reset.value, {});
  assert.equal(attempt.control?.reset?.status, 200); JSON.parse(attempt.control.reset.body);
  assert.equal(attempt.control?.observed?.status, 200);
  assert.deepEqual(JSON.parse(attempt.control.observed.body).requests, source === "api"
    ? Object.fromEntries(attempt.requests.map((r) => [r.id, 1])) : {}, "failed sweep upstream reads differ");
}

// The checker's stdout receipt: the one line that starts with `receiptPrefix`. Other lines
// (`steady`'s retries and skipped console errors) are kept in checks.log as diagnostics; a
// missing, repeated or embedded receipt is not guessed at.
export function loggedReceipt(log) {
  const framed = log.split(/\r?\n/).filter((line) => line.includes(receiptPrefix.trim()));
  assert.ok(framed.length, "checker stdout receipt missing");
  assert.equal(framed.length, 1, "checker stdout receipt repeated");
  assert.ok(framed[0].startsWith(receiptPrefix), "checker stdout receipt is not framed on its own line");
  return JSON.parse(framed[0].slice(receiptPrefix.length));
}
export function verifyCheckBoundary(proof, summary, app, source, failed) {
  const { runtime, checker, upstream } = proof;
  assert.deepEqual(proof.exit, { code: failed ? 1 : 0, signal: null, expired: false, interrupted: false }, "checker client lifetime incomplete");
  const entry = summary.apps[app], budget = summary.measurement.cpus;
  const checkout = summary.host?.checkout;
  assert.ok(typeof checkout === "string" && checkout.startsWith("/") && !checkout.endsWith("/") && !checkout.includes(".."), "native Linux checkout binding missing");
  const mount = (Source, Destination, RW = false) => ({ Type: "bind", Source, Destination, RW });
  const mounts = (info, expected) => {
    const ordered = (values) => [...values].sort((a, b) => a.Destination.localeCompare(b.Destination));
    assert.deepEqual(ordered(info.mounts), ordered(expected), "native mount set differs");
  };
  const running = (info, imageId, role, memory) => {
    assert.match(info.Id, /^[a-f0-9]{64}$/); assert.equal(info.Image, imageId);
    assert.equal(info.Config.Labels?.["run.corten.catalog"], summary.runId);
    assert.equal(info.HostConfig.NanoCpus, budget[role].quota * 1e9);
    assert.equal(info.HostConfig.CpusetCpus, budget[role].cpuset ?? ""); assert.equal(info.HostConfig.Memory, memory);
    assert.equal(info.RestartCount, 0); assert.equal(info.State.Status, "running"); assert.equal(info.State.Running, true);
    for (const key of ["OOMKilled", "Dead", "Paused", "Restarting"]) assert.equal(info.State[key], false);
    assert.equal(info.State.ExitCode, 0); assert.equal(info.State.Error, "");
    assert.ok(Date.parse(info.State.StartedAt) >= Date.parse(summary.startedAt));
    assert.ok(typeof info.State.FinishedAt === "string"
      && Number.isFinite(Date.parse(info.State.FinishedAt)) && Date.parse(info.State.FinishedAt) <= 0,
      "participant has an unknown prior termination");
  };
  const execution = (info, image, command = image?.Cmd) => {
    assert.ok(image && typeof image === "object" && !Array.isArray(image), "image execution observation missing");
    assert.ok(isDeepStrictEqual(Object.keys(image).sort(), ["Cmd", "Entrypoint"]), "image execution observation has a missing or unexpected field");
    for (const value of [image.Entrypoint, image.Cmd, command]) assert.ok(value === null
      || Array.isArray(value) && value.every((s) => typeof s === "string" && !s.includes("\0")), "invalid image command observation");
    // A refusal must not keep either saved argv on an AssertionError.
    assert.ok(isDeepStrictEqual(info.Config.Entrypoint, image.Entrypoint), "container entrypoint differs from inspected image");
    assert.ok(isDeepStrictEqual(info.Config.Cmd, command), "native command differs");
    const argv = [...(image.Entrypoint ?? []), ...(command ?? [])];
    assert.ok(argv.length && argv[0].length, "image executable missing");
    assert.ok(Object.is(info.Path, argv[0]), "container executable differs");
    assert.ok(isDeepStrictEqual(info.Args, argv.slice(1)), "container executable arguments differ");
  };
  running(runtime, entry.imageId, "app", 2 ** 30);
  execution(runtime, entry.imageExecution);
  assert.deepEqual(runtime.networks, [`${summary.runId}-net`]);
  mounts(runtime, [mount(`${checkout}/bench/catalog/fixtures`, "/fixtures")]);
  assert.equal(containerEvidence(runtime).source, source);
  assert.ok(runtime.Config.Env.includes("CATALOG_FIXTURE_PATH=/fixtures/catalog.json"));
  assert.ok(runtime.Config.Env.includes(`API_BASE=http://${summary.runId}-upstream:8080`));
  if (summary.measurement.leanProfile !== undefined) {
    assert.deepEqual(summary.measurement.leanProfile, { name: leanProfile, apps: recordedLeanApps(summary) }, "catalog lean configuration differs");
    assert.deepEqual(runtime.Config.Env.filter((value) => value.startsWith("PROFILE=")),
      leanApps.includes(app) ? [`PROFILE=${leanProfile}`] : [], "catalog runtime lean profile differs");
  }
  running(upstream, summary.tools.upstream.imageId, "api", 512 * 2 ** 20);
  assert.deepEqual(upstream.networks, [`${summary.runId}-net`]);
  mounts(upstream, [mount(`${checkout}/bench/catalog/fixtures`, "/fixtures"), mount(`${checkout}/bench`, "/bench")]);
  execution(upstream, summary.tools.upstream.execution, summary.group ? workerCommand : ["node", "/bench/catalog/upstream.mjs"]);
  if (summary.group) {
    assert.ok(isDeepStrictEqual(verifyControl(proof.workerBefore, true), verifyControl(proof.workerAfter, true)), "checker worker identities changed");
    assert.ok(proof.workerAfter.epoch >= proof.workerBefore.epoch, "checker worker epoch reversed");
  }
  assert.match(checker.Id, /^[a-f0-9]{64}$/); assert.equal(checker.Image, summary.tools.checker.imageId);
  assert.equal(checker.Config.Labels?.["run.corten.catalog"], summary.runId);
  const checkerCpu = probeCpu(summary.measurement);
  assert.equal(checker.HostConfig.NanoCpus, checkerCpu.quota * 1e9);
  assert.equal(checker.HostConfig.CpusetCpus, checkerCpu.cpuset ?? ""); assert.equal(checker.HostConfig.Memory, 2 ** 31);
  assert.ok([`container:${runtime.Id}`, `container:${summary.runId}-${app}`].includes(checker.HostConfig.NetworkMode));
  mounts(checker, [mount(checkout, "/repo"), mount(`${checkout}/bench/catalog/results/${summary.round}/${source}/${app}`, "/results", true)]);
  const headersChecked = summary.group ? !!summary.group.documentHeaders : leanApps.includes(app);
  execution(checker, summary.tools.checker.execution, ["node", "/repo/bench/catalog/check.mjs", "http://127.0.0.1:8080", source,
    `http://${summary.runId}-upstream:8080`, "/results/checks.json", ...(headersChecked ? [app] : [])]);
  assert.equal(checker.State.Status, "exited"); assert.equal(checker.State.Running, false);
  for (const key of ["OOMKilled", "Dead", "Paused", "Restarting"]) assert.equal(checker.State[key], false);
  assert.equal(checker.State.ExitCode, failed ? 1 : 0); assert.equal(checker.State.Error, "");
  assert.equal(checker.RestartCount, 0);
  const start = Date.parse(checker.State.StartedAt), end = Date.parse(checker.State.FinishedAt);
  assert.ok(Number.isFinite(start) && Number.isFinite(end) && start >= Date.parse(summary.startedAt) && end >= start
    && end <= (summary.finishedAt ? Date.parse(summary.finishedAt) : Date.now()), "checker lifetime differs");
  assert.ok([runtime, upstream].every((info) => Date.parse(info.State.StartedAt) <= start), "participant started after its checker");
  assert.equal(new Set([runtime.Id, upstream.Id, checker.Id]).size, 3, "checker/participant identities overlap");
}
