// Offline composition acceptance: real snapshot Worker -> productionMain -> controller.
// Only credential consumption and external Git/HTTPS/SSH/SCP responses are fake.
import assert from "node:assert/strict";
import childProcess, { execFileSync, fork, spawnSync } from "node:child_process";
import * as fs from "node:fs";
import { registerHooks, syncBuiltinESMExports } from "node:module";
import { tmpdir } from "node:os";
import * as path from "node:path";
import { Worker } from "node:worker_threads";
import { pathToFileURL } from "node:url";
import { setTimeout as delay } from "node:timers/promises";
import test from "node:test";
import { accountId, archive, commit, context, harness, metadata, syntheticCatalogProvider, syntheticDelivery, syntheticInspection, syntheticPlacement, userId } from "./cloud-fixtures.mjs";
import { digest, durable, extractArchive, fileHash, treeHash } from "./cloud-local.mjs";
import { fleetCli, fleetMain, fleetWorkerPaths } from "./fleet.mjs";
import { bootstrapMarker, bootstrapReadScript, remoteFiles } from "./cloud-remote.mjs";
import { providerTransport } from "./cloud-provider.mjs";
import { parseProductionArgs, productionPlan } from "./cloud-production.mjs";
import { inspectCampaign } from "./cloud-validation.mjs";
import { assertFleetCensus, bootstrapWorkspaceScript, captureSshOwner, fleetPlan, installSshIngress, preloginUserData, reservation, savedLoadLayout, savedPlacement, tags, verifySshIngress } from "./cloud-contract.mjs";
import { checkQuarantineCensus, collectedPreplanFailureBinding, externalFailedHostBinding, readExternalFailedHost, readFleet, readLaunchIntent, recheckContinuationPeers, recheckCreateQuarantine, recheckSetupAttempt, retainedDownloadBinding, unacknowledgedCreateBinding, verifyCollectedGroup } from "./fleet-verify.mjs";
import { unitQuery } from "./cloud-options.mjs";
import { idleArchiveScript } from "./cloud-sealed-collection.mjs";
import { controlRequest, guardianSha256 } from "./cloud-control-runtime.mjs";
import { createErroredReceipt, createErroredRecord, failedNativeScript, groupedFailure, offlineNeverStarted, setupEvidence, terminalSetupScript, unusedEvidence, unusedHostScript } from "./cloud-retirement.mjs";
import { continuationAdmission, continuationLock, inspectContinuation } from "./group-continuation.mjs";
import { campaignRounds, groupNames, jsonPreparationRound, nativeArtifactRoot } from "./registry.mjs";
import { syntheticDependencies } from "./fleet-production-fixture.mjs";
import { registerPreUploadTests } from "./fleet-pre-upload-tests.mjs";
import { registration } from "./test-fixtures/control-stream-fixture.mjs";
import { streamLimits } from "./isolated/control-stream.mjs";
import { controller, publicError } from "./droplet.mjs";
import { deploymentSha256 } from "./deployments.mjs";

const committed = new Map(fleetWorkerPaths.map((file) => [file, fs.readFileSync(path.resolve(file), "utf8").replaceAll("\r\n", "\n")]));
const checkout = fs.realpathSync(".");
const checkoutCommit = execFileSync("git", ["rev-parse", "HEAD"], { cwd: checkout, encoding: "utf8" }).trim();

// The synthetic trace is appended one newline-terminated row per write by workers and
// provider children that may still be running, so a read can end inside a row. While
// they run, take only newline-complete rows; once they have finished, a final row
// without its newline is a truncated trace. Every complete row, empty ones included,
// must parse.
function readTrace(file, { finished = false } = {}) {
  const text = fs.readFileSync(file, "utf8"), end = text.lastIndexOf("\n") + 1;
  if (finished && end !== text.length) throw new Error(`truncated final trace row: ${JSON.stringify(text.slice(end))}`);
  // The complete part ends in a newline (or is empty), so its last split element is not a row.
  return text.slice(0, end).split("\n").slice(0, -1).map((line) => JSON.parse(line));
}

test("trace reader takes only newline-complete rows while writers run and is strict once they finish", (t) => {
  const dir = fs.mkdtempSync(path.join(tmpdir(), "fleet-trace-")), trace = path.join(dir, "boundaries.jsonl");
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  fs.writeFileSync(trace, "");
  assert.deepEqual(readTrace(trace), [], "an empty trace has no rows");
  assert.deepEqual(readTrace(trace, { finished: true }), []);
  const first = JSON.stringify({ group: "catalog-page", boundary: "provider-child-start", pid: 1 });
  const second = JSON.stringify({ group: "catalog-page", boundary: "remote-active", options: { input: "x".repeat(300) } });
  fs.writeFileSync(trace, `${first}\n`);
  fs.appendFileSync(trace, second.slice(0, 257));
  assert.deepEqual(readTrace(trace), [JSON.parse(first)], "a partial row is not returned while writers run");
  assert.throws(() => readTrace(trace, { finished: true }), /truncated final trace row/);
  fs.appendFileSync(trace, `${second.slice(257)}\n`);
  assert.deepEqual(readTrace(trace), [JSON.parse(first), JSON.parse(second)], "the row is returned whole once complete");
  assert.deepEqual(readTrace(trace, { finished: true }), [JSON.parse(first), JSON.parse(second)]);
  fs.appendFileSync(trace, `${second.slice(0, 257)}\n`);
  assert.throws(() => readTrace(trace), SyntaxError, "a newline-complete malformed row still fails");
  assert.throws(() => readTrace(trace, { finished: true }), SyntaxError);
  fs.writeFileSync(trace, `${first}\n\n${second}\n`);
  assert.throws(() => readTrace(trace), SyntaxError, "an empty newline-complete row fails");
  assert.throws(() => readTrace(trace, { finished: true }), SyntaxError);
});

function roleCheckFor(fixtureCommit, sourceCommit) {
  // Reuse the real result for identical inputs within this fixture/worker so
  // role replay does not consume the offline monitor's peer-overlap window.
  const checked = new Map();
  return async ({ round, commit: measured, group, mode }, interrupted) => {
    assert.equal(measured, fixtureCommit);
    assert.ok(!interrupted?.());
    const key = JSON.stringify([round, group, mode]);
    if (!checked.has(key)) {
      const report = await inspectCampaign({ action: "actor-role-preflight", round, commit: sourceCommit,
        group: group ?? null, mode: mode ?? null }, { interrupted });
      checked.set(key, report);
    }
    return checked.get(key);
  };
}

function fixture(t, mode = "success", fakeRoleGroup, dispatch) {
  // A throwing after hook skips the hooks after it, so the trace is checked before the
  // harness removes it and a failure is raised only after that removal has run.
  let traceFailure = null;
  t.after(() => {
    try {
      // Every owned child has exited by now (asserted below), so the trace is complete.
      const rows = readTrace(trace, { finished: true }), starts = rows.filter((row) => row.boundary === "provider-child-start");
      const exits = rows.filter((row) => row.boundary === "provider-child-exit");
      assert.deepEqual(exits.map((row) => row.pid).sort(), starts.map((row) => row.pid).sort(), "every owned child reaped");
      assert.ok(exits.every((row) => row.terminal));
      assert.ok(!rows.some((row) => row.tokenIPC || row.boundary === "forbidden-native-https"));
    } catch (error) {
      traceFailure = error;
    }
  });
  const h = harness(t), output = [], workers = [];
  t.after(() => { if (traceFailure) throw traceFailure; });
  const repo = path.join(h.temp, "captured"), trace = path.join(h.temp, "boundaries.jsonl"), hosts = path.join(h.temp, "provider.json");
  const refusalLog = path.join(h.temp, "refusals.jsonl");
  fs.mkdirSync(repo); fs.writeFileSync(trace, "");
  fs.mkdirSync(path.join(repo, "bench/workloads"), { recursive: true });
  // The operator's local bench install (npm --prefix bench ci), which native replay and the
  // launch and collection preflights read. Linked, never copied or altered.
  fs.mkdirSync(path.join(repo, "bench/node_modules"));
  fs.symlinkSync(fs.realpathSync("bench/node_modules/typescript"), path.join(repo, "bench/node_modules/typescript"), "junction");
  fs.copyFileSync(new URL("./fleet-provider-test-worker.mjs", import.meta.url), path.join(repo, "bench/workloads/fleet-provider-test-worker.mjs"));
  const sources = fleetWorkerPaths.map((file) => {
    const target = path.join(repo, file); fs.mkdirSync(path.dirname(target), { recursive: true });
    let source = committed.get(file);
    if (file === "bench/workloads/cloud-local.mjs" && (dispatch?.onArchiveOpen || ["archive", "tree"].includes(dispatch?.swapEvidence))) {
      const saved = path.join(h.temp, "retained", "catalog-page", "groups-r20");
      const archive = path.join(saved, "results.tgz");
      const member = path.join(saved, "evidence-Synthetic", "campaign", ".host-attempt.json");
      const swap = dispatch.swapEvidence;
      const trigger = !swap ? archive : swap === "archive" ? member : path.join(saved, "evidence-Synthetic", "exit-code");
      const target = !swap ? path.join(h.temp, "retained", dispatch.onArchiveOpen) : swap === "archive" ? archive : member;
      const marker = path.join(h.temp, "historical-swap-fired");
      const state = path.join(h.base, "catalog-page", "catalog-page", "groups-r21", "state.json");
      const open = "const fd = openSync(path, constants.O_RDONLY | (constants.O_NOFOLLOW ?? 0) | (constants.O_NONBLOCK ?? 0));";
      assert.equal(source.split(open).length, 2, "review historical evidence open seam");
      const mutation = swap ? `
    raceFs.writeFileSync(${JSON.stringify(target + ".swap")}, 'swapped during evidence hash', { flag: 'wx' });
    raceFs.renameSync(${JSON.stringify(target + ".swap")}, ${JSON.stringify(target)});
    raceFs.writeFileSync(${JSON.stringify(marker)}, 'swapped', { flag: 'wx' });` : `
    raceFs.writeFileSync(${JSON.stringify(target)}, JSON.stringify({ pid: process.pid, approvalSha256: '0'.repeat(64) }), { flag: 'wx' });`;
      source = source.replace(open, open + `
  if (!raceWon && path === ${JSON.stringify(trigger)} && raceFs.existsSync(${JSON.stringify(state)})
      && JSON.parse(raceFs.readFileSync(${JSON.stringify(state)})).createIntentAt) {
    ${mutation}
    raceWon = true;
  }`) + "\nimport * as raceFs from 'node:fs';\nlet raceWon = false;\n";
    }
    if (file === "bench/workloads/cloud-validation-snapshot.mjs") {
      // The synthetic controller tree has no Git repository. Use the same real
      // validation checkout (and commit) as the parent-side role check.
      const before = 'const checkout = realpathSync(resolve(dirname(fileURLToPath(import.meta.url)), "../.."));';
      assert.equal(source.split(before).length, 2, "review validation checkout seam");
      source = source.replace(before, `const checkout = ${JSON.stringify(checkout)};`);
    }
    if (file === "bench/workloads/fleet-verify.mjs" && dispatch?.invalidateGroup) {
      const afterSnapshot = "last = snapshot();";
      assert.equal(source.split(afterSnapshot).length, 2, "retained monitor final snapshot seam");
      source = source.replace(afterSnapshot, afterSnapshot + `
  if (revocationWorker?.args?.[revocationWorker.args.indexOf('--group') + 1] === ${JSON.stringify(dispatch.invalidateGroup)}) {
    const successor = join(revocationWorker.args[revocationWorker.args.indexOf('--state-dir') + 1], 'groups-r21', 'state.json');
    const invalid = join(local, 'monitor-invalid.json');
    if (present(successor) && JSON.parse(regular(successor)).createIntentAt && !present(invalid))
      writeRevocation(invalid, '{}', { flag: 'wx' });
  }
`) + "\nimport { workerData as revocationWorker } from 'node:worker_threads';\nimport { writeFileSync as writeRevocation } from 'node:fs';\n";
    }
    if (file === "bench/workloads/fleet-verify.mjs" && dispatch?.changePreplanLaunch) {
      const initialRead = "const intent = readLaunchIntent(fleet), { batch, pid, approvalSha256, locks, owner } = preplanLocks ?? readOwnerLocks();";
      assert.equal(source.split(initialRead).length, 2, "external preplan launch read seam");
      source = source.replace(initialRead, initialRead + `
  if (collectedPreplan && historical && !changedPreplanLaunch) {
    const successor = join(dirname(root), group + '--r21', group, 'groups-r21', 'state.json');
    if (present(successor) && JSON.parse(regular(successor)).createIntentAt) {
      appendOldLaunch(join(root, ${JSON.stringify(dispatch.changePreplanLaunch)}), '\\n');
      changedPreplanLaunch = true;
    }
  }
`) + "\nimport { appendFileSync as appendOldLaunch } from 'node:fs';\nlet changedPreplanLaunch = false;\n";
    }
    if (file === "bench/workloads/cloud-production.mjs") {
      // Change defaults only. The actual productionMain body, approval gates,
      // transport, controller and worker protocol remain the production code.
      const before = "spawn, streamSpawn, providerFactory = providerTransport, repo = checkout, inspect, sleep, interrupted";
      const after = "spawn = synthetic.spawn, streamSpawn = synthetic.streamSpawn, providerFactory = synthetic.providerFactory, repo = synthetic.repo, inspect, sleep = synthetic.sleep, interrupted";
      const roleDefault = "compiler, roleCheck, captureReplay, remainingAdmission = false";
      assert.equal(source.split(before).length, 2, "review fixture injection when production signature changes");
      assert.equal(source.split(roleDefault).length, 2, "review role-check fixture default");
      if (dispatch?.swapEvidence === "late-archive") {
        const finalCheck = "recheckIndexed?.();";
        const archive = JSON.stringify(path.join(h.temp, "retained", "catalog-page", "groups-r20", "results.tgz"));
        const marker = JSON.stringify(path.join(h.temp, "historical-swap-fired"));
        assert.equal(source.split(finalCheck).length, 2, "review final indexed evidence seam");
        source = source.replace(finalCheck, `syntheticFs.appendFileSync(${archive}, 'swapped during evidence hash');
          syntheticFs.writeFileSync(${marker}, 'swapped', { flag: 'wx' });
          ${finalCheck}`);
      }
      if (dispatch?.move) {
        const beforeCheck = "for (const stillIdle of setupIdleChecks) stillIdle();";
        const pathLiteral = JSON.stringify(path.join(h.base, ...dispatch.path));
        assert.equal(source.split(beforeCheck).length, 2, "review retired state movement seam");
        source = source.replace(beforeCheck, `syntheticFs.renameSync(${pathLiteral}, ${pathLiteral} + '.moved');\n          ${beforeCheck}`);
      }
      source = source.replace(before, after).replace(roleDefault, "compiler, roleCheck = syntheticRoleCheck, captureReplay, remainingAdmission = false") + `\nimport * as syntheticFs from 'node:fs';
import * as syntheticPath from 'node:path';
import { workerData as syntheticData } from 'node:worker_threads';
import { fork as syntheticFork } from 'node:child_process';
import { EventEmitter } from 'node:events';
import { PassThrough, Writable } from 'node:stream';
import { controlRegistration } from './cloud-control-runtime.mjs';
import { bootstrapMarker as syntheticMarker, bootstrapReadScript as syntheticRead } from './cloud-remote.mjs';
import { bootstrapWorkspaceScript } from './cloud-contract.mjs';
const syntheticArgs = syntheticData.args;
const syntheticGroup = syntheticArgs[syntheticArgs.indexOf('--group') + 1];
const nativeRoleCheck = (${roleCheckFor.toString()})(${JSON.stringify(commit)}, ${JSON.stringify(checkoutCommit)});
const syntheticRoleCheck = (subject) => subject.group === ${JSON.stringify(fakeRoleGroup)} ? [] : nativeRoleCheck(subject);
const synthetic = (${syntheticDependencies.toString()})({
  repo: ${JSON.stringify(repo)}, trace: ${JSON.stringify(trace)}, hosts: ${JSON.stringify(hosts)},
  stateDir: syntheticArgs[syntheticArgs.indexOf('--state-dir') + 1], group: syntheticGroup,
  round: syntheticArgs[0],
  commit: ${JSON.stringify(commit)}, userId: ${JSON.stringify(userId)}, mode: ${JSON.stringify(mode)},
  holdUntilGroup: ${mode === "overlap" ? `syntheticGroup === ${JSON.stringify(groupNames[1])} ? ${JSON.stringify(groupNames[2])} : null` : "null"}
}, { fs: syntheticFs, path: syntheticPath, fork: syntheticFork, providerTransport,
  bootstrapMarker: syntheticMarker, bootstrapReadScript: syntheticRead, bootstrapWorkspaceScript, controlRegistration,
  EventEmitter, PassThrough, Writable, registration: ${JSON.stringify(registration)} });\n`;
    }
    if (file === "bench/workloads/cloud-production.mjs") {
      // The worker passes only closed fields to its parent, never a refusal's message. Record
      // productionMain's message chain beside the trace so a test can tell which gate refused;
      // the body and its result are unchanged.
      const entry = "export async function productionMain(";
      assert.equal(source.split(entry).length, 2, "review refusal-recording seam");
      source = source.replace(entry, "async function syntheticProductionMain(") + `
export async function productionMain(...args) {
  const dispatch = ${JSON.stringify(dispatch && !dispatch.changePreplanLaunch ? { path: path.join(h.base, ...dispatch.path), cancel: dispatch.cancel,
    quarantine: dispatch.quarantine, rewriteIntent: dispatch.rewriteIntent, retainedReceipt: dispatch.retainedReceipt, changeArchive: dispatch.changeArchive,
    offlineReservation: dispatch.offlineReservation, afterIntent: dispatch.afterIntent,
    group: dispatch.group, round: dispatch.round } : undefined)};
  if (dispatch && (!dispatch.group || dispatch.group === syntheticGroup) && (!dispatch.round || dispatch.round === syntheticArgs[0])) {
    const previous = args[1].interrupted;
    let afterIntent = 0;
    args[1].interrupted = () => {
      const target = syntheticPath.join(syntheticArgs[syntheticArgs.indexOf('--state-dir') + 1], 'groups-' + syntheticArgs[0], 'state.json');
      if (syntheticFs.existsSync(target) && JSON.parse(syntheticFs.readFileSync(target, 'utf8')).createIntentAt
          && ++afterIntent >= (dispatch.afterIntent || dispatch.cancel || 1)) {
        if (dispatch.offlineReservation && afterIntent === 1) {
          const saved = JSON.parse(syntheticFs.readFileSync(target, 'utf8'));
          saved.fleet.single.offlineHandoff = true;
          syntheticFs.writeFileSync(target, JSON.stringify(saved));
        } else if (dispatch.changeArchive && afterIntent === 1) {
          syntheticFs.appendFileSync(dispatch.path, 'changed');
        } else if (dispatch.retainedReceipt && afterIntent === 1) {
          const record = JSON.parse(syntheticFs.readFileSync(dispatch.path, 'utf8'));
          record.operatorProofSha256 = '0'.repeat(64);
          syntheticFs.writeFileSync(dispatch.path, JSON.stringify(record));
        } else if (dispatch.rewriteIntent && afterIntent === 1) {
          const intent = JSON.parse(syntheticFs.readFileSync(dispatch.path, 'utf8'));
          intent.approvalSha256 = '0'.repeat(64);
          syntheticFs.writeFileSync(dispatch.path, JSON.stringify(intent));
        } else if (!syntheticFs.existsSync(dispatch.path)) {
          const contents = dispatch.quarantine ? JSON.stringify({
            schema: 'benchmark-create-quarantine-witness/v1',
            quarantineSha256: digest(syntheticFs.readFileSync(syntheticPath.join(syntheticPath.dirname(dispatch.path), 'create-quarantine.json'))),
            dropletId: '123',
          }) : '{}';
          syntheticFs.writeFileSync(dispatch.path, contents, { flag: 'wx' });
        }
      }
      return previous() || dispatch.cancel && syntheticFs.existsSync(dispatch.path);
    };
  }
  try { return await syntheticProductionMain(...args); }
  catch (error) {
    const messages = [];
    for (let cause = error; cause && messages.length < 8; cause = cause.cause) messages.push(String(cause.message));
    syntheticFs.appendFileSync(${JSON.stringify(refusalLog)}, JSON.stringify(messages) + "\\n");
    throw error;
  }
}
`;
    }
    fs.writeFileSync(target, source);
    return { path: file, url: pathToFileURL(target).href, source, sha256: digest(source) };
  });
  class SnapshotWorker extends Worker {
    constructor(entry, options) {
      assert.ok(entry.href.startsWith("data:text/javascript;base64,"));
      const workerEntry = sources.find((row) => row.path === "bench/workloads/fleet-worker.mjs");
      super(entry, {
        ...options, resourceLimits: { maxOldGenerationSizeMb: 64, maxYoungGenerationSizeMb: 8, stackSizeMb: 2 },
        workerData: { ...options.workerData, sources, entry: workerEntry.url } });
      workers.push(this);
    }
  }
  const spawn = (binary, argv) => {
    assert.equal(binary, "git", "parent has no external provider boundary");
    if (argv[0] === "show") return { status: 0, stdout: committed.get(argv[1].slice(41)) };
    return h.run(binary, argv, 60000);
  };
  const roleCheck = roleCheckFor(commit, checkoutCommit), deps = { repo: h.repo, spawn, WorkerClass: SnapshotWorker, write: (value) => output.push(JSON.parse(value)),
    plan: (options, deps) => productionPlan(options, { ...deps, roleCheck }) };
  deps.catalogProvider = syntheticCatalogProvider(syntheticPlacement([mode === "overlap" ? "sfo2" : "sfo3"]));
  const args = ["r21", "--fleet-root", h.base];
  const saved = (group = groupNames[0]) => JSON.parse(fs.readFileSync(path.join(h.base, group, "groups-r21/state.json")));
  const events = () => readTrace(trace);
  const prepareArgs = [...args, "--prepare", "--commit", commit, "--ssh-key", "42", "--account-id", accountId, "--context", context];
  async function prepare() {
    assert.equal(await fleetMain(prepareArgs, deps), 3);
    assert.equal(await fleetMain([...args, "--detach", "--print-approval"], deps), 3);
    return [...args, "--detach", "--approve-reviewed-merged-ready", output.at(-1).approvalSha256];
  }
  // Each worker refusal's message and its causes, in order.
  const refusals = () => fs.existsSync(refusalLog) ? readTrace(refusalLog, { finished: true }) : [];
  return { h, output, workers, saved, events, refusals, prepare, prepareArgs, deps, trace, hosts };
}

test("captured production composition ignores arbitrary hints, binds POST identity and propagates remote options", { timeout: 30000 }, async (t) => {
  const p = fixture(t, "ssh-late");
  // The controller must launch from captured sources without marketplace fixture data.
  assert.equal(fs.existsSync(path.join(p.h.temp, "captured/bench/marketplace/labels.json")), false);
  assert.equal(await fleetMain(await p.prepare(), p.deps), 3, JSON.stringify(p.output.at(-1)));
  assert.equal(p.workers.length, 1, "bootstrap must not admit any later production child");
  const fleet = readFleet(p.h.base, "r21").manifest, events = p.events();
  assert.equal(fleet.jobs[0].group, "catalog-page");
  assert.equal(p.output.at(-1).groups[0].outcome, "pending");
  assert.ok(p.output.at(-1).groups.slice(1).every((row) => row.outcome === "deferred"));
  for (const [i, group] of groupNames.slice(0, 1).entries()) {
    const saved = p.saved(group), job = fleet.jobs[i];
    assert.equal(saved.status, "running"); assert.equal(saved.token, job.token);
    assert.equal(saved.id, String(101 + i)); assert.equal(saved.ip, `192.0.2.${i + 1}`);
    assert.equal(saved.group, group); assert.deepEqual(saved.provider, fleet.provider);
    assert.equal(saved.fullGroupQualified, false); assert.equal(saved.destroyedAt, undefined);
    assert.equal(fs.existsSync(path.join(p.h.base, group, ".groups-launch.lock")), false);
    assert.equal(fs.existsSync(path.join(p.h.base, group, "groups-r21/operation.lock")), false);
    const post = events.find((row) => row.group === group && row.method === "POST");
    assert.equal(post.body.name, job.name); assert.deepEqual(post.body.ssh_keys, [42]);
    assert.equal(saved.quietBootstrap, "prelogin"); assert.equal(post.body.user_data, preloginUserData);
    assert.equal(post.body.size, "c-16"); assert.equal(post.body.region, "sfo2");
    assert.deepEqual(saved.host, { size: post.body.size, region: post.body.region, image: post.body.image });
    assert.deepEqual(events.filter((row) => row.group === group && (row.method === "POST" || row.path?.startsWith("/v2/actions/")))
      .map((row) => [row.method, row.path]), [["POST", "/v2/droplets"], ["GET", `/v2/actions/${1101 + i}`]]);
    assert.ok(!JSON.stringify(p.output).includes("SYNTHETIC_FLEET_CREDENTIAL"));
    const uploads = events.filter((row) => row.group === group && row.boundary === "upload");
    assert.equal(uploads.length, 3);
    assert.deepEqual(saved.control.sealed, ["bootstrap"]);
    assert.equal(saved.control.monitor.phase, "closed");
    assert.equal(saved.launchHostKeySha256, fileHash(path.join(p.h.base, group, "groups-r21/known_hosts")));
    assert.equal(events.filter((row) => row.group === group && row.boundary === "monitor").length, 1);
    const firstSsh = events.filter((row) => row.group === group && row.boundary === "ssh").slice(0, 3);
    assert.ok(firstSsh.every((row) => row.options.input === "set -euo pipefail\ntrue\n"));
    assert.deepEqual(firstSsh.map((row) => row.argv.at(-1) === "/bin/bash -s"), [true, true, false]);
    assert.equal(saved.control.ledger[0].request.invocation.requestSha256, digest(firstSsh[0].options.input));
    const script = uploads.find((row) => row.to.endsWith("/job.sh")).content;
    assert.ok(script.includes(`--group '${group}'`)); assert.ok(script.includes(`--commit '${commit}'`));
    assert.ok(script.includes("--state-dir '/bench/campaign'"));
    assert.ok(script.includes("--load-layout 'c16-generator-v1'"));
    assert.ok(script.includes('test "$(nproc)" -ge 16'));
    assert.ok(script.indexOf("/bench/bootstrap-ready.json") < script.indexOf("node 'bench/workloads/isolated/campaign-entry.mjs'"));
    assert.ok(script.includes(installSshIngress) && !script.includes("SSH_CONNECTION"));
    const verify = script.indexOf(verifySshIngress);
    assert.ok(script.indexOf(installSshIngress) < verify && verify < script.indexOf("/bench/bootstrap-ready.json"));
    const starts = events.filter((row) => row.group === group && row.boundary === "ssh" && row.options.input.includes(`systemctl start ${saved.unit}`));
    assert.equal(starts.length, 1);
    const installs = events.filter((row) => row.group === group && row.boundary === "ssh" && row.options.input.includes("systemctl daemon-reload"));
    assert.equal(installs.length, 1);
    const [install] = installs;
    assert.ok(install.options.input.endsWith("systemctl daemon-reload\n"));
    const capture = events.find((row) => row.group === group && row.boundary === "ssh" && row.options.input.includes(captureSshOwner));
    assert.equal(capture.options.input, `set -euo pipefail\n${bootstrapWorkspaceScript(saved)}\n`);
    assert.equal(capture.options.timeout, 60000);
    assert.equal(capture.argv.at(-2), `root@${saved.ip}`);
    assert.notEqual(capture.argv.at(-1), "/bin/bash -s");
    assert.equal(saved.control.ledger[1].request.invocation.requestSha256, digest(capture.options.input));
    const check = events.find((row) => row.group === group && row.boundary === "ssh" &&
      row.options.input === `set -euo pipefail\n${bootstrapReadScript}\n`);
    const monitor = events.find((row) => row.group === group && row.boundary === "monitor");
    const status = events.find((row) => row.group === group && row.options?.input === `set -euo pipefail\n${unitQuery(saved)}\n`);
    assert.equal(starts[0].quietMs, 0);
    assert.equal(status.quietMs, 135000);
    const ordered = [capture, install, starts[0], status, check, monitor];
    assert.ok(ordered.every((row, i) => row && (i === 0 || events.indexOf(ordered[i - 1]) < events.indexOf(row))));
    assert.ok(ordered.every((row) => row.argv.at(-2) === install.argv.at(-2)));
    assert.ok(events.indexOf(capture) < events.indexOf(uploads[0]));
    const exited = events.filter((row) => row.group === group && row.boundary === "provider-child-exit");
    assert.equal(exited.length, 1); assert.equal(exited[0].code, 0); assert.equal(exited[0].signal, null);
    assert.ok(exited[0].terminal && exited[0].fleetLock && exited[0].launchLock && exited[0].operationLock);
    assert.equal(events.filter((row) => row.group === group && row.boundary === "synthetic-credential").length, 1);
  }
  const first = p.saved(), marker = `${JSON.stringify(bootstrapMarker(first))}\n`;
  assert.equal(first.bootstrapReady.sha256, digest(marker)); assert.ok(Number.isFinite(Date.parse(first.bootstrapReady.observedAt)));
  for (const row of events.filter((row) => ["ssh", "sftp", "monitor"].includes(row.boundary))) {
    assert.equal(row.options.shell, false); assert.equal(row.options.windowsHide, true);
    if (row.boundary !== "monitor") assert.ok(row.options.timeout > 0 && row.options.timeout <= 900000);
    assert.deepEqual(row.argv.slice(0, 4), ["-F", "none", "-o", "ForwardAgent=no"]);
    assert.ok(row.argv.includes("ClearAllForwardings=yes")); assert.ok(row.argv.includes("ControlPath=none"));
    assert.ok(row.argv.some((arg) => arg.startsWith('UserKnownHostsFile="') && arg.endsWith('/known_hosts"')));
    if (row.boundary === "ssh") assert.ok(row.options.input.startsWith("set -euo pipefail\n"));
    if (row.boundary === "sftp") assert.ok(row.argv.includes("-b") && row.argv.includes("-s"));
  }
  assert.equal(events.filter((row) => row.method === "POST").length, 1);
  for (const group of groupNames.slice(1)) assert.equal(fs.existsSync(path.join(p.h.base, group)), false);
  assert.equal(fs.existsSync(path.join(p.h.base, ".fleet-operation.lock")), false);
});

test("captured production cannot observe startup a second before the SSH-free window ends", { timeout: 30000 }, async (t) => {
  const p = fixture(t, "short-clock");
  assert.equal(await fleetMain(await p.prepare(), p.deps), 2);
  const saved = p.saved(), events = p.events();
  assert.equal(saved.status, "starting");
  const remote = events.filter((row) => ["ssh", "sftp", "monitor"].includes(row.boundary));
  const start = `set -euo pipefail\nsystemctl start ${saved.unit}\n`;
  assert.equal(remote.filter((row) => row.options.input === start).length, 1);
  assert.deepEqual(remote.slice(-2).map((row) => [row.options.input, row.quietMs]),
    [[start, 0], [`set -euo pipefail\n${unitQuery(saved)}\n`, 134000]]);
  assert.ok(!events.some((row) => row.boundary === "bootstrap-marker" || row.boundary === "monitor"));
  assert.equal(events.filter((row) => row.method === "POST").length, 1);
});

function unusedRetirement(root, fleet, group) {
  const local = path.join(root, group, `groups-${fleet.round}`), ms = Date.now(), at = new Date(ms).toISOString();
  const state = { ...reservation({ round: fleet.round, commit: fleet.commit, token: fleet.jobs[0].token, group, fleet }),
    provider: fleet.provider, fullGroupQualified: false, status: "retired", createIntentAt: at, deletionIntentAt: at, destroyedAt: at,
    id: "997", ip: "192.0.2.10", retirement: { kind: "unused", evidenceSha256: "a".repeat(64) } };
  const observation = JSON.stringify({ schema: "benchmark-unused-host/v1", hostId: state.id, unit: state.unit, observedAtMs: ms, unused: true });
  const proof = JSON.stringify(unusedEvidence(observation, state, unusedHostScript(state), ms, ms));
  fs.mkdirSync(local, { recursive: true });
  fs.writeFileSync(path.join(local, "unused-host.json"), proof);
  fs.writeFileSync(path.join(local, "state.json"), JSON.stringify({ ...state, retirement: { kind: "unused", evidenceSha256: digest(proof) } }));
}

function syntheticCollected(root, fleet, group, state, date) {
  const local = path.join(root, group, `groups-${fleet.round}`), evidence = path.join(local, "evidence-Synthetic");
  const folder = path.join(evidence, "campaign"), campaign = `${fleet.round}-${state.token}`;
  fs.mkdirSync(path.join(folder, campaign), { recursive: true });
  const report = syntheticInspection("verified");
  Object.assign(report, { schema: "benchmark-isolated-group-campaign-inspection/v1", round: fleet.round, commit: fleet.commit, campaign,
    selection: state.selection, groups: report.groups.filter((entry) => entry.group === group) });
  if (savedLoadLayout(state)) report.loadLayout = savedLoadLayout(state);
  if (group === "catalog-page") {
    const outcomes = report.groups[0].appOutcomes;
    report.groups[0].appOutcomes = state.selection.groups[0].apps.map((app) => outcomes.find((row) => row.app === app));
    Object.assign(report.groups[0].appOutcomes.find((app) => app.app === "express"), { outcome: "failed", comparisonEligible: false });
  }
  if (state.control?.monitor) {
    const terminal = JSON.parse(fs.readFileSync(path.join(local, "monitor-terminal.json")));
    report.supervisedTerminal = { registrationSha256: state.control.monitor.registrationSha256, sealSha256: terminal.sealSha256 };
  }
  const marker = path.join(folder, ".host-attempt.json"), file = path.join(local, "results.tgz");
  const markerBytes = JSON.stringify({ commit: fleet.commit, id: campaign, campaignSha256: report.campaignSha256, createdAt: date });
  fs.writeFileSync(marker, markerBytes);
  report.reservationSha256 = fileHash(marker);
  const plan = JSON.stringify({ round: fleet.round, commit: fleet.commit,
    campaignSha256: report.campaignSha256, sourceSha256: report.sourceSha256,
    bindings: [{ execution: { effectiveOptions: { fixture: group } } }] });
  const entries = [{ name: `campaign/${campaign}/plan.json`, body: plan }, { name: "campaign/.host-attempt.json", body: markerBytes },
    { name: "exit-code", body: "0\n" }, { name: "host.txt", body: "synthetic\n" }, { name: "run.log", body: "synthetic\n" }];
  for (const { name, body } of entries) fs.writeFileSync(path.join(evidence, name), body);
  fs.writeFileSync(file, archive(entries));
  Object.assign(state, { status: "collected", collectedAt: date, deletionIntentAt: date, destroyedAt: date,
    evidence: "evidence-Synthetic", extractionAttempts: ["evidence-Synthetic"], evidenceSha256: treeHash(evidence),
    archiveSha256: fileHash(file), evidenceOutcome: "validated", exitCode: 0,
    validation: { status: "verified", campaign, collectionIntegrity: "manifest-verified" } });
  fs.writeFileSync(path.join(local, "state.json"), JSON.stringify(state));
  return { file, folder, report };
}

function retainCatalogFixture(p, changeApps = (apps) => apps, stagedPlacement = false) {
  const before = new Map(), catalog = "catalog-page", json = "json-api";
  const retained = path.join(p.h.temp, "retained"), index = path.join(p.h.base, "index.json");
  const history = fleetPlan({ round: "r20", commit: "b".repeat(40), token: "f".repeat(16), sshKey: "42", provider: { accountId, context },
    tokens: Object.fromEntries(groupNames.map((group, i) => [group, String(i + 1).repeat(16)])) }, undefined, undefined, { stagedPlacement });
  const { fleetSha256, ...oldBody } = structuredClone(history);
  oldBody.selection.groups.find(({ group }) => group === json).contractSha256 = "0".repeat(64);
  const oldCatalog = oldBody.selection.groups.find(({ group }) => group === catalog);
  oldCatalog.contractSha256 = "1".repeat(64);
  oldCatalog.apps = changeApps(oldCatalog.apps);
  const oldFleet = { ...oldBody, fleetSha256: digest(JSON.stringify(oldBody)) };
  fs.mkdirSync(retained); fs.writeFileSync(path.join(retained, "fleet-r20.json"), JSON.stringify(oldFleet));
  function collected(...args) {
    const { file, folder, report } = syntheticCollected(...args);
    before.set(folder, report);
    return file;
  }
  const at = "2026-11-19T00:00:00.000Z";
  const saved = { ...reservation({ round: history.round, commit: history.commit, token: history.jobs[0].token, fleet: history, group: catalog }, at),
    fleet: oldFleet, selection: { ...history.selection, groups: [oldCatalog] },
    provider: history.provider, fullGroupQualified: false, createIntentAt: at, id: "900", ip: "192.0.2.200" };
  const oldArchive = collected(retained, oldFleet, catalog, saved, at), oldBytes = fs.readFileSync(oldArchive), oldTree = treeHash(retained);
  fs.writeFileSync(index, JSON.stringify([{ root: retained, checkout: path.join(p.h.temp, "missing-measured-checkout"), round: history.round, commit: history.commit,
    archives: { [catalog]: saved.archiveSha256 } }]));
  p.deps.inspect = async ({ folder, round, commit }) => {
    const report = before.get(folder); assert.equal(report?.round, round); assert.equal(report?.commit, commit); return report;
  };
  return { before, retained, index, history, oldFleet, saved, oldArchive, oldBytes, oldTree, collected, at };
}

function interruptDownload(slot, group, round) {
  const local = path.join(slot, group, `groups-${round}`);
  const savePath = path.join(local, "state.json"), state = JSON.parse(fs.readFileSync(savePath));
  assert.equal(state.control.monitor.phase, "closed");
  const closedPath = path.join(local, "monitor-local-closed.json"), closed = JSON.parse(fs.readFileSync(closedPath));
  closed.recoverAfterMs = Date.now() - 1;
  closed.closedAtMs = closed.recoverAfterMs - 2 * streamLimits.leaseMs;
  fs.writeFileSync(closedPath, JSON.stringify(closed));
  const download = path.join(local, "results.tgz.download"), lock = path.join(local, "operation.lock");
  fs.writeFileSync(download, "", { flag: "wx" });
  const stoppedPid = Number(execFileSync(process.execPath, ["-e", "process.stdout.write(String(process.pid))"], { encoding: "utf8" }));
  fs.writeFileSync(lock, JSON.stringify({ pid: stoppedPid, at: new Date().toISOString() }), { flag: "wx" });
  state.control.ledger.push({ request: controlRequest(state, "scp", [`root@${state.ip}:/bench/results.tgz`, download], 60000, "collection"), localTerminal: false });
  fs.writeFileSync(savePath, JSON.stringify(state));
  return { local, savePath, state, download, lock };
}

async function futureCatalogController(changedGroup = "catalog-page") {
  const files = ["group-continuation.mjs", "fleet-verify.mjs", "cloud-contract.mjs", "fleet.mjs"];
  if (changedGroup === "json-api") files.push("cloud-options.mjs", "cloud-remote.mjs", "cloud-retirement.mjs");
  const suffix = `?future-${changedGroup}-roster`;
  const aliases = new Map(files.map((file) => {
    const original = new URL(file, import.meta.url).href;
    return [original, original + suffix];
  }));
  const hook = registerHooks({
    resolve(specifier, context, next) {
      if (context.parentURL?.endsWith(suffix) && specifier.startsWith(".")) {
        const alias = aliases.get(new URL(specifier, context.parentURL).href);
        if (alias) return { url: alias, shortCircuit: true };
      }
      return next(specifier, context);
    },
    load(url, context, next) {
      if (!url.endsWith(suffix)) return next(url, context);
      let source = fs.readFileSync(new URL(url), "utf8");
      if (url === aliases.get(new URL("cloud-contract.mjs", import.meta.url).href)) {
        const roster = "group, contractSha256: contractSha256(group), apps: selectedApps(group),";
        assert.equal(source.split(roster).length, 2);
        source = source.replace(roster, `group, contractSha256: group === ${JSON.stringify(changedGroup)} ? "9".repeat(64) : contractSha256(group),
    apps: group === "catalog-page" ? [...selectedApps(group), "topcoat"] : selectedApps(group),`);
      }
      if (changedGroup === "json-api" && url === aliases.get(new URL("cloud-remote.mjs", import.meta.url).href)) {
        const generate = "export function remoteFiles(state) {";
        assert.equal(source.split(generate).length, 2);
        source = source.replace(generate, generate + '\n  if (state.group === "json-api") throw new Error("historical replay must not generate the probe");');
      }
      return { format: "module", source, shortCircuit: true };
    },
  });
  // Fleet's continuation import happens on demand, so the test owns the hook.
  try {
    return { controller: await import(aliases.get(new URL("group-continuation.mjs", import.meta.url).href)),
      verify: await import(aliases.get(new URL("fleet-verify.mjs", import.meta.url).href)),
      fleet: await import(aliases.get(new URL("fleet.mjs", import.meta.url).href)), close: () => hook.deregister() };
  } catch (error) { hook.deregister(); throw error; }
}

const archiveOpenRaces = { "indexed lock acquired during archive read": ".fleet-operation.lock",
  "indexed intent acquired during archive read": "launch-intent.json" };
const evidenceOpenRaces = { "archive swapped during tree hash": "archive", "hashed member swapped during tree hash": "tree",
  "archive mutated before final indexed fence": "late-archive" };
for (const scenario of ["current roster", "missing peer", "renamed old host", "unstable census", "archive changed at dispatch",
  ...Object.keys(archiveOpenRaces), ...Object.keys(evidenceOpenRaces)]) test(`indexed Catalog roster change: ${scenario}`, { timeout: 90000 }, async (t) => {
  const catalog = "catalog-page", peer = "recoverable-live", withPeer = ["current roster", "missing peer"].includes(scenario);
  const onArchiveOpen = archiveOpenRaces[scenario], swapEvidence = evidenceOpenRaces[scenario];
  const p = fixture(t, "success", undefined, scenario === "archive changed at dispatch" ? {
    path: ["..", "retained", catalog, "groups-r20", "results.tgz"], group: catalog, changeArchive: true,
  } : onArchiveOpen || swapEvidence ? { path: [], onArchiveOpen, swapEvidence } : undefined);
  const { index, retained, oldTree, oldArchive, oldBytes, collected } = retainCatalogFixture(p,
    (apps) => apps.filter((app) => app !== "proa"), !!onArchiveOpen);
  const indexBytes = fs.readFileSync(index);
  const swapFile = swapEvidence === "tree" ? path.join(path.dirname(oldArchive), "evidence-Synthetic", "campaign", ".host-attempt.json")
    : swapEvidence ? oldArchive : undefined;
  const swapBytes = swapFile && fs.readFileSync(swapFile);
  const args = (group, round = "r21") => [round, "--continuation-root", p.h.base, "--group", group];
  const prepare = (group, round, extra = []) => fleetMain([...args(group, round), "--prepare", "--commit", commit,
    "--ssh-key", "42", "--account-id", accountId, "--context", context, ...extra], p.deps);
  const preview = async (group) => {
    assert.equal(await fleetMain([...args(group), "--detach", "--print-approval"], p.deps), 3);
    return p.output.at(-1);
  };
  const launch = (group, approval) => fleetMain([...args(group), "--detach", "--approve-reviewed-merged-ready", approval], p.deps);
  const report = async () => (await inspectContinuation(p.h.base, p.deps)).report;
  const reportCatalog = (value) => value.groups.find(({ group }) => group === catalog);
  const initial = await report();
  assert.equal(reportCatalog(initial).result.round, "r20");
  assert.equal(reportCatalog(initial).result.selection.apps.length, 7);
  assert.ok(initial.eligibleToRun.includes(catalog));
  const peerSlot = path.join(p.h.base, peer);
  let peerTree;
  if (withPeer) {
    assert.equal(await prepare(peer), 3);
    assert.equal(await launch(peer, (await preview(peer)).approvalSha256), 3);
    interruptDownload(peerSlot, peer, "r21");
    fs.writeFileSync(path.join(peerSlot, "receipts", "retained-download.json"), JSON.stringify({
      schema: "benchmark-retained-download/v1", binding: retainedDownloadBinding(readFleet(peerSlot, "r21")),
      operatorProofSha256: "e".repeat(64),
    }), { flag: "wx" });
    peerTree = treeHash(peerSlot);
  }
  const before = p.events().length;
  if (scenario === "current roster") {
    await assert.rejects(prepare(catalog, "r20"), /higher/);
    await assert.rejects(prepare(catalog, "r21", ["--offline-handoff"]), /offline|monitored/);
  }
  assert.equal(await prepare(catalog), 3);
  const current = path.join(p.h.base, catalog), manifest = readFleet(current, "r21");
  const { subject, approvalSha256 } = await preview(catalog);
  assert.ok(subject.fleet.selection.groups[0].apps.includes("proa"));
  assert.equal(subject.fleet.selection.groups[0].apps.length, 8);
  const { indexedCustody: [{ catalogResult }], peers } = subject.continuation;
  assert.equal(catalogResult.id, "900");
  assert.equal(catalogResult.archiveSha256, fileHash(oldArchive));
  if (withPeer) assert.deepEqual(peers.map(({ kind }) => kind), ["retained-download"]);
  assert.ok(!fs.existsSync(path.join(p.h.base, catalog, catalog, "groups-r21/state.json")), "preview must not create child state");
  assert.ok(!fs.existsSync(path.join(p.h.base, catalog, "launch-intent.json")), "preview must not consume the fleet intent");
  assert.equal(p.events().length, before);
  if (scenario === "missing peer") fs.writeFileSync(p.hosts, "[]");
  if (scenario === "renamed old host")
    fs.writeFileSync(p.hosts, JSON.stringify([{ id: 900, name: "renamed-catalog", tags: [], size_slug: "c-8",
      region: { slug: "sfo3" }, networks: { v4: [{ type: "public", ip_address: "192.0.2.200" }] } }]));
  if (scenario === "unstable census")
    fs.writeFileSync(p.hosts + ".census-next", JSON.stringify({ id: 800, name: "not-the-historical-host", tags: [] }));
  const result = await launch(catalog, approvalSha256);
  const trace = p.events().slice(before), state = p.saved(path.join(catalog, catalog));
  if (scenario === "current roster") {
    assert.equal(result, 3, JSON.stringify(p.output.at(-1)));
    assert.deepEqual(trace.filter(({ method }) => method === "POST").map(({ group }) => group), [catalog]);
    assert.equal(trace.some(({ method }) => method === "DELETE"), false);
    collected(current, manifest.manifest, catalog, state, new Date().toISOString());
    const after = await report(), row = reportCatalog(after);
    assert.equal(row.result.round, "r21");
    assert.deepEqual(row.attempts.map(({ round, outcome, matchesCurrentContract }) => [round, outcome, matchesCurrentContract]),
      [["r20", "verified", false], ["r21", "verified", true]]);
    assert.ok(!after.eligibleToRun.includes(catalog));
    await assert.rejects(prepare(catalog, "r22"), /already verified|already reserved/);
    const future = await futureCatalogController();
    try {
      const later = await future.controller.continuationAdmission(p.h.base, "mixed-production", {
        ...p.deps, inspect: () => assert.fail("unrelated admission must not replay Catalog evidence"),
      });
      assert.equal(later.rows.find(({ group }) => group === catalog).knownResult, true);
      const laterReport = (await future.controller.inspectContinuation(p.h.base, p.deps)).report;
      assert.equal(reportCatalog(laterReport).result.round, "r21");
      assert.deepEqual(reportCatalog(laterReport).attempts.map(({ round, outcome, matchesCurrentContract }) =>
        [round, outcome, matchesCurrentContract]), [["r20", "verified", false], ["r21", "verified", false]]);
      assert.ok(!laterReport.eligibleToRun.includes(catalog));
      await assert.rejects(future.fleet.fleetMain([...args(catalog, "r22"), "--prepare", "--commit", commit,
        "--ssh-key", "42", "--account-id", accountId, "--context", context], p.deps), /already verified|already reserved/);
      const intentPath = path.join(current, "launch-intent.json"), original = fs.readFileSync(intentPath);
      for (const forge of [
        (indexed) => { delete indexed.catalogResult; },
        (indexed) => { indexed.catalogResult.stateSha256 = "0".repeat(64); },
        (indexed) => { indexed.root = peerSlot; },
      ]) {
        const intent = JSON.parse(original);
        forge(intent.subject.continuation.indexedCustody[0]);
        intent.approvalSha256 = digest(JSON.stringify(intent.subject));
        fs.writeFileSync(intentPath, JSON.stringify(intent));
        try { await assert.rejects(future.controller.continuationAdmission(p.h.base, "mixed-production", p.deps), /duplicate verified group|Catalog.*lineage/); }
        finally { fs.writeFileSync(intentPath, original); }
      }
    } finally { future.close(); }
  } else {
    if (swapFile) assert.equal(fs.readFileSync(path.join(p.h.temp, "historical-swap-fired"), "utf8"), "swapped");
    assert.equal(trace.filter(({ method }) => method === "POST" || method === "DELETE").length, 0);
    assert.equal(result, 2);
    assert.equal(state.createIntentAt, undefined);
    const refusal = { "missing peer": /owned droplet missing/, "renamed old host": /deleted historical Catalog host is listed/,
      "unstable census": /pre-create census incomplete/, "archive changed at dispatch": /local custody or cancellation refused create before dispatch/,
      ...Object.fromEntries([...Object.keys(archiveOpenRaces), ...Object.keys(evidenceOpenRaces)]
        .map((key) => [key, /local custody or cancellation refused create before dispatch/])) }[scenario];
    assert.match(p.refusals().flat().join("\n"), refusal);
    if (scenario === "unstable census")
      assert.equal(trace.filter(({ path }) => path?.startsWith("/v2/droplets?")).length, 1, "do not retake the census");
    if (scenario === "archive changed at dispatch") {
      assert.ok(!fs.readFileSync(oldArchive).equals(oldBytes), "fault happened only after create intent");
      fs.writeFileSync(oldArchive, oldBytes);
    }
    if (onArchiveOpen) {
      const target = path.join(retained, onArchiveOpen);
      assert.equal(JSON.parse(fs.readFileSync(target)).approvalSha256, "0".repeat(64), "competing custody was not removed");
      assert.equal(state.status, "reserved", "positively unsent create returned to reserved");
      fs.unlinkSync(target);
    }
    if (swapFile) {
      assert.equal(state.status, "reserved", "positively unsent create returned to reserved");
      const changed = Buffer.from("swapped during evidence hash");
      assert.deepEqual(fs.readFileSync(swapFile), swapEvidence === "late-archive" ? Buffer.concat([swapBytes, changed]) : changed);
      fs.writeFileSync(swapFile, swapBytes);
    }
  }
  assert.equal(trace.some(({ group }) => group === peer), false);
  if (withPeer) assert.equal(treeHash(peerSlot), peerTree);
  assert.deepEqual(fs.readFileSync(manifest.path), manifest.bytes);
  assert.deepEqual(fs.readFileSync(index), indexBytes);
  assert.equal(treeHash(retained), oldTree);
});

for (const scenario of ["hash only", "reorder only", "not deleted", "wrong pin", "missing pin", "changed tree", "missing archive", "missing measured checkout"]) test(`indexed Catalog refuses ${scenario}`, { timeout: 30000 }, async (t) => {
  const p = fixture(t), catalog = "catalog-page";
  const { index, oldArchive } = retainCatalogFixture(p, (apps) => {
    if (scenario === "hash only") return apps;
    if (scenario === "reorder only") return [...apps].reverse();
    return apps.filter((app) => app !== "proa");
  });
  const local = path.dirname(oldArchive), statePath = path.join(local, "state.json");
  if (scenario === "not deleted") {
    const state = JSON.parse(fs.readFileSync(statePath));
    delete state.destroyedAt;
    fs.writeFileSync(statePath, JSON.stringify(state));
  }
  if (scenario === "wrong pin" || scenario === "missing pin") {
    const entries = JSON.parse(fs.readFileSync(index));
    if (scenario === "missing pin") delete entries[0].archives[catalog];
    else entries[0].archives[catalog] = "0".repeat(64);
    fs.writeFileSync(index, JSON.stringify(entries));
  }
  if (scenario === "changed tree") fs.appendFileSync(path.join(local, "evidence-Synthetic/run.log"), "changed");
  if (scenario === "missing archive") fs.unlinkSync(oldArchive);
  if (scenario === "missing measured checkout") delete p.deps.inspect;
  const error = { "hash only": /already verified/, "reorder only": /already verified/, "not deleted": /must be verified and deleted/,
    "wrong pin": /archive pin differs/, "missing pin": /already verified/, "changed tree": /strictly equal/, "missing archive": /ENOENT/,
    "missing measured checkout": /ENOENT|measured checkout/ }[scenario];
  await assert.rejects(fleetMain(["r21", "--continuation-root", p.h.base, "--group", catalog, "--prepare",
    "--commit", commit, "--ssh-key", "42", "--account-id", accountId, "--context", context], p.deps), error);
  assert.ok(!fs.existsSync(path.join(p.h.base, catalog)));
  assert.deepEqual(p.events(), []);
});

test("unrelated admission never replays the changed indexed Catalog roster", async (t) => {
  const p = fixture(t);
  const { oldArchive } = retainCatalogFixture(p, (apps) => apps.filter((app) => app !== "proa"));
  fs.unlinkSync(oldArchive);
  p.deps.inspect = () => assert.fail("unrelated archives must not be replayed");
  const { subject, rows } = await continuationAdmission(p.h.base, "mixed-production", p.deps);
  assert.ok(!Object.hasOwn(subject.indexedCustody[0], "catalogResult"));
  assert.equal(rows.find(({ group }) => group === "catalog-page").knownResult, true);
  assert.deepEqual(p.events(), []);
});

test("two verified indexed Catalog results cannot open a current roster slot", async (t) => {
  const p = fixture(t), catalog = "catalog-page";
  const { index, retained, oldArchive, before } = retainCatalogFixture(p, (apps) => apps.filter((app) => app !== "proa"));
  const duplicate = path.join(p.h.temp, "second-retained");
  fs.cpSync(retained, duplicate, { recursive: true });
  const entries = JSON.parse(fs.readFileSync(index));
  entries.push({ ...entries[0], root: duplicate });
  fs.writeFileSync(index, JSON.stringify(entries));
  const statePath = path.join(duplicate, path.relative(retained, path.dirname(oldArchive)), "state.json");
  const state = JSON.parse(fs.readFileSync(statePath));
  fs.writeFileSync(statePath, JSON.stringify({ ...state, id: "901", ip: "192.0.2.201" }));
  const [folder, replay] = before.entries().next().value;
  before.set(path.join(duplicate, path.relative(retained, folder)), replay);
  await assert.rejects(continuationAdmission(p.h.base, catalog, p.deps), /duplicate verified group: catalog-page/);
  await assert.rejects(inspectContinuation(p.h.base, p.deps), /duplicate verified group: catalog-page/);
  assert.deepEqual(p.events(), []);
});

test("continuation schedules around pinned catalog and retired JSON without replaying either", { timeout: 60000 }, async (t) => {
  const p = fixture(t), catalog = "catalog-page", json = "json-api", next = "localized-marketplace";
  const { before, retained, index, history, oldFleet, saved, oldArchive, oldBytes, oldTree, collected, at } = retainCatalogFixture(p);
  const args = (group) => ["r21", "--continuation-root", p.h.base, "--group", group];
  const prepare = (group) => [...args(group), "--prepare", "--commit", commit, "--ssh-key", "42", "--account-id", accountId, "--context", context];
  const preview = (group) => fleetMain([...args(group), "--detach", "--print-approval"], p.deps);
  const detached = (group, hash) => fleetMain([...args(group), "--detach", "--approve-reviewed-merged-ready", hash], p.deps);
  const initial = (await inspectContinuation(p.h.base, p.deps)).report;
  assert.equal(initial.groups.filter((row) => row.result).length, 1);
  assert.equal(initial.eligibleToRun.length, groupNames.length - 1);
  assert.ok(!initial.eligibleToRun.includes(catalog));
  const replay = p.deps.inspect;
  fs.appendFileSync(oldArchive, "changed");
  await assert.rejects(inspectContinuation(p.h.base, p.deps), /retained catalog-page/);
  let admissionReplay = 0;
  p.deps.inspect = () => { admissionReplay++; assert.fail("admission must not replay another group"); };
  await assert.rejects(fleetMain(prepare(catalog), p.deps), /already verified/);
  assert.deepEqual(p.events(), []);
  const onlyC8 = syntheticPlacement(["sfo3"]); onlyC8.sizes.pop(); onlyC8.regions[0].sizes = [];
  p.deps.catalogProvider = syntheticCatalogProvider(onlyC8);
  assert.equal(await fleetMain(prepare(json), p.deps), 3);
  await assert.rejects(fleetMain(["r21", "--fleet-root", path.join(p.h.base, json), "--detach", "--print-approval"], p.deps), /use continuation detach/);
  assert.equal(await preview(json), 3);
  const jsonApproval = p.output.at(-1).approvalSha256;
  p.deps.main = async () => 2; // Consume a real-shaped independent intent without creating anything.
  assert.equal(await detached(json, jsonApproval), 2);
  delete p.deps.main;
  const jsonRoot = path.join(p.h.base, json), jsonFleet = readFleet(jsonRoot, "r21").manifest;
  unusedRetirement(jsonRoot, jsonFleet, json);
  const reused = path.join(jsonRoot, ".fleet-operation.lock");
  fs.writeFileSync(reused, JSON.stringify({ pid: process.pid, approvalSha256: jsonApproval }));
  const retainedJson = treeHash(jsonRoot);
  const running = "mixed-production", binding = history.jobs.find(({ group }) => group === running);
  const runningPath = path.join(retained, running, "groups-r20");
  fs.mkdirSync(runningPath, { recursive: true });
  fs.writeFileSync(path.join(runningPath, "state.json"), JSON.stringify({
    ...reservation({ round: history.round, commit: history.commit, token: binding.token, fleet: history, group: running }, at),
    fleet: oldFleet, status: "running", createIntentAt: at, id: "902", ip: "192.0.2.202", provider: history.provider, fullGroupQualified: false,
  }));
  const beforePreview = p.events().length;
  assert.equal(await fleetMain(prepare(next), p.deps), 3);
  assert.equal(await preview(next), 3);
  const { approvalSha256, subject } = p.output.at(-1);
  assert.deepEqual(subject.jobs.map((job) => job.group), [next]);
  assert.deepEqual(subject.fleet.selection.groups, [history.selection.groups.find(({ group }) => group === next)]);
  assert.deepEqual(subject.continuation.verified, []);
  assert.deepEqual(subject.continuation.unconfirmed, [{ group: running, round: history.round, accountId,
    manifestSha256: fileHash(path.join(retained, "fleet-r20.json")), stateSha256: fileHash(path.join(runningPath, "state.json")), id: "902" }]);
  assert.equal(p.events().length, beforePreview, "prepare/preview have no child/provider mutation path");
  assert.ok(!fs.existsSync(path.join(p.h.base, next, "launch-intent.json")));
  delete p.deps.inspect; // There is no measured checkout to load and the old archive is still corrupt.
  assert.equal(await preview(next), 3);
  assert.equal(p.output.at(-1).approvalSha256, approvalSha256);
  assert.equal(await detached(next, approvalSha256), 3, JSON.stringify(p.output.at(-1)));
  assert.equal(admissionReplay, 0);
  assert.equal(treeHash(jsonRoot), retainedJson, "scheduler did not change the retired slot or its reused-PID lock");
  assert.deepEqual(p.events().filter((row) => row.method === "POST").map(({ group, body }) => [group, body.size]), [[next, "c-8"]]);
  await assert.rejects(detached(next, approvalSha256), /unresolved custody|already attempted/);
  fs.unlinkSync(reused); // Historical lock interpretation is a separate report-only concern.
  fs.unlinkSync(path.join(runningPath, "state.json"));
  fs.rmdirSync(runningPath); fs.rmdirSync(path.dirname(runningPath));
  fs.writeFileSync(oldArchive, oldBytes);
  p.deps.inspect = replay;
  const job = path.join(p.h.base, next), fleet = readFleet(job, "r21").manifest;
  const state = JSON.parse(fs.readFileSync(path.join(job, next, "groups-r21/state.json")));
  const at2 = "2026-11-21T00:00:00.000Z";
  collected(job, fleet, next, state, at2); fs.writeFileSync(p.hosts, "[]");
  const report = (await inspectContinuation(p.h.base, { repo: p.h.repo, inspect: p.deps.inspect })).report;
  assert.equal(report.status, "incomplete"); assert.equal(report.publishableBaseline, false);
  assert.deepEqual(report.groups.map(({ group }) => group), groupNames);
  for (const [round, measuredCommit, date, group] of [["r20", history.commit, at, catalog], ["r21", commit, at2, next]]) {
    const i = groupNames.indexOf(group);
    assert.equal(report.groups[i].outcome, "verified", JSON.stringify(report.groups[i]));
    const result = report.groups[i].result;
    assert.deepEqual([result.round, result.commit, result.campaignCreatedAt, result.baseEffectiveOptions], [round, measuredCommit, date, { fixture: group }]);
  }
  assert.equal(report.groups[0].result.matchesCurrentContract, false);
  assert.deepEqual(report.groups[0].result.selection, saved.selection.groups[0]);
  assert.equal(report.groups[0].result.archiveSha256, saved.archiveSha256);
  assert.equal(report.groups[groupNames.indexOf(next)].result.matchesCurrentContract, true);
  assert.equal(report.groups[0].result.appOutcomes.find((app) => app.app === "express").comparisonEligible, false);
  await assert.rejects(fleetMain(prepare(next), p.deps), /already verified/);
  const pending = "hardening", historical = path.join(retained, catalog, "groups-r20", "state.json");
  const original = fs.readFileSync(historical), unconfirmed = { ...saved, destroyedAt: undefined };
  fs.writeFileSync(historical, JSON.stringify(unconfirmed));
  try {
    await assert.rejects(fleetMain(prepare(pending).map((part) => part === accountId ? "user:foreign" : part), p.deps), /same provider account/);
    assert.equal(await fleetMain(prepare(pending), p.deps), 3);
    assert.equal(await preview(pending), 3);
    const approval = p.output.at(-1);
    assert.deepEqual(approval.subject.continuation.unconfirmed, [{ group: catalog, round: history.round, accountId,
      manifestSha256: fileHash(path.join(retained, "fleet-r20.json")), stateSha256: fileHash(historical), id: saved.id }]);
    const beforeCensus = p.events().length;
    fs.writeFileSync(historical, JSON.stringify({ ...unconfirmed, id: "901" }));
    await assert.rejects(detached(pending, approval.approvalSha256), /exact-approval-required/);
    assert.equal(p.events().length, beforeCensus, "changed historical identity cannot reach provider");
    fs.writeFileSync(historical, JSON.stringify(unconfirmed));
    fs.writeFileSync(p.hosts, JSON.stringify([{ id: Number(saved.id), name: "renamed-unrelated-looking", tags: [] }]));
    assert.equal(await detached(pending, approval.approvalSha256), 2);
    const trace = p.events().slice(beforeCensus).filter(({ boundary }) => boundary === "provider");
    assert.deepEqual(trace.map(({ method, path }) => [method, path]), [
      ["GET", "/v2/account"], ["GET", "/v2/droplets?page=1&per_page=200"], ["GET", "/v2/account"],
    ]);
    assert.equal(p.saved(path.join(pending, pending)).createIntentAt, undefined);
  } finally { fs.writeFileSync(historical, original); fs.writeFileSync(p.hosts, "[]"); }
  const fork = path.join(p.h.temp, "incomplete-reindex"); fs.mkdirSync(fork);
  fs.writeFileSync(path.join(fork, "index.json"), JSON.stringify([{ root: job, checkout: p.h.repo, round: fleet.round, commit,
    archives: { [next]: report.groups[groupNames.indexOf(next)].result.archiveSha256 } }]));
  await assert.rejects(inspectContinuation(fork, { repo: p.h.repo, inspect: p.deps.inspect }), /stay in their original continuation root/);
  assert.equal(treeHash(retained), oldTree, "historical bytes untouched");
});

for (const [retry, change] of [
  ...["none", "cleanup lock", "late account lock", "reservation bytes", "renamed host", "offline archive", "offline archive, lock after intent"].map((change) => [false, change]),
  ...["none", "late account lock", "archive bytes", "renamed host"].map((change) => [true, change]),
]) test(`stopped ${retry ? "predecessor" : "sibling"}, after intent: ${change}`, { timeout: retry ? 90000 : 60000 }, async (t) => {
  const group = retry ? "recoverable-live" : "fullstack-browser", other = "hardening", lockAfterIntent = change === "offline archive, lock after intent";
  // The second interruption poll after intent is the transport checkpoint.
  const p = fixture(t, "ssh-late", undefined, lockAfterIntent ? {
    path: [group, group, "groups-r21", "operation.lock"], group: other, afterIntent: 2,
  } : undefined);
  const old = path.join(p.h.base, group), target = retry ? group : other, oldRound = retry ? "r20" : "r21", round = "r21";
  const slot = path.join(p.h.base, retry ? `${group}--${round}` : other);
  const historical = retry ? "b".repeat(40) : commit;
  const oldDeps = retry ? { ...p.deps,
    spawn: (binary, argv) => binary === "git" && argv[0] === "rev-parse" && argv[1] === "HEAD"
      ? { status: 0, stdout: historical } : p.deps.spawn(binary, argv),
    // Only seed the consumed predecessor intent at a synthetic commit. The
    // new round uses the original role preflight and production worker.
    plan: (options, deps) => productionPlan(options, { ...deps, roleCheck: () => [] }),
  } : p.deps;
  fs.writeFileSync(path.join(p.h.base, "index.json"), "[]");
  const args = (g, round) => [round, "--continuation-root", p.h.base, "--group", g];
  const prepare = (g, r, source = commit, deps = p.deps, account = accountId) => fleetMain([...args(g, r), "--prepare", "--commit", source,
    "--ssh-key", "42", "--account-id", account, "--context", context], deps);
  const approve = async (g, round, deps = p.deps) => {
    assert.equal(await fleetMain([...args(g, round), "--detach", "--print-approval"], deps), 3);
    return [...args(g, round), "--detach", "--approve-reviewed-merged-ready", p.output.at(-1).approvalSha256];
  };
  assert.equal(await prepare(group, oldRound, historical, oldDeps), 3);
  assert.equal(await fleetMain(await approve(group, oldRound, oldDeps), { ...oldDeps, main: async () => 2 }), 2);
  const fleet = readFleet(old, oldRound).manifest;
  const state = reservation({ round: oldRound, commit: historical, token: fleet.jobs[0].token, group, fleet });
  const local = path.join(old, group, `groups-${oldRound}`);
  fs.mkdirSync(local, { recursive: true });
  Object.assign(state, { status: "starting", provider: fleet.provider, fullGroupQualified: false, id: "701", ip: "192.0.2.1",
    createIntentAt: state.createdAt, control: { schema: "benchmark-control-ledger/v1", helperSha256: guardianSha256,
      ledger: [], sealed: [], monitor: { schema: "benchmark-supervised-control/v1", id: "1".repeat(32), phase: "pending" } } });
  for (const command of [`systemctl start ${state.unit}`, unitQuery(state)])
    state.control.ledger.push({ request: controlRequest(state, "ssh", [command], 60000, "bootstrap"), localTerminal: true, code: 0 });
  const save = () => fs.writeFileSync(path.join(local, "state.json"), JSON.stringify(state));
  save();
  await assert.rejects(prepare(other, "r22"), /unresolved custody/);
  if (retry) await assert.rejects(prepare(group, round), /unresolved custody/);
  const evidence = path.join(local, "evidence-Synthetic"), tar = path.join(local, "results.tgz");
  const exitFile = path.join(evidence, "exit-code");
  fs.mkdirSync(evidence); fs.writeFileSync(exitFile, "124\n");
  const bytes = archive([{ name: "exit-code", body: "124\n" }]);
  Object.assign(state, { preBootstrapTerminal: { hostId: state.id, ip: state.ip, monitorId: state.control.monitor.id,
    invocation: state.control.ledger.at(-1).request.invocation.id, stdout: `Id=${state.unit}\nLoadState=loaded\nFragmentPath=/etc/systemd/system/${state.unit}\nActiveState=failed\nRestart=no\nMainPID=0\nExecMainCode=1\nExecMainStartTimestamp=Fri 2026-11-13 01:00:00 UTC\n` },
    evidence: "evidence-Synthetic", extractionAttempts: ["evidence-Synthetic"], archiveSha256: digest(bytes), evidenceSha256: treeHash(evidence) });
  save();
  if (retry) await assert.rejects(prepare(group, round), /ENOENT/);
  fs.writeFileSync(tar, bytes);
  const original = treeHash(old);
  if (retry) {
    await assert.rejects(prepare(group, round, historical, oldDeps), /different measured commit/);
    await assert.rejects(prepare(group, round, commit, p.deps, "user:other-account"), /same provider account/);
    await assert.rejects(prepare(group, oldRound), /higher round/);
    assert.ok(!fs.existsSync(slot));
  } else await assert.rejects(prepare(group, "r22"), /different measured commit/);
  if (retry && change === "none") {
    const zeroExit = archive([{ name: "exit-code", body: "0\n" }]);
    fs.writeFileSync(tar, zeroExit); fs.writeFileSync(exitFile, "0\n");
    state.archiveSha256 = digest(zeroExit); state.evidenceSha256 = treeHash(evidence); save();
    await assert.rejects(prepare(group, round), /nonzero setup exit/);
    assert.ok(!fs.existsSync(slot), "a zero exit must not reserve a successor");
    fs.writeFileSync(tar, bytes); fs.writeFileSync(exitFile, "124\n");
    state.archiveSha256 = digest(bytes); state.evidenceSha256 = treeHash(evidence); save();

    const campaign = path.join(evidence, "campaign"), entry = path.join(campaign, "entry");
    const originalEvidence = state.evidenceSha256;
    fs.mkdirSync(campaign); fs.writeFileSync(entry, "unexpected campaign evidence");
    state.evidenceSha256 = treeHash(evidence); save();
    await assert.rejects(prepare(group, round), /setup attempt entered the campaign/);
    fs.unlinkSync(entry); fs.rmdirSync(campaign); state.evidenceSha256 = originalEvidence; save();
    assert.equal(treeHash(old), original);
  }
  assert.equal(await prepare(target, round), 3);
  if (retry) {
    await assert.rejects(prepare(group, "r22", historical, oldDeps), /different measured commit/);
    await assert.rejects(approve(group, oldRound, oldDeps), /group round not prepared/);
    const deps = { repo: p.h.repo, inspect: syntheticInspection };
    const selected = (await continuationAdmission(p.h.base, group, deps)).rows.find((row) => row.group === group);
    const siblingView = (await continuationAdmission(p.h.base, other, deps)).rows.find((row) => row.group === group);
    const reported = (await inspectContinuation(p.h.base, deps)).report.groups.find((row) => row.group === group);
    for (const row of [selected, siblingView, reported]) {
      assert.equal(row.outcome, "prepared");
      assert.deepEqual(row.attempts.map(({ round, outcome }) => [round, outcome]), [
        [oldRound, "setup-failed-needs-census"], [round, "prepared"],
      ]);
    }
  }
  const approved = await approve(target, round);
  const census = p.output.at(-1).subject.continuation.unconfirmed;
  assert.deepEqual(census, [{ group, round: oldRound, accountId, manifestSha256: fileHash(path.join(old, `fleet-${oldRound}.json`)),
    stateSha256: fileHash(path.join(local, "state.json")), id: state.id, root: old, launch: fileHash(path.join(old, "launch-intent.json")) }]);
  const offline = change.startsWith("offline archive") ? [tar, evidence] : [];
  for (const payload of offline) fs.renameSync(payload, payload + ".offline");
  const lock = path.join(local, "operation.lock");
  if (change === "late account lock") fs.writeFileSync(p.hosts + ".late-lock", lock);
  if (change === "cleanup lock") {
    const open = fs.openSync;
    const mock = t.mock.method(fs.default, "openSync", (file, ...args) => {
      const fd = open(file, ...args);
      if (file === tar) fs.writeFileSync(lock, "hash in progress", { flag: "wx" });
      return fd;
    });
    syncBuiltinESMExports();
    try { assert.throws(() => recheckSetupAttempt(p.h.base, census[0]), /setup attempt recovery started/); }
    finally { mock.mock.restore(); syncBuiltinESMExports(); }
    fs.unlinkSync(lock);
  }
  let reached = false;
  p.deps.WorkerClass = class extends p.deps.WorkerClass {
    constructor(entry, options) {
      assert.ok(fs.existsSync(path.join(slot, "launch-intent.json")));
      if (change === "cleanup lock") fs.writeFileSync(lock, JSON.stringify({ pid: process.pid }), { flag: "wx" });
      if (change === "reservation bytes") fs.appendFileSync(path.join(local, "state.json"), "\n");
      if (change === "archive bytes") fs.appendFileSync(tar, "changed");
      if (change === "renamed host") fs.writeFileSync(p.hosts, JSON.stringify([{ id: 701, name: "renamed", tags: [] }]));
      reached = true;
      super(entry, options);
    }
  };
  const canCreate = ["none", "offline archive"].includes(change);
  const code = await fleetMain(approved, p.deps);
  assert.ok(reached);
  const trace = p.events().filter(({ boundary }) => boundary === "provider");
  assert.ok(trace.some(({ method, path }) => method === "GET" && path.startsWith("/v2/droplets?")));
  if (lockAfterIntent) {
    assert.ok(fs.existsSync(lock), "sibling acquired custody after the child saved its create intent");
    assert.equal(trace.filter(({ method }) => method === "POST").length, 0, "changed stopped-setup custody must never reach POST");
    assert.ok(p.refusals().flat().some((message) => /local custody or cancellation refused create before dispatch/.test(message)));
  }
  assert.equal(code, canCreate ? 3 : 2);
  if (canCreate) assert.deepEqual(trace.filter(({ method }) => method === "POST").map(({ group }) => group), [target]);
  else {
    assert.ok(trace.every(({ method }) => method === "GET"), "no provider mutation after handoff");
    const saved = JSON.parse(fs.readFileSync(path.join(slot, target, `groups-${round}`, "state.json")));
    assert.equal(saved.createIntentAt, undefined);
    assert.equal(saved.status, "reserved");
  }
  if (change === "cleanup lock" || change === "late account lock" || lockAfterIntent) fs.unlinkSync(lock);
  if (change === "reservation bytes") save();
  if (change === "archive bytes") fs.writeFileSync(tar, bytes);
  for (const payload of offline) fs.renameSync(payload + ".offline", payload);
  assert.equal(treeHash(old), original);
});

function externalFailureFixture(p) {
  const root = p.h.base;
  const args = (r, g) => [r, "--continuation-root", root, "--group", g];
  const prepare = (r, g, source = commit, deps = p.deps, account = accountId, extra = []) =>
    fleetMain([...args(r, g), "--prepare", "--commit", source, "--ssh-key", "42", "--account-id", account, "--context", context, ...extra], deps);
  const approve = async (r, g, deps = p.deps) => {
    assert.equal(await fleetMain([...args(r, g), "--detach", "--print-approval"], deps), 3);
    return [...args(r, g), "--detach", "--approve-reviewed-merged-ready", p.output.at(-1).approvalSha256];
  };
  async function seed(group = "json-api", round = "r20", posted = false, orphaned = false, auditSelection,
    { stoppedAuditWait = false, collectedPreplan = false, source = commit, sshKeepalive = false } = {}) {
    const seedDeps = source === commit ? p.deps : { ...p.deps,
      spawn: (binary, argv) => binary === "git" && argv[0] === "rev-parse" && argv[1] === "HEAD"
        ? { status: 0, stdout: source } : p.deps.spawn(binary, argv),
      plan: (options, deps) => productionPlan(options, { ...deps, roleCheck: () => [] }) };
    assert.equal(await prepare(round, group, source, seedDeps), 3);
    assert.equal(await fleetMain(await approve(round, group, seedDeps), { ...seedDeps, main: async () => {
      if (!posted) return 2;
      throw Object.assign(new Error("provider read refused"), { controlUncertain: true, controllerStage: "provider-settlement",
        providerDiagnostic: { code: "create-action-request" } });
    } }), 2);
    const old = path.join(root, group), stateRoot = path.join(old, group), local = path.join(stateRoot, `groups-${round}`);
    fs.mkdirSync(local, { recursive: true });
    const fleet = readFleet(old, round), manifest = fleet.manifest, token = manifest.jobs[0].token;
    const at = "2026-11-23T00:00:00.000Z", monitorId = "a".repeat(32);
    const monitorBinding = { round, commit: source, token, helperSha256: guardianSha256 };
    const app = { ...registration, id: monitorId, binding: monitorBinding,
      ...(orphaned || stoppedAuditWait || collectedPreplan ? { host: { ...registration.host, hostname: manifest.jobs[0].name } } : {}) }, closedAtMs = Date.parse(at);
    const recoverAfterMs = closedAtMs + 2 * streamLimits.leaseMs;
    const initial = { ...reservation({ round, commit: source, group, token, fleet: manifest }, at),
      createIntentAt: at, provider: manifest.provider, fullGroupQualified: false };
    const monitor = { schema: "benchmark-supervised-control/v1", id: monitorId };
    const markedCatalog = posted && group === "catalog-page";
    const state = posted ? { ...initial, ...(group !== "fullstack-browser" ? { skipHostChromium: true } : {}),
      status: "creating", createPending: { dropletId: "701", actionId: "801" },
      ...(markedCatalog ? { quietBootstrap: "prelogin", rootSessionDiagnostic: true, boundedBootstrapApt: true, suspendBootstrapNeedrestart: true } : {}),
      ...(sshKeepalive ? { quietBootstrap: "prelogin", sshKeepalive: true } : {}),
      control: { schema: "benchmark-control-ledger/v1", helperSha256: guardianSha256, ledger: [], sealed: [],
        monitor: { ...monitor, phase: "pending" } } } : { ...initial, status: "running",
      id: "701", ip: "192.0.2.1",
      control: { schema: "benchmark-control-ledger/v1", helperSha256: guardianSha256, ledger: [], sealed: ["bootstrap"],
        monitor: { ...monitor, phase: orphaned ? "live" : "invalid", registrationSha256: digest(JSON.stringify(app)) } } };
    if (!posted) {
      const add = (command, epoch, seal, code) => state.control.ledger.push({
        request: controlRequest(state, "ssh", [command], 60000, epoch, seal),
        localTerminal: code !== undefined, ...(code === undefined ? {} : { code }),
      });
      add(`systemctl start ${state.unit}`, "bootstrap", stoppedAuditWait || collectedPreplan ? undefined : [], 0);
      if (collectedPreplan) {
        const key = "synthetic launch key";
        state.launchHostKeySha256 = digest(key);
        fs.writeFileSync(path.join(local, "known_hosts"), key);
        add(":", "bootstrap", state.control.ledger.map(({ request }) => request.invocation), 0);
        const line = remoteFiles(state)["job.sh"].split("\n").findIndex((row) =>
          row.startsWith("node 'bench/workloads/isolated/campaign-entry.mjs' ")) + 1;
        assert.ok(line > 1);
        const evidence = "evidence-test", tar = path.join(local, "results.tgz");
        const wrapper = archive([{ name: "campaign/" }, { name: "host.txt", body: "synthetic host\n" },
          { name: "run.log", body: `benchmark job failed: stage=native-entry line=${line} exit=2\n` },
          { name: "exit-code", body: "2\n" }]);
        fs.writeFileSync(tar, wrapper);
        fs.writeFileSync(tar + ".download", wrapper);
        fs.mkdirSync(path.join(local, evidence));
        const archiveSha256 = digest(wrapper), evidenceSha256 = await extractArchive(tar, path.join(local, evidence), archiveSha256);
        Object.assign(state, { evidence, evidenceSha256, archiveSha256, extractionAttempts: [evidence] });
      }
      if (stoppedAuditWait) {
        state.bootstrapReady = { observedAt: at, sha256: "b".repeat(64) };
        const key = "synthetic launch key";
        state.launchHostKeySha256 = digest(key);
        fs.writeFileSync(path.join(local, "known_hosts"), key);
        for (let i = 1; i < 21; i++) add(unitQuery(state), "bootstrap", undefined, 0);
        add(":", "bootstrap", state.control.ledger.map(({ request }) => request.invocation), 0);
        add(unitQuery(state) + " --all --property=Job --property=SubState --property=ControlPID", "collection");
      }
      for (const [name, value] of Object.entries(orphaned ? { "monitor-registration.json": app } : { "monitor-registration.json": app,
        "monitor-invalid.json": { id: monitorId, binding: monitorBinding, publicationRevoked: true, ...(stoppedAuditWait || collectedPreplan ? { remoteTerminal: false } : {}) },
        "monitor-local-closed.json": { id: monitorId, binding: monitorBinding, remoteDrained: false, closedAtMs, recoverAfterMs,
          ...(stoppedAuditWait || collectedPreplan ? { code: 255, signal: null } : {}) } }))
        fs.writeFileSync(path.join(local, name), JSON.stringify(value));
      fs.writeFileSync(path.join(local, "monitor-journal.jsonl"), JSON.stringify({ schema: "benchmark-control-frame/v1", id: monitorId,
        kind: "registered", sequence: 1, payload: app }) + "\n");
      if (collectedPreplan) fs.appendFileSync(path.join(local, "monitor-journal.jsonl"),
        JSON.stringify({ kind: "local-closed", code: 255, signal: null, remoteTerminal: false }) + "\n");
      if (orphaned || stoppedAuditWait) {
        const journal = path.join(local, "monitor-journal.jsonl");
        const frame = (kind, sequence, payload) => ({ schema: "benchmark-control-frame/v1", id: monitorId, kind, sequence, payload });
        const audit = syntheticDelivery(group);
        if (auditSelection) audit.bundle.receipts = auditSelection(audit.bundle.receipts);
        const identities = audit.bundle.receipts.map((r) => r.identity);
        const prefix = group === "json-api" ? "json" : "mixed";
        const subject = { schema: `benchmark-${prefix}-audit-subject/v1`, commit: source, campaignSha256: "f".repeat(64),
          ...(stoppedAuditWait ? { round: jsonPreparationRound(round) } : {}),
          ...(group === "json-api" ? { identities } : { requests: identities.map((identity) => ({ identity })) }) };
        const ready = { campaign: `${round}-0123456789abcdef`, group, subjectSha256: deploymentSha256(subject) };
        audit.subjectSha256 = audit.review.subjectSha256 = ready.subjectSha256;
        const queued = JSON.stringify(audit);
        const frames = [frame("progress", 4, { round, state: "active",
          ...(stoppedAuditWait ? { campaign: ready.campaign, campaignSha256: subject.campaignSha256 } : {}) }),
          frame("audit-begin", 8, ready),
          frame("audit-end", 9, { group, subjectSha256: ready.subjectSha256 }),
          ...(orphaned ? [frame("delivery-sealed", 10, { ...ready, bytes: Buffer.byteLength(queued), sha256: digest(queued) })] : []),
          { kind: "peer-lease", id: monitorId, atMs: closedAtMs },
          ...(stoppedAuditWait ? [{ kind: "local-closed", code: 255, signal: null, remoteTerminal: false }] : [])];
        fs.appendFileSync(journal, frames.map((row) => JSON.stringify(row)).join("\n") + "\n");
        fs.mkdirSync(path.join(local, "monitor-audit-" + group));
        fs.writeFileSync(path.join(local, `monitor-audit-${group}`, `${prefix}-audit-subject.json`), JSON.stringify({ ...subject, subjectSha256: ready.subjectSha256 }));
        fs.writeFileSync(path.join(local, "monitor-audit-" + group + "-ready.json"), JSON.stringify(ready));
        if (orphaned) fs.writeFileSync(path.join(local, "monitor-delivery-" + group + ".json"), queued);
      }
    }
    fs.writeFileSync(path.join(local, "state.json"), JSON.stringify(state));
    const owner = spawnSync(process.execPath, ["-e", ""], { timeout: 5000 });
    assert.equal(owner.status, 0);
    const pid = owner.pid;
    fs.writeFileSync(path.join(old, ".fleet-operation.lock"), JSON.stringify({ pid, approvalSha256: readLaunchIntent(fleet).approvalSha256 }));
    fs.writeFileSync(path.join(stateRoot, ".groups-launch.lock"), JSON.stringify({ pid, round }));
    fs.writeFileSync(path.join(local, "operation.lock"), JSON.stringify({ pid, at }));
    if (stoppedAuditWait) {
      const recovery = spawnSync(process.execPath, ["-e", ""], { timeout: 5000 });
      assert.equal(recovery.status, 0);
      assert.notEqual(recovery.pid, pid);
      fs.writeFileSync(path.join(local, "stream-recovery.lock"), JSON.stringify({ pid: recovery.pid, at: new Date(recoverAfterMs).toISOString() }));
    }
    if (posted) {
      const outer = path.join(root, continuationLock);
      assert.ok(fs.existsSync(outer), "the original outer lock is retained");
      await assert.rejects(prepare("r21", "hardening"), /EEXIST/);
      fs.unlinkSync(outer); // Synthetic operator, after independent process-tree review.
      await assert.rejects(prepare("r21", "hardening"), /unresolved custody|ESRCH/);
    }
    const binding = collectedPreplan ? await collectedPreplanFailureBinding(fleet) : externalFailedHostBinding(fleet, { orphaned, stoppedAuditWait });
    if (orphaned) {
      assert.throws(() => externalFailedHostBinding(fleet), /invalid attempt/);
      const journal = path.join(local, "monitor-journal.jsonl"), original = fs.readFileSync(journal);
      for (const [suffix, refusal] of [
        [JSON.stringify({ kind: "peer-lease", id: monitorId, atMs: Date.now() }) + "\n", /expired peer lease/],
        [JSON.stringify({ schema: "benchmark-control-frame/v1", id: monitorId, kind: "terminal", sequence: 11, payload: {} }) + "\n", /journal requires reconciliation/],
        ["{", /incomplete monitor journal/],
      ]) {
        fs.appendFileSync(journal, suffix);
        assert.throws(() => externalFailedHostBinding(fleet, { orphaned }), refusal);
        fs.writeFileSync(journal, original);
      }
      const delivered = path.join(local, `monitor-delivery-${group}.json`);
      const delivery = fs.readFileSync(delivered);
      fs.writeFileSync(delivered, "{ }");
      assert.throws(() => externalFailedHostBinding(fleet, { orphaned }), /saved audit delivery differs/);
      fs.writeFileSync(delivered, delivery);
      const rows = original.toString("utf8").trimEnd().split("\n").map((row) => JSON.parse(row));
      const writeJournal = (entries) => fs.writeFileSync(journal, entries.map((row) => JSON.stringify(row)).join("\n") + "\n");
      const envelope = JSON.parse(delivery), receipts = envelope.bundle.receipts;
      const withReceipts = (receipts) => JSON.stringify({ ...envelope, bundle: { ...envelope.bundle, receipts } });
      const changedIdentity = { ...receipts[0], identity: { ...receipts[0].identity, imageId: "different-image" } };
      for (const bad of ["", "{", "{}", withReceipts(receipts.slice(1)), withReceipts([receipts[1], ...receipts.slice(1)]),
        withReceipts([changedIdentity, ...receipts.slice(1)])]) {
        fs.writeFileSync(delivered, bad);
        writeJournal(rows.map((row) => row.kind === "delivery-sealed"
          ? { ...row, payload: { ...row.payload, bytes: Buffer.byteLength(bad), sha256: digest(bad) } } : row));
        assert.throws(() => externalFailedHostBinding(fleet, { orphaned }), /saved audit delivery differs/);
      }
      fs.writeFileSync(delivered, delivery);
      const subject = path.join(local, `monitor-audit-${group}`, "json-audit-subject.json"), subjectBytes = fs.readFileSync(subject);
      fs.writeFileSync(journal, original);
      fs.writeFileSync(subject, JSON.stringify({ ...JSON.parse(subjectBytes), campaignSha256: "a".repeat(64) }));
      assert.throws(() => externalFailedHostBinding(fleet, { orphaned }), /saved audit delivery differs/);
      fs.unlinkSync(subject);
      assert.throws(() => externalFailedHostBinding(fleet, { orphaned }));
      fs.writeFileSync(subject, subjectBytes);
      writeJournal([rows[0], rows.at(-1), ...rows.slice(1, -1)]);
      assert.throws(() => externalFailedHostBinding(fleet, { orphaned }), /monitor journal requires reconciliation/);
      writeJournal(rows.map((row) => row.kind === "progress" ? { ...row, extra: "x".repeat(streamLimits.frameBytes) } : row));
      assert.throws(() => externalFailedHostBinding(fleet, { orphaned }), /oversized monitor journal record/);
      fs.writeFileSync(journal, original);
      const conflicting = path.join(local, "results.tgz");
      fs.writeFileSync(conflicting, "not a replay candidate");
      assert.throws(() => externalFailedHostBinding(fleet, { orphaned }), /cannot supersede other evidence/);
      fs.unlinkSync(conflicting);
    }
    if (posted) {
      assert.equal(binding.id, state.createPending.dropletId);
      assert.equal(binding.actionId, state.createPending.actionId);
      assert.throws(() => unacknowledgedCreateBinding(fleet), /without a posted ID/);
      const statePath = path.join(local, "state.json");
      if (markedCatalog) {
        fs.writeFileSync(statePath, JSON.stringify({ ...state, boundedBootstrapApt: false }));
        assert.throws(() => externalFailedHostBinding(fleet), /bounded bootstrap APT/);
      }
      if (sshKeepalive) {
        fs.writeFileSync(statePath, JSON.stringify({ ...state, sshKeepalive: false }));
        assert.throws(() => externalFailedHostBinding(fleet), /SSH keepalive requires monitored prelogin custody/);
      }
      const { monitor, ...unmonitoredControl } = state.control;
      fs.writeFileSync(statePath, JSON.stringify({ ...state, control: unmonitoredControl }));
      assert.throws(() => externalFailedHostBinding(fleet), markedCatalog || sshKeepalive
        ? /quiet bootstrap requires a registered group/ : /pending unregistered monitor/);
      fs.writeFileSync(statePath, JSON.stringify(state));
      const artifact = path.join(local, "monitor-registration.json");
      fs.writeFileSync(artifact, "{}");
      assert.throws(() => externalFailedHostBinding(fleet), /child files differ/);
      fs.unlinkSync(artifact);
      const detach = path.join(old, "receipts", fs.readdirSync(path.join(old, "receipts"))[0]);
      const original = fs.readFileSync(detach);
      fs.writeFileSync(detach, JSON.stringify({ ...JSON.parse(original), providerDiagnostic: { code: "create-request" } }));
      assert.throws(() => externalFailedHostBinding(fleet), /lost create-action read/);
      fs.writeFileSync(detach, original);
    }
    const receiptFile = path.join(old, "receipts", "external-failed-host.json"), receipt = {
      schema: collectedPreplan ? "benchmark-external-failed-host/v4" : stoppedAuditWait ? "benchmark-external-failed-host/v3"
        : orphaned ? "benchmark-external-failed-host/v2" : "benchmark-external-failed-host/v1",
      binding, operatorProofSha256: "c".repeat(64), ...(orphaned || stoppedAuditWait ? { archiveSha256: "d".repeat(64) } : {}) };
    if (orphaned) {
      fs.writeFileSync(receiptFile, JSON.stringify({ ...receipt, archiveSha256: undefined }));
      assert.throws(() => readExternalFailedHost(fleet), /archive hash required/);
    }
    fs.writeFileSync(receiptFile, JSON.stringify(receipt));
    return { old, local, state, receiptFile };
  }
  return { prepare, approve, seed };
}

function addPreplanControl(state, command, args, deadline, epoch = "collection") {
  state.control.ledger.push({ request: controlRequest(state, command, args, deadline, epoch), localTerminal: true, code: 0 });
}

test("a sealed failed attempt can retry only after reviewed custody and provider absence", { timeout: 60000 }, async (t) => {
  const group = "json-api", round = "r20", next = "r21", source = "b".repeat(40);
  const p = fixture(t, "ssh-late", group, { path: [group, "receipts", "external-failed-host.json"],
    retainedReceipt: true, group, round: "r22" });
  p.deps.plan = (options, deps) => productionPlan(options, { ...deps, roleCheck: () => [] });
  fs.writeFileSync(path.join(p.h.base, "index.json"), "[]");
  const { prepare, approve, seed } = externalFailureFixture(p);
  const { old, local, state, receiptFile } = await seed(group, round, false, false, undefined, { collectedPreplan: true, source });
  const fleet = readFleet(old, round), stateFile = path.join(local, "state.json");
  const closeFile = path.join(local, "monitor-local-closed.json"), terminalFile = path.join(local, "monitor-terminal.json");
  const close = JSON.parse(fs.readFileSync(closeFile));
  const campaign = `${round}-0123456789abcdef`, seal = "synthetic monitor-bound seal", sealSha256 = digest(seal);
  fs.writeFileSync(closeFile, JSON.stringify({ ...close, code: 0 }));
  fs.writeFileSync(terminalFile, JSON.stringify({ id: close.id, binding: close.binding, campaign, sealSha256,
    nativeTerminal: true, localClosed: true, remoteDrained: false }));
  for (const file of [receiptFile, path.join(local, "monitor-invalid.json"), path.join(local, "operation.lock"),
    path.join(path.dirname(local), ".groups-launch.lock"), path.join(old, ".fleet-operation.lock")]) fs.unlinkSync(file);
  state.control.monitor.phase = "closed";
  fs.writeFileSync(stateFile, JSON.stringify(state));

  await assert.rejects(prepare(next, group), /uncollected|unresolved custody/);
  const { terminalFailureBinding } = await import("./fleet-verify.mjs");
  assert.equal(typeof terminalFailureBinding, "function", "the uncollected attempt needs a read-only terminal failure receipt");
  const archivePath = path.join(local, "results.tgz"), nativeRound = campaignRounds(round)[group];
  const sealArchive = async ({ outcome = "failed", commandCode = 1, archivedSeal = seal, wrongRecipe = false } = {}) => {
    const load = savedLoadLayout(state), planBody = { schema: "benchmark-isolated-group-campaign/v1", commit: source, round, order: [group],
      bindings: [{ request: { group, commit: source, round: nativeRound }, campaignMode: load ?? "dedicated",
        selection: { ...state.selection.groups[0], registry: state.selection.schema },
        resources: { requestedCpuEnv: wrongRecipe ? { JSON_API_LOAD_LAYOUT: "wrong" } : load ? { JSON_API_LOAD_LAYOUT: load } : {} },
        validation: { artifactRoot: nativeArtifactRoot(group, nativeRound) } }] };
    const campaignSha256 = deploymentSha256(planBody);
    const status = { schema: "benchmark-isolated-campaign-status/v1", executionVersion: 5, campaign, round, campaignSha256,
      state: "finished", nextGroup: null, outcomes: [{ group, outcome }], uncollectedNativeRoots: [],
      controllerReady: false, isolation: "unverified" };
    const terminal = { status, deletionAuthorized: false, wholeHostTerminal: "parent-must-observe" };
    const files = { "plan.json": { ...planBody, campaignSha256 }, "campaign-result.json": terminal,
      "collection-manifest.json": terminal, "00000-command-exited.json": { kind: "command-exited", campaign, round, campaignSha256,
        terminal: true, success: commandCode === 0, code: commandCode, signal: null, cancelled: false, forced: false },
      "00001-finished.json": { kind: "finished", status } };
    const wrapper = archive([{ name: "exit-code", body: "2\n" }, { name: "run.log", body: "fixture\n" },
      { name: "host.txt", body: "fixture\n" }, { name: "campaign/.host-attempt.json", body: JSON.stringify({
        schema: "benchmark-isolated-campaign-reservation/v1", id: campaign, commit: source, campaignSha256 }) },
      { name: `campaign/${campaign}/control-stream-seal.json`, body: archivedSeal },
      ...Object.entries(files).map(([name, body]) => ({ name: `campaign/${campaign}/${name}`, body: JSON.stringify(body) }))]);
    fs.writeFileSync(archivePath, wrapper);
    const extracted = fs.mkdtempSync(path.join(local, "evidence-"));
    const evidence = path.basename(extracted), archiveSha256 = digest(wrapper);
    const evidenceSha256 = await extractArchive(archivePath, extracted, archiveSha256);
    Object.assign(state, { evidence, extractionAttempts: [evidence], archiveSha256, evidenceSha256 });
    fs.writeFileSync(stateFile, JSON.stringify(state));
  };
  await sealArchive({ outcome: "native-validated" });
  await assert.rejects(terminalFailureBinding(fleet), /recorded unsuccessful command and sealed failed outcome/);
  await sealArchive({ commandCode: 0 });
  await assert.rejects(terminalFailureBinding(fleet), /recorded unsuccessful command and sealed failed outcome/);
  await sealArchive({ archivedSeal: "different seal" });
  await assert.rejects(terminalFailureBinding(fleet), /saved stream seal differs/);
  await sealArchive({ wrongRecipe: true });
  await assert.rejects(terminalFailureBinding(fleet), /campaign recipe differs/);
  await sealArchive();
  const binding = await terminalFailureBinding(fleet);
  assert.equal(readExternalFailedHost(fleet), undefined, "issuance is read-only");
  const stateBytes = fs.readFileSync(stateFile);
  fs.writeFileSync(receiptFile, JSON.stringify({ schema: "benchmark-external-failed-host/v5", binding, operatorProofSha256: "c".repeat(64) }));
  assert.equal(readExternalFailedHost(fleet).group, group);
  fs.writeFileSync(path.join(local, "operation.lock"), "fixture custody");
  assert.throws(() => readExternalFailedHost(fleet), /competing or retained custody/);
  fs.unlinkSync(path.join(local, "operation.lock"));
  fs.appendFileSync(archivePath, "changed");
  assert.throws(() => readExternalFailedHost(fleet), /external failure binding differs/);
  // Only fixture bytes are replaced; mint a fresh binding after restoring them.
  fs.truncateSync(archivePath, fs.statSync(archivePath).size - "changed".length);
  fs.unlinkSync(receiptFile);
  fs.writeFileSync(receiptFile, JSON.stringify({ schema: "benchmark-external-failed-host/v5",
    binding: await terminalFailureBinding(fleet), operatorProofSha256: "c".repeat(64) }));

  p.deps.inspect = () => assert.fail("retry admission must not perform native replay");
  fs.renameSync(path.join(local, state.evidence), path.join(local, "offline-extraction"));
  assert.equal(await prepare(next, group), 3);
  const approved = await approve(next, group);
  fs.writeFileSync(p.hosts, JSON.stringify([{ id: Number(state.id), name: "renamed-old", tags: [] }]));
  assert.equal(await fleetMain(approved, p.deps), 2);
  assert.deepEqual(p.events().filter(({ method }) => method === "POST" || method === "DELETE"), []);
  fs.writeFileSync(p.hosts, "[]");
  const reviewedBytes = fs.readFileSync(receiptFile);
  assert.equal(await prepare("r22", group), 3);
  assert.equal(await fleetMain(await approve("r22", group), p.deps), 2);
  assert.notDeepEqual(fs.readFileSync(receiptFile), reviewedBytes, "injected at the final dispatch checkpoint");
  const withheld = JSON.parse(fs.readFileSync(path.join(p.h.base, `${group}--r22`, group, "groups-r22", "state.json")));
  assert.equal(withheld.status, "reserved");
  assert.equal(withheld.createIntentAt, undefined);
  assert.deepEqual(p.events().filter(({ method }) => method === "POST" || method === "DELETE"), []);
  fs.writeFileSync(receiptFile, reviewedBytes);
  assert.equal(await prepare("r23", group), 3);
  assert.equal(await fleetMain(await approve("r23", group), p.deps), 3);
  assert.equal(p.events().filter(({ method }) => method === "POST").length, 1);
  assert.equal(p.events().filter(({ method }) => method === "DELETE").length, 0);
  assert.deepEqual(fs.readFileSync(stateFile), stateBytes);
});

function addPreplanCollection(local, state, scope) {
  addPreplanControl(state, "ssh", [unitQuery(state) + " --all --property=Job --property=SubState --property=ControlPID"], 60000);
  addPreplanControl(state, "ssh",
    [idleArchiveScript(state, scope.registration.host.bootId, digest(remoteFiles(state)[state.unit]))], 15 * 60000);
  addPreplanControl(state, "scp", [`root@${state.ip}:/bench/results.tgz`, path.join(local, "results.tgz.download")], 15 * 60000);
}

registerPreUploadTests({ fixture, externalFailureFixture, addPreplanControl });

test("pre-campaign wrapper without interrupted files refuses unrecognized collection and audit activity", async (t) => {
  const p = fixture(t, "ssh-late", "json-api"), round = "r20";
  fs.writeFileSync(path.join(p.h.base, "index.json"), "[]");
  const { old, local, state, receiptFile } = await externalFailureFixture(p).seed("json-api", round, false, false,
    undefined, { collectedPreplan: true, source: "b".repeat(40) });
  const fleet = readFleet(old, round), bind = () => collectedPreplanFailureBinding(fleet);
  const stateFile = path.join(local, "state.json");
  const scope = { ...groupedFailure(local, state), preplan: true };
  addPreplanCollection(local, state, scope);
  const normal = JSON.stringify(state);
  fs.writeFileSync(stateFile, normal);
  const receipt = { ...JSON.parse(fs.readFileSync(receiptFile)), binding: await bind() };
  fs.writeFileSync(receiptFile, JSON.stringify(receipt));
  assert.equal(readExternalFailedHost(fleet).collectedPreplan, true);
  for (const mode of ["custody SCP", "probe", "audit", "archive substitution", "download substitution"]) await t.test(mode, async () => {
    const next = JSON.parse(normal);
    if (mode === "custody SCP") addPreplanControl(next, "scp",
      [`root@${next.ip}:/bench/failed-native-custody.tgz`, path.join(local, "failed-native-results.tgz.download")], 15 * 60000);
    if (mode === "probe") addPreplanControl(next, "ssh", [failedNativeScript(next, null, null, scope)], 11 * 60000);
    if (mode === "audit") addPreplanControl(next, "ssh", [":"], 60000, "audit-json-api");
    if (mode === "archive substitution") next.control.ledger.at(-2).request.invocation.requestSha256 = digest("unknown archive command");
    if (mode === "download substitution") next.control.ledger.at(-1).request.invocation.requestSha256 = digest("unknown download");
    const saved = JSON.stringify(next);
    fs.writeFileSync(stateFile, saved);
    await assert.rejects(bind, /wrapper collection/, mode);
    if (mode !== "archive substitution") {
      const rebound = { ...receipt, binding: { ...receipt.binding, stateSha256: digest(saved) } };
      fs.writeFileSync(receiptFile, JSON.stringify(rebound));
      assert.throws(() => readExternalFailedHost(fleet), /wrapper collection/, mode);
    }
  });
});

test("collected pre-campaign failure binds an interrupted custody download without reopening its archive at admission",
  { timeout: 40000 }, async (t) => {
    const group = "json-api", round = "r20", source = "b".repeat(40);
    const p = fixture(t, "ssh-late", group, { path: [group, group, `groups-${round}`, "failed-native-reservation.json"],
      retainedReceipt: true, group, round: "r21" });
    p.deps.plan = (options, deps) => productionPlan(options, { ...deps, roleCheck: () => [] });
    fs.writeFileSync(path.join(p.h.base, "index.json"), "[]");
    const { seed, prepare, approve } = externalFailureFixture(p);
    const { old, local, state, receiptFile } = await seed(group, round, false, false,
      undefined, { collectedPreplan: true, source });
    const fleet = readFleet(old, round), bind = () => collectedPreplanFailureBinding(fleet);
    const prior = path.join(local, "failed-native-reservation.json");
    const partial = path.join(local, "failed-native-results.tgz.download");
    const stateFile = path.join(local, "state.json");
    const scope = { ...groupedFailure(local, state), preplan: true };
    addPreplanCollection(local, state, scope);
    const original = JSON.stringify(state);
    fs.writeFileSync(prior, original);
    fs.writeFileSync(partial, "");
    const request = controlRequest(state, "ssh", [failedNativeScript(state, null, null, scope)], 11 * 60000, "collection");
    const row = { request, localTerminal: true, code: 0 };
    state.control.ledger.push(row);
    const saved = JSON.stringify(state);
    fs.writeFileSync(stateFile, saved);
    const receipt = { ...JSON.parse(fs.readFileSync(receiptFile)), binding: await bind() };
    fs.writeFileSync(receiptFile, JSON.stringify(receipt));
    assert.equal(readExternalFailedHost(fleet).collectedPreplan, true);
    const refusal = /custody|probe|reservation|binding/;
    fs.writeFileSync(partial, "x");
    await assert.rejects(bind, /download must be empty/);
    assert.throws(() => readExternalFailedHost(fleet), /download must be empty/);
    fs.unlinkSync(partial);
    await assert.rejects(bind, refusal);
    fs.unlinkSync(prior);
    await assert.rejects(bind, /wrapper collection/, "a recorded probe requires the interrupted files even on first issuance");
    fs.writeFileSync(prior, original);
    fs.writeFileSync(partial, "");
    fs.writeFileSync(prior, saved);
    await assert.rejects(bind, refusal);
    fs.writeFileSync(prior, " " + original);
    assert.throws(() => readExternalFailedHost(fleet), /binding/);
    fs.writeFileSync(prior, original);
    const packed = JSON.parse(original);
    packed.control.ledger.push({ request: controlRequest(packed, "scp",
      [`root@${packed.ip}:/bench/failed-native-custody.tgz`, partial], 15 * 60000, "collection"), localTerminal: true, code: 0 });
    fs.writeFileSync(prior, JSON.stringify(packed));
    packed.control.ledger.push({ ...row, request: controlRequest(packed, "ssh",
      [failedNativeScript(state, null, null, scope)], 11 * 60000, "collection") });
    fs.writeFileSync(stateFile, JSON.stringify(packed));
    await assert.rejects(bind, /only the original wrapper collection/);
    const audited = JSON.parse(original);
    addPreplanControl(audited, "ssh", [":"], 60000, "audit-json-api");
    const archived = JSON.stringify(audited);
    fs.writeFileSync(prior, archived);
    addPreplanControl(audited, "ssh", [failedNativeScript(state, null, null, scope)], 11 * 60000);
    const auditedState = JSON.stringify(audited);
    fs.writeFileSync(stateFile, auditedState);
    await assert.rejects(bind, /wrapper collection/, "an audit row cannot disappear between wrapper and probe");
    fs.writeFileSync(receiptFile, JSON.stringify({ ...receipt, binding: { ...receipt.binding, stateSha256: digest(auditedState),
      interruptedCustody: { ...receipt.binding.interruptedCustody, reservationSha256: digest(archived) } } }));
    assert.throws(() => readExternalFailedHost(fleet), /wrapper collection/);
    fs.writeFileSync(receiptFile, JSON.stringify(receipt));
    const substituted = JSON.parse(original);
    // Match the normal archive read's envelope but substitute an unrelated command.
    substituted.control.ledger.at(-2).request.invocation.requestSha256 = digest("unknown archive command");
    fs.writeFileSync(prior, JSON.stringify(substituted));
    substituted.control.ledger.push(row);
    fs.writeFileSync(stateFile, JSON.stringify(substituted));
    await assert.rejects(bind, /original wrapper collection commands differ/);
    fs.writeFileSync(prior, original);
    fs.writeFileSync(stateFile, saved);
    const originalRequest = row.request.invocation.requestSha256;
    row.request.invocation.requestSha256 = "f".repeat(64);
    fs.writeFileSync(stateFile, JSON.stringify(state));
    await assert.rejects(bind, refusal);
    row.request.invocation.requestSha256 = originalRequest;
    state.control.ledger.push({ request: controlRequest(state, "ssh", [":"], 60000, "collection"), localTerminal: true, code: 0 });
    fs.writeFileSync(stateFile, JSON.stringify(state));
    await assert.rejects(bind, /exactly one acknowledged pre-campaign probe/);
    fs.writeFileSync(stateFile, saved);
    const capture = path.join(local, "failed-native-capture.json");
    fs.writeFileSync(capture, "{}");
    await assert.rejects(bind, refusal);
    fs.unlinkSync(capture);
    for (const name of ["results.tgz", "results.tgz.download", state.evidence])
      fs.renameSync(path.join(local, name), path.join(p.h.temp, name));
    const admission = await continuationAdmission(p.h.base, group, { repo: p.h.repo });
    assert.equal(admission.rows.find(item => item.group === group).outcome, "external-failed-needs-census");
    const future = await futureCatalogController("json-api");
    try {
      assert.throws(() => future.verify.readFleet(old, round), /selection|contract/);
      const historical = future.verify.readFleet(old, round, { priorSelection: true });
      assert.equal(future.verify.readExternalFailedHost(historical).collectedPreplan, true);
    } finally { future.close(); }
    assert.equal(await prepare("r21", group), 3);
    assert.equal(await fleetMain(await approve("r21", group), p.deps), 2);
    assert.notEqual(fs.readFileSync(prior, "utf8"), original, "fixture changed the snapshot after create intent");
    assert.deepEqual(p.events().filter(({ boundary, method }) => boundary === "provider" && method !== "GET"), []);
    const successor = JSON.parse(fs.readFileSync(path.join(p.h.base, `${group}--r21`, group, "groups-r21", "state.json")));
    assert.equal(successor.status, "reserved");
    assert.equal(successor.createIntentAt, undefined);
  });

for (const mode of ["renamed old host", "absent", "receipt at dispatch", "old launch at dispatch", "old manifest at dispatch"]) test(
  `collected pre-campaign failure without reopening archived payloads: ${mode}`, { timeout: 40000 }, async (t) => {
  const group = "json-api", round = "r20", source = "b".repeat(40);
  const p = fixture(t, "ssh-late", group, mode === "receipt at dispatch" ? {
    path: [group, "receipts", "external-failed-host.json"], retainedReceipt: true, group, round: "r21",
  } : mode === "old launch at dispatch" ? { changePreplanLaunch: "launch-intent.json" }
    : mode === "old manifest at dispatch" ? { changePreplanLaunch: "fleet-r20.json" } : undefined);
  p.deps.plan = (options, deps) => productionPlan(options, { ...deps, roleCheck: () => [] });
  fs.writeFileSync(path.join(p.h.base, "index.json"), "[]");
  const { seed, prepare, approve } = externalFailureFixture(p);
  const { old, local, state, receiptFile } = await seed(group, round, false, false, undefined, { collectedPreplan: true, source });
  const fleet = readFleet(old, round), bind = () => collectedPreplanFailureBinding(fleet);
  assert.throws(() => externalFailedHostBinding(fleet), /uncollected invalid attempt/);
  const receipt = fs.readFileSync(receiptFile), tar = path.join(local, "results.tgz"), payload = path.join(local, state.evidence);
  if (mode === "renamed old host") {
    const journal = path.join(local, "monitor-journal.jsonl"), journalBytes = fs.readFileSync(journal);
    const [registered, closed] = journalBytes.toString("utf8").trimEnd().split("\n").map(JSON.parse);
    for (const [label, rows] of [
      ["progress", [registered, { schema: registered.schema, id: registered.id, kind: "progress", sequence: 2, payload: { round, state: "active" } }, closed]],
      ["peer lease", [registered, { id: registered.id, kind: "peer-lease", atMs: Date.now() }, closed]],
      ["wrong registration host", [{ ...registered, payload: { ...registered.payload, host: { ...registered.payload.host, hostname: "changed-host" } } }, closed]],
      ["wrong registration sequence", [{ ...registered, sequence: 2 }, closed]],
      ["remote terminal", [registered, { ...closed, remoteTerminal: true }]],
      ["different closing status", [registered, { ...closed, code: 0 }]],
      ["no close frame", [registered]],
    ]) {
      const rebound = JSON.parse(receipt);
      fs.writeFileSync(journal, rows.map((row) => JSON.stringify(row)).join("\n") + "\n");
      await assert.rejects(bind, /monitor journal requires reconciliation/, label);
      rebound.binding.monitorFiles[rebound.binding.monitorFiles.length - 1] = digest(fs.readFileSync(journal));
      fs.writeFileSync(receiptFile, JSON.stringify(rebound));
      assert.throws(() => readExternalFailedHost(fleet), /monitor journal requires reconciliation/, label);
      fs.writeFileSync(journal, journalBytes);
      fs.writeFileSync(receiptFile, receipt);
    }
    const oldBytes = fs.readFileSync(tar);
    const changedHeader = Buffer.from(oldBytes);
    changedHeader[4] ^= 1; // Change gzip's timestamp without changing any extracted member.
    fs.writeFileSync(tar, changedHeader);
    await assert.rejects(bind, /archive changed/);
    fs.writeFileSync(tar, oldBytes);
  }
  if (mode === "absent") {
    const custody = path.join(local, "custody-Abc123");
    fs.mkdirSync(custody);
    await assert.rejects(bind, /cannot supersede other evidence or custody/);
    assert.throws(() => readExternalFailedHost(fleet), /cannot supersede other evidence or custody/);
    fs.rmdirSync(custody);
  }
  // Admission is only a custody check; the separately approved evidence can be offline.
  for (const file of [tar, tar + ".download", payload]) fs.renameSync(file, path.join(p.h.temp, path.basename(file)));
  const verified = readExternalFailedHost(fleet);
  assert.equal(verified.externalFailureSha256, digest(receipt));
  const decision = await continuationAdmission(p.h.base, group, { repo: p.h.repo });
  assert.equal(decision.rows.find((row) => row.group === group).outcome, "external-failed-needs-census");
  assert.equal(decision.subject.unconfirmed[0].id, state.id);
  await assert.rejects(prepare("r21", group, source), /different measured commit/);
  assert.equal(await prepare("r21", group), 3);
  const args = await approve("r21", group);
  const oldLaunchPath = path.join(old, mode === "old launch at dispatch" ? "launch-intent.json" : "fleet-r20.json");
  const oldLaunchBytes = fs.readFileSync(oldLaunchPath);
  if (mode === "renamed old host") fs.writeFileSync(p.hosts, JSON.stringify([{ id: Number(state.id), name: "renamed", tags: [] }]));
  assert.equal(await fleetMain(args, p.deps), mode === "absent" ? 3 : 2, JSON.stringify(p.refusals()));
  const calls = p.events().filter(({ boundary }) => boundary === "provider");
  assert.ok(calls.some(({ method, path }) => method === "GET" && path === "/v2/droplets?page=1&per_page=200"));
  assert.deepEqual(calls.filter(({ method }) => method !== "GET").map(({ method }) => method), mode === "absent" ? ["POST"] : []);
  if (mode.endsWith("at dispatch")) {
    if (mode === "receipt at dispatch") assert.notDeepEqual(fs.readFileSync(receiptFile), receipt, "fixture changed custody after intent");
    else assert.notDeepEqual(fs.readFileSync(oldLaunchPath), oldLaunchBytes, "fixture changed original launch custody during the dispatch guard");
    const successor = JSON.parse(fs.readFileSync(path.join(p.h.base, `${group}--r21`, group, "groups-r21", "state.json")));
    assert.equal(successor.status, "reserved");
    assert.equal(successor.createIntentAt, undefined);
    assert.ok(p.refusals().flat().some((message) => /local custody or cancellation refused create before dispatch/.test(message)));
  }
  if (mode === "renamed old host") {
    const name = "stream-recovery.lock";
    fs.writeFileSync(path.join(local, name), "active");
    assert.throws(() => readExternalFailedHost(fleet), /cannot supersede other evidence or custody/);
    const rebound = JSON.stringify({ ...state, evidence: name, extractionAttempts: [name] });
    fs.writeFileSync(path.join(local, "state.json"), rebound);
    const changed = JSON.parse(receipt); changed.binding.stateSha256 = digest(rebound);
    fs.writeFileSync(receiptFile, JSON.stringify(changed));
    assert.throws(() => readExternalFailedHost(fleet), /invalid extraction directory/);
  }
});

test("external stopped JSON audit wait requires exact query, closed journal and stopped lock custody", { timeout: 30000 }, async (t) => {
  const p = fixture(t, "ssh-late", "json-api"), group = "json-api", round = "r20";
  p.deps.plan = (options, deps) => productionPlan(options, { ...deps, roleCheck: () => [] });
  fs.writeFileSync(path.join(p.h.base, "index.json"), "[]");
  const { old, local, state, receiptFile } = await externalFailureFixture(p).seed(group, round, false, false, undefined, { stoppedAuditWait: true });
  const fleet = readFleet(old, round), bind = () => externalFailedHostBinding(fleet, { stoppedAuditWait: true });
  const original = fs.readFileSync(receiptFile);
  assert.equal(readExternalFailedHost(fleet).externalFailureSha256, digest(original));
  assert.throws(() => externalFailedHostBinding(fleet), /cannot supersede other evidence/);
  assert.throws(() => externalFailedHostBinding(fleet, { orphaned: true }), /uncollected live attempt/);
  const replace = (file, edit, reject, check = bind) => {
    const bytes = fs.readFileSync(file);
    try { fs.writeFileSync(file, edit(bytes)); assert.throws(check, reject); }
    finally { fs.writeFileSync(file, bytes); }
  };
  const last = (s) => s.control.ledger.at(-1);
  for (const [edit, refusal] of [
    [(s) => { last(s).request.invocation.requestSha256 = digest("another read-only query"); }, /one unacknowledged read-only unit query/],
    [(s) => { last(s).request.invocation.channel = "sftp"; }, /one unacknowledged read-only unit query/],
    [(s) => { last(s).request.invocation.deadlineMs--; }, /one unacknowledged read-only unit query/],
    [(s) => Object.assign(last(s), { localTerminal: true, code: 0 }), /one unacknowledged read-only unit query/],
    [(s) => s.control.ledger.push({ request: { ...last(s).request, sequence: s.control.ledger.length,
      invocation: { ...last(s).request.invocation, id: "f".repeat(32) } }, localTerminal: false }), /acknowledged start and sealed bootstrap/],
    [(s) => { s.control.sealed = []; }, /acknowledged start and sealed bootstrap/],
    [(s) => { s.control.ledger[0].code = 1; }, /acknowledged start and sealed bootstrap/],
    [(s) => { s.auditIntent = { campaign: `${round}-0123456789abcdef`, sha256: "a".repeat(64), subjectSha256: "b".repeat(64) }; }, /cannot supersede a delivery/],
  ]) replace(path.join(local, "state.json"), (bytes) => {
    const saved = JSON.parse(bytes); edit(saved); return JSON.stringify(saved);
  }, refusal);
  const journal = path.join(local, "monitor-journal.jsonl");
  for (const kind of ["terminal", "delivery-sealed", "audit-begin"]) {
    replace(journal, (bytes) => {
      const rows = bytes.toString().trimEnd().split("\n").map((line) => JSON.parse(line));
      rows.splice(-1, 0, { ...rows.find((row) => row.kind === "audit-end"), sequence: 10, kind });
      return rows.map((row) => JSON.stringify(row)).join("\n") + "\n";
    }, /stopped JSON audit wait journal differs/);
  }
  replace(journal, (bytes) => bytes.subarray(0, -1), /incomplete monitor journal/);
  replace(journal, (bytes) => {
    const rows = bytes.toString().trimEnd().split("\n").map((line) => JSON.parse(line));
    rows.find((row) => row.kind === "progress").payload.campaign = `${round}-fedcba9876543210`;
    return rows.map((row) => JSON.stringify(row)).join("\n") + "\n";
  }, /stopped JSON audit wait journal differs/);
  replace(path.join(local, "monitor-audit-json-api-ready.json"),
    (bytes) => JSON.stringify({ ...JSON.parse(bytes), campaign: "r99-0123456789abcdef" }), /stopped JSON audit wait journal differs/);
  replace(path.join(local, "monitor-audit-json-api", "json-audit-subject.json"),
    (bytes) => JSON.stringify({ ...JSON.parse(bytes), commit: "f".repeat(40) }), /stopped JSON audit wait subject differs/);
  replace(path.join(local, "known_hosts"), () => "different host key", /launch host key differs/);
  for (const name of ["monitor-delivery-json-api.json.pending", "json-audit-delivery.json", "results.tgz.download", "audit-delivery.lock",
    "state.json.revoked-race.tmp", "monitor-terminal.json", "create-recheck.lock"]) {
    const file = path.join(local, name);
    try { fs.writeFileSync(file, "conflicting custody", { flag: "wx" }); assert.throws(bind, /cannot supersede other evidence/); }
    finally { fs.unlinkSync(file); }
  }
  for (const [key, refusal] of [["archiveSha256", /archive hash required/], ["operatorProofSha256", /operator proof required/]]) {
    replace(receiptFile, (bytes) => JSON.stringify({ ...JSON.parse(bytes), [key]: undefined }), refusal, () => readExternalFailedHost(fleet));
  }
  const recovery = path.join(local, "stream-recovery.lock"), op = path.join(local, "operation.lock");
  const owner = JSON.parse(fs.readFileSync(op)).pid;
  replace(recovery, (bytes) => JSON.stringify({ ...JSON.parse(bytes), at: state.createdAt }), /distinct recovery custody/);
  replace(recovery, (bytes) => JSON.stringify({ ...JSON.parse(bytes), pid: owner }), /distinct recovery custody/);
  replace(recovery, (bytes) => JSON.stringify({ ...JSON.parse(bytes), pid: process.pid }), /both controller owners stopped/);
  replace(op, () => JSON.stringify({ pid: process.pid, at: state.createdAt }), /retained launch lock differs/);
  // A new inode with copied bytes is not the reviewed recovery lock.
  fs.renameSync(recovery, recovery + ".original");
  fs.copyFileSync(recovery + ".original", recovery);
  bind(); // The shape still binds when independently reviewed as a new record.
  assert.throws(() => readExternalFailedHost(fleet), /external failure binding differs/);
  assert.ok(p.events().every(({ boundary, method }) => boundary !== "provider" || method === "GET"));
});

test("external stopped JSON audit wait refuses approval of an already-prepared offline replacement", { timeout: 60000 }, async (t) => {
  const group = "json-api", round = "r20", next = "r21";
  const p = fixture(t, "ssh-late", group), root = p.h.base;
  p.deps.plan = (options, deps) => productionPlan(options, { ...deps, roleCheck: () => [] });
  fs.writeFileSync(path.join(root, "index.json"), "[]");
  const { prepare, seed } = externalFailureFixture(p);
  const { old } = await seed(group, round, false, false, undefined, { stoppedAuditWait: true, source: "b".repeat(40) });
  const oldHash = treeHash(old);
  assert.equal(await prepare(next, group), 3);
  const slot = path.join(root, `${group}--${next}`), saved = path.join(slot, `fleet-${next}.json`);
  // A valid offline manifest may have been saved by a controller predating the gate.
  const { commit: measured, token, sshKey, provider, jobs, createdAt, host, single } = JSON.parse(fs.readFileSync(saved));
  const offline = fleetPlan({ round: next, commit: measured, token, sshKey, provider,
    tokens: Object.fromEntries(jobs.map(({ group, token }) => [group, token])) },
    createdAt, host.region, { stagedPlacement: true, single: { ...single, offlineHandoff: true } });
  fs.writeFileSync(saved, JSON.stringify(offline));
  const args = [next, "--continuation-root", root, "--group", group, "--detach"];
  const preview = [...args, "--print-approval"];
  const approve = [...args, "--approve-reviewed-merged-ready", "f".repeat(64)];
  await assert.rejects(fleetMain(preview, p.deps), /replacement for a stopped JSON audit wait must be monitored/);
  await assert.rejects(fleetMain(approve, p.deps), /replacement for a stopped JSON audit wait must be monitored/);
  assert.ok(!fs.existsSync(path.join(slot, "launch-intent.json")));
  assert.ok(!fs.existsSync(path.join(slot, ".fleet-operation.lock")));
  assert.ok(!fs.existsSync(path.join(root, ".continuation-operation.lock")));
  assert.ok(p.events().every(({ boundary, method }) => boundary !== "provider" || method === "GET"));
  assert.equal(treeHash(old), oldHash);
});

for (const scenario of ["sibling", "replacement", "offline at dispatch", "wrong campaign plan", "wrong preparation round", "renamed old ID",
  "incomplete census", "receipt after preview", "receipt at dispatch"]) {
  test(`external stopped JSON audit wait before create: ${scenario}`, { timeout: 60000 }, async (t) => {
    const group = "json-api", round = "r20", next = "r21", replacement = scenario === "replacement";
    const sameGroup = replacement || scenario === "offline at dispatch";
    const target = sameGroup ? group : "hardening", source = sameGroup ? "b".repeat(40) : commit;
    const p = fixture(t, "ssh-late", target, ["receipt at dispatch", "offline at dispatch"].includes(scenario) ? {
      path: [group, "receipts", "external-failed-host.json"], retainedReceipt: scenario === "receipt at dispatch",
      offlineReservation: scenario === "offline at dispatch", group: target, round: next,
    } : undefined);
    p.deps.plan = (options, deps) => productionPlan(options, { ...deps, roleCheck: () => [] });
    const root = p.h.base;
    fs.writeFileSync(path.join(root, "index.json"), "[]");
    const { prepare, approve, seed } = externalFailureFixture(p);
    const { old, local, state, receiptFile } = await seed(group, round, false, false, undefined, { stoppedAuditWait: true, source });
    const original = treeHash(old), receipt = fs.readFileSync(receiptFile);
    if (replacement) {
      await assert.rejects(prepare(next, group, commit, p.deps, accountId, ["--offline-handoff"]), /must be monitored/);
      assert.equal(fs.existsSync(path.join(root, `${group}--${next}`)), false, "no offline successor reservation");
      assert.ok(p.events().every(({ boundary, method }) => boundary !== "provider" || method === "GET"));
      await assert.rejects(prepare(next, group, source), /different measured commit/);
      await assert.rejects(prepare(round, group), /higher round/);
      await assert.rejects(prepare(next, group, commit, p.deps, "user:other-account"), /same provider account/);
    }
    const view = await continuationAdmission(root, target, { repo: p.h.repo });
    const row = view.rows.find((item) => item.group === group);
    assert.equal(row.outcome, "external-failed-needs-census");
    assert.ok(!row.knownResult);
    assert.equal(view.subject.unconfirmed[0].externalFailureSha256, digest(receipt));
    assert.equal(await prepare(next, target), 3);
    const slot = sameGroup ? `${target}--${next}` : target;
    const successor = () => JSON.parse(fs.readFileSync(path.join(root, slot, target, `groups-${next}`, "state.json")));
    if (scenario === "wrong campaign plan" || scenario === "wrong preparation round") {
      const journal = path.join(local, "monitor-journal.jsonl"), bytes = fs.readFileSync(journal);
      const frames = bytes.toString().trimEnd().split("\n").map((line) => JSON.parse(line));
      const rebound = JSON.parse(receipt);
      const changed = new Map();
      const write = (file, content) => { changed.set(file, fs.readFileSync(file)); fs.writeFileSync(file, content); };
      if (scenario === "wrong campaign plan")
        frames.find(({ kind }) => kind === "progress").payload.campaignSha256 = "1".repeat(64);
      else {
        const subjectFile = path.join(local, "monitor-audit-json-api", "json-audit-subject.json");
        const readyFile = path.join(local, "monitor-audit-json-api-ready.json");
        const { subjectSha256: originalDigest, ...subject } = JSON.parse(fs.readFileSync(subjectFile));
        const ready = JSON.parse(fs.readFileSync(readyFile));
        assert.equal(ready.subjectSha256, originalDigest);
        subject.round = jsonPreparationRound(next);
        const subjectSha256 = deploymentSha256(subject);
        for (const frame of frames)
          if (frame.kind === "audit-begin" || frame.kind === "audit-end") frame.payload.subjectSha256 = subjectSha256;
        const newReady = JSON.stringify({ ...ready, subjectSha256 }), newSubject = JSON.stringify({ ...subject, subjectSha256 });
        write(subjectFile, newSubject); write(readyFile, newReady);
        [rebound.binding.monitorFiles[2], rebound.binding.monitorFiles[3]] = [digest(newReady), digest(newSubject)];
      }
      const mismatched = frames.map((frame) => JSON.stringify(frame)).join("\n") + "\n";
      rebound.binding.monitorFiles[rebound.binding.monitorFiles.length - 1] = digest(mismatched);
      write(journal, mismatched); write(receiptFile, JSON.stringify(rebound));
      try { await assert.rejects(approve(next, target), scenario === "wrong campaign plan"
        ? /stopped JSON audit wait journal differs/ : /stopped JSON audit wait subject differs/); }
      finally { for (const [file, original] of changed) fs.writeFileSync(file, original); }
      assert.ok(!fs.existsSync(path.join(root, slot, "launch-intent.json")));
      assert.ok(p.events().every(({ boundary, method }) => boundary !== "provider" || method === "GET"));
      assert.equal(treeHash(old), original);
      return;
    }
    const approved = await approve(next, target);
    if (scenario === "renamed old ID") fs.writeFileSync(p.hosts, JSON.stringify([{ id: Number(state.id), name: "renamed", tags: [] }]));
    if (scenario === "incomplete census") fs.writeFileSync(p.hosts + ".census-first", JSON.stringify({ droplets: [], meta: { total: 1 } }));
    if (scenario === "receipt after preview") {
      fs.writeFileSync(receiptFile, JSON.stringify({ ...JSON.parse(receipt), archiveSha256: "0".repeat(64) }));
      await assert.rejects(fleetMain(approved, p.deps), /approval/);
    } else {
      const success = scenario === "sibling" || replacement;
      assert.equal(await fleetMain(approved, p.deps), success ? 3 : 2, JSON.stringify(p.refusals()));
      const calls = p.events().filter(({ boundary }) => boundary === "provider");
      assert.ok(calls.some(({ method, path }) => method === "GET" && path === "/v2/droplets?page=1&per_page=200"));
      if (scenario === "receipt at dispatch") {
        const saved = successor();
        assert.equal(saved.status, "reserved");
        assert.equal(saved.createIntentAt, undefined);
        assert.ok(p.refusals().flat().some((message) => /local custody or cancellation refused create before dispatch/.test(message)));
      }
      if (scenario === "offline at dispatch") {
        const saved = successor();
        assert.equal(saved.fleet.single.offlineHandoff, true, "drift introduced after intent");
        assert.ok(p.refusals().flat().some((message) => /JSON API replacement reservation changed/.test(message)));
      }
      if (scenario === "renamed old ID" || scenario === "incomplete census") {
        const saved = JSON.parse(fs.readFileSync(path.join(root, target, target, `groups-${next}`, "state.json")));
        assert.equal(saved.createIntentAt, undefined);
      }
    }
    const writes = p.events().filter(({ boundary, method }) => boundary === "provider" && method !== "GET");
    assert.deepEqual(writes.map(({ method, group }) => [method, group]), ["sibling", "replacement"].includes(scenario) ? [["POST", target]] : []);
    if (scenario.startsWith("receipt")) {
      assert.notDeepEqual(fs.readFileSync(receiptFile), receipt, "fixture changed the receipt");
      fs.writeFileSync(receiptFile, receipt);
    }
    if (scenario === "receipt at dispatch") {
      const retry = "r22";
      assert.equal(await prepare(retry, target), 3);
      assert.equal(await fleetMain(await approve(retry, target), p.deps), 3, JSON.stringify(p.refusals()));
      assert.deepEqual(p.events().filter(({ boundary, method }) => boundary === "provider" && method !== "GET")
        .map(({ method, group }) => [method, group]), [["POST", target]]);
    }
    assert.equal(treeHash(old), original);
    assert.ok(fs.existsSync(path.join(local, "stream-recovery.lock")));
  });
}

test("retained orphan audit uses its sealed selection after the JSON registry grows", { timeout: 60000 }, async (t) => {
  const p = fixture(t, "ssh-late", "hardening"), root = p.h.base;
  p.deps.plan = (options, deps) => productionPlan(options, { ...deps, roleCheck: () => [] });
  fs.writeFileSync(path.join(root, "index.json"), "[]");
  const { prepare, seed } = externalFailureFixture(p);
  const { old } = await seed("json-api", "r20", false, true, (receipts) => {
    const retained = receipts.filter(({ identity }) => identity.app !== "ntex");
    assert.ok(retained.length > 0 && retained.length < receipts.length);
    return retained;
  });
  const original = treeHash(old);
  assert.equal(readExternalFailedHost(readFleet(old, "r20")).group, "json-api");
  assert.equal(await prepare("r21", "hardening"), 3);
  assert.equal(treeHash(old), original);
  assert.ok(p.events().every(({ boundary, method }) => boundary !== "provider" || method === "GET"));
});

test("pre-campaign issuance refuses same-byte replacements of any original lock or close marker", async (t) => {
  const p = fixture(t, "ssh-late", "json-api"), round = "r20";
  fs.writeFileSync(path.join(p.h.base, "index.json"), "[]");
  const { old, local } = await externalFailureFixture(p).seed("json-api", round, false, false,
    undefined, { collectedPreplan: true, source: "b".repeat(40) });
  const fleet = readFleet(old, round);
  for (const file of [path.join(old, ".fleet-operation.lock"), path.join(path.dirname(local), ".groups-launch.lock"),
    path.join(local, "operation.lock"), path.join(local, "monitor-local-closed.json")]) {
    const original = file + ".original";
    const swap = () => {
      fs.renameSync(file, original);
      fs.copyFileSync(original, file, fs.constants.COPYFILE_EXCL);
      assert.notEqual(fs.lstatSync(original, { bigint: true }).ino, fs.lstatSync(file, { bigint: true }).ino);
    };
    const restore = () => {
      fs.rmSync(file, { force: true });
      fs.renameSync(original, file);
    };
    // Replace during the final launch checks, after the monitor/state rescan.
    const open = fs.openSync;
    const mock = t.mock.method(fs.default, "openSync", (name, ...args) => {
      if (name === fleet.path) swap();
      return open(name, ...args);
    });
    syncBuiltinESMExports();
    try {
      await assert.rejects(collectedPreplanFailureBinding(fleet), /custody changed/, `synchronous: ${path.basename(file)}`);
    } finally {
      mock.mock.restore();
      syncBuiltinESMExports();
      if (fs.existsSync(original)) restore();
    }
    // Replace after the real archive check has started, before its await settles.
    const issuance = collectedPreplanFailureBinding(fleet);
    swap();
    try { await assert.rejects(issuance, /custody changed/, `asynchronous: ${path.basename(file)}`); }
    finally { restore(); }
  }
});

test("pre-campaign Windows PID reuse uses ordinary StartTime on signal zero and bounded CIM on EPERM",
  { skip: process.platform !== "win32" }, async (t) => {
    const p = fixture(t, "ssh-late", "json-api"), round = "r20";
    fs.writeFileSync(path.join(p.h.base, "index.json"), "[]");
    const { old, local } = await externalFailureFixture(p).seed("json-api", round, false, false,
      undefined, { collectedPreplan: true, source: "b".repeat(40) });
    const fleet = readFleet(old, round), { pid } = JSON.parse(fs.readFileSync(path.join(old, ".fleet-operation.lock")));
    const close = path.join(local, "monitor-local-closed.json");
    const { recoverAfterMs } = JSON.parse(fs.readFileSync(close));
    // The fixture creates its locks after writing the historical marker. Model
    // the real order (locks first) without sleeping or weakening the EPERM gate.
    const closed = new Date(Date.now() + 1000), start = closed.getTime() + 1000;
    fs.utimesSync(close, closed, closed);
    const now = Date.now;
    t.mock.method(Date, "now", () => Math.max(now(), start + 1));
    let signalError, failure;
    const originalKill = process.kill.bind(process);
    t.mock.method(process, "kill", (id, signal) => {
      if (id !== pid || signal !== 0) return originalKill(id, signal);
      if (signalError) throw Object.assign(new Error("signal zero fixture"), { code: signalError });
      return true;
    });
    const calls = [];
    const spawn = t.mock.method(childProcess, "spawnSync", (file, args, options) => {
      const script = args.at(-1), cim = script.includes("Get-CimInstance");
      calls.push(cim ? "CIM" : "StartTime");
      assert.equal(file, path.join(process.env.SystemRoot, "System32", "WindowsPowerShell", "v1.0", "powershell.exe"));
      assert.equal(options.timeout, 5000);
      assert.equal(options.maxBuffer, 4096);
      assert.ok(cim ? script.includes(`-Filter 'ProcessId = ${pid}'`) : script.includes(`GetProcessById(${pid}).StartTime`));
      if (cim && !signalError || failure === "timeout") return { error: { code: "ETIMEDOUT" } };
      const reported = failure === "stale" ? recoverAfterMs : start;
      const reportedPid = failure === "foreign" ? pid + 1 : pid;
      return { status: 0, stderr: "", stdout: cim ? `${reportedPid} ${reported}\r\n` : `${reported}\r\n` };
    });
    syncBuiltinESMExports();
    try {
      const issue = () => collectedPreplanFailureBinding(fleet), replay = () => readExternalFailedHost(fleet);
      assert.equal((await issue()).round, round);
      assert.equal(replay().collectedPreplan, true);
      assert.ok(calls.length && calls.every((call) => call === "StartTime"));
      calls.length = 0;
      signalError = "EPERM";
      assert.equal((await issue()).round, round);
      assert.equal(replay().collectedPreplan, true);
      assert.ok(calls.length && calls.every((call) => call === "CIM"));
      for (failure of ["timeout", "stale", "foreign"]) {
        await assert.rejects(issue, /original stopped batch owner/, failure);
        assert.throws(replay, /original stopped batch owner/, failure);
      }
    } finally {
      spawn.mock.restore();
      syncBuiltinESMExports();
    }
  });

test("pre-campaign receipt accepts only a reused PID that postdates its settled monitor and locks", async (t) => {
  const p = fixture(t, "ssh-late", "json-api"), round = "r20";
  fs.writeFileSync(path.join(p.h.base, "index.json"), "[]");
  const { old, local } = await externalFailureFixture(p).seed("json-api", round, false, false,
    undefined, { collectedPreplan: true, source: "b".repeat(40) });
  const fleet = readFleet(old, round), batch = path.join(old, ".fleet-operation.lock");
  const launch = path.join(path.dirname(local), ".groups-launch.lock"), operation = path.join(local, "operation.lock");
  const close = path.join(local, "monitor-local-closed.json");
  const { pid } = JSON.parse(fs.readFileSync(batch)), { recoverAfterMs } = JSON.parse(fs.readFileSync(close));
  const cutoff = Math.max(recoverAfterMs, ...[batch, launch, operation, close].flatMap((file) => {
    const s = fs.lstatSync(file, { bigint: true });
    return [s.birthtimeMs, s.mtimeMs, s.ctimeMs].map(Number);
  }));
  await delay(Math.max(20, cutoff + 20 - Date.now()));
  const present = Date.now(), originalKill = process.kill.bind(process);
  t.mock.method(process, "kill", (id, signal) => id === pid && signal === 0 ? true : originalKill(id, signal));
  const whole = treeHash(old), claim = (processStart) => collectedPreplanFailureBinding(fleet, { processStart });
  for (const start of [undefined, cutoff - 1, cutoff, present + 60_000]) {
    await assert.rejects(claim(() => start), /original stopped batch owner/);
    assert.throws(() => readExternalFailedHost(fleet, { processStart: () => start }), /original stopped batch owner/);
  }
  const processStart = (id) => id === pid ? present : undefined;
  assert.equal((await claim(processStart)).round, round);
  assert.equal(readExternalFailedHost(fleet, { processStart }).collectedPreplan, true);
  assert.equal(treeHash(old), whole);
  await assert.rejects(claim(() => {
    fs.appendFileSync(launch, "\n");
    return present;
  }), /custody changed/);
  fs.renameSync(close, close + ".offline");
  await assert.rejects(claim(processStart), /ENOENT|closed monitor lease/);
});

test("orphaned receipt refuses a batch-owner change during the final child-lock rescan", async (t) => {
  const p = fixture(t, "ssh-late", "json-api"), round = "r20";
  p.deps.plan = (options, deps) => productionPlan(options, { ...deps, roleCheck: () => [] });
  fs.writeFileSync(path.join(p.h.base, "index.json"), "[]");
  const { old, local } = await externalFailureFixture(p).seed("json-api", round, false, true);
  const fleet = readFleet(old, round), batch = path.join(old, ".fleet-operation.lock"), child = path.join(local, "operation.lock");
  const original = fs.readFileSync(batch);
  const open = fs.openSync;
  for (const [lastRead, read] of [[3, () => externalFailedHostBinding(fleet, { orphaned: true })],
    [2, () => readExternalFailedHost(fleet)]]) {
    let reads = 0;
    const mock = t.mock.method(fs.default, "openSync", (file, ...args) => {
      if (file === child && ++reads === lastRead)
        fs.writeFileSync(batch, JSON.stringify({ ...JSON.parse(original), pid: process.pid }));
      return open(file, ...args);
    });
    syncBuiltinESMExports();
    try {
      assert.throws(read, /external failure custody changed or recovery is active/);
      assert.equal(reads, lastRead);
    } finally {
      mock.mock.restore();
      syncBuiltinESMExports();
      fs.writeFileSync(batch, original);
    }
  }
});

test("retained orphan receipt survives a proved reuse of its stopped Windows owner PID", { timeout: 60000 }, async (t) => {
  const p = fixture(t, "ssh-late", "hardening"), root = p.h.base;
  p.deps.plan = (options, deps) => productionPlan(options, { ...deps, roleCheck: () => [] });
  fs.writeFileSync(path.join(root, "index.json"), "[]");
  const { old, local } = await externalFailureFixture(p).seed("json-api", "r20", false, true);
  const fleet = readFleet(old, "r20"), lock = path.join(old, ".fleet-operation.lock");
  const { pid } = JSON.parse(fs.readFileSync(lock));
  const receipt = path.join(old, "receipts", "external-failed-host.json");
  const timestamps = (file) => {
    // Replay reads integer milliseconds; floating stats can round up at the boundary.
    const s = fs.lstatSync(file, { bigint: true });
    return [s.birthtimeMs, s.mtimeMs, s.ctimeMs].map(Number);
  };
  const lastLock = Math.max(...[lock, path.join(local, "operation.lock"),
    path.join(path.dirname(local), ".groups-launch.lock")].flatMap(timestamps));
  const receiptStamp = new Date(lastLock + 1000);
  fs.utimesSync(receipt, receiptStamp, receiptStamp);
  const latest = Math.max(...timestamps(receipt));
  const beforeReceipt = lastLock + 1;
  assert.ok(beforeReceipt < latest);
  await delay(Math.max(20, latest + 20 - Date.now()));
  const started = Date.now(), stop = process.kill.bind(process);
  assert.ok(started > latest);
  const tree = treeHash(old);
  t.mock.method(process, "kill", (id, signal) => id === pid && signal === 0 ? true : stop(id, signal));
  assert.throws(() => externalFailedHostBinding(fleet, { orphaned: true }), /original stopped batch owner/);
  assert.throws(() => readExternalFailedHost(fleet, { processStart: () => undefined }), /original stopped batch owner/);
  assert.throws(() => readExternalFailedHost(fleet, { processStart: () => beforeReceipt }), /original stopped batch owner/);
  assert.throws(() => readExternalFailedHost(fleet, { processStart: () => latest }), /original stopped batch owner/);
  assert.throws(() => readExternalFailedHost(fleet, { processStart: () => Date.now() + 60000 }), /original stopped batch owner/);
  const row = readExternalFailedHost(fleet, { processStart: (id) => id === pid ? started : undefined });
  assert.equal(row.round, "r20");
  assert.equal(row.externalFailureSha256, fileHash(receipt));
  assert.equal(treeHash(old), tree);
  assert.throws(() => readExternalFailedHost(fleet, { processStart() {
    fs.appendFileSync(receipt, "\n");
    return started;
  } }), /external failure receipt changed during replay/);
});

test("retained stopped JSON audit receipt accepts only proved reuse of either owner PID", { timeout: 60000 }, async (t) => {
  const p = fixture(t, "ssh-late", "json-api"), root = p.h.base, round = "r20";
  p.deps.plan = (options, deps) => productionPlan(options, { ...deps, roleCheck: () => [] });
  fs.writeFileSync(path.join(root, "index.json"), "[]");
  const { old, local, receiptFile } = await externalFailureFixture(p).seed("json-api", round, false, false, undefined, { stoppedAuditWait: true });
  const fleet = readFleet(old, round), batch = path.join(old, ".fleet-operation.lock"), recovery = path.join(local, "stream-recovery.lock");
  const stamps = (file) => {
    const s = fs.lstatSync(file, { bigint: true });
    return [s.birthtimeMs, s.mtimeMs, s.ctimeMs].map(Number);
  };
  const lastLock = Math.max(...[batch, recovery, path.join(local, "operation.lock"),
    path.join(path.dirname(local), ".groups-launch.lock")].flatMap(stamps));
  const receiptTime = new Date(lastLock + 1000);
  fs.utimesSync(receiptFile, receiptTime, receiptTime);
  const latest = Math.max(...stamps(receiptFile)), started = latest + 1, tree = treeHash(old);
  const owners = [batch, recovery].map((file) => JSON.parse(fs.readFileSync(file)).pid);
  const stop = process.kill.bind(process);
  let present;
  t.mock.method(Date, "now", () => started);
  t.mock.method(process, "kill", (id, signal) => {
    if (signal !== 0 || !owners.includes(id)) return stop(id, signal);
    if (id === present) return true;
    throw Object.assign(new Error("absent"), { code: "ESRCH" });
  });
  for (present of owners) {
    assert.throws(() => externalFailedHostBinding(fleet, { stoppedAuditWait: true }),
      present === owners[0] ? /requires the original stopped batch owner/ : /requires both controller owners stopped/);
    for (const time of [undefined, lastLock + 1, latest, started + 1])
      assert.throws(() => readExternalFailedHost(fleet, { processStart: () => time }), /requires both controller owners stopped/);
    const row = readExternalFailedHost(fleet, { processStart: (pid) => pid === present ? started : undefined });
    assert.equal(row.externalFailureSha256, fileHash(receiptFile));
    assert.equal(row.stoppedAuditWait, true);
  }
  assert.equal(treeHash(old), tree);
  present = owners[1];
  let lookups = 0;
  assert.throws(() => readExternalFailedHost(fleet, { processStart() {
    if (++lookups === 2) fs.appendFileSync(recovery, "\n");
    return started;
  } }), /external failure custody changed or recovery is active/);
  assert.equal(lookups, 2);
  assert.ok(p.events().every(({ boundary, method }) => boundary !== "provider" || method === "GET"));
});

for (const kind of ["attempt", "posted create", "marked Catalog create", "keepalive JSON create", "keepalive Browser create", "orphaned supervisor"])
for (const scenario of kind === "marked Catalog create" || kind.startsWith("keepalive ") ? ["absent", "renamed old ID"]
  : ["absent", "renamed old ID", "old tag on a different ID", "incomplete census", "late recovery"]) {
  test(`external failed ${kind} before create: ${scenario}`, { timeout: 60000 }, async (t) => {
    const target = "hardening", next = "r21", p = fixture(t, "ssh-late", target), root = p.h.base;
    p.deps.plan = (options, deps) => productionPlan(options, { ...deps, roleCheck: () => [] });
    fs.writeFileSync(path.join(root, "index.json"), "[]");
    const { prepare, approve, seed } = externalFailureFixture(p);
    const markedCatalog = kind === "marked Catalog create", sshKeepalive = kind.startsWith("keepalive ");
    const oldGroup = markedCatalog ? "catalog-page" : kind === "keepalive Browser create" ? "fullstack-browser" : "json-api";
    const { old, local, state, receiptFile } = await seed(oldGroup, "r20",
      markedCatalog || sshKeepalive || kind === "posted create", kind === "orphaned supervisor", undefined, { sshKeepalive });
    if (sshKeepalive) assert.equal(readExternalFailedHost(readFleet(old, "r20")).externalFailureSha256, fileHash(receiptFile));
    const custody = treeHash(old);
    assert.equal(await prepare(next, target), 3);
    const approved = await approve(next, target), recovery = path.join(local, "stream-recovery.lock");
    if (scenario === "renamed old ID") fs.writeFileSync(p.hosts, JSON.stringify([{ id: Number(state.id ?? state.createPending.dropletId), name: "renamed", tags: [] }]));
    if (scenario === "old tag on a different ID") fs.writeFileSync(p.hosts, JSON.stringify([{ id: 702, name: "unrelated", tags: [state.tag] }]));
    if (scenario === "incomplete census") fs.writeFileSync(p.hosts + ".census-first", JSON.stringify({ droplets: [], meta: { total: 1 } }));
    if (scenario === "late recovery") {
      p.deps.WorkerClass = class extends p.deps.WorkerClass {
        constructor(entry, options) { fs.writeFileSync(recovery, "external recovery started"); super(entry, options); }
      };
    }
    const exit = await fleetMain(approved, p.deps);
    assert.equal(exit, scenario === "absent" ? 3 : 2, JSON.stringify(p.refusals()));
    const calls = p.events().filter(({ boundary }) => boundary === "provider");
    assert.ok(calls.some(({ method, path }) => method === "GET" && path === "/v2/droplets?page=1&per_page=200"));
    assert.deepEqual(calls.filter(({ method }) => method !== "GET").map(({ method, group }) => [method, group]),
      scenario === "absent" ? [["POST", target]] : []);
    if (scenario !== "absent") {
      const current = JSON.parse(fs.readFileSync(path.join(root, target, target, `groups-${next}`, "state.json")));
      assert.equal(current.createIntentAt, undefined);
    }
    if (scenario === "late recovery") fs.unlinkSync(recovery);
    assert.equal(treeHash(old), custody);
  });
}

test("continuation child refuses a historical staged lock acquired after parent intent", { timeout: 60000 }, async (t) => {
  const p = fixture(t), retained = path.join(p.h.temp, "retained"), [first, group] = groupNames;
  const historical = ["r20", "--fleet-root", retained];
  const source = ["--commit", commit, "--ssh-key", "42", "--account-id", accountId, "--context", context];
  assert.equal(await fleetMain([...historical, "--prepare", ...source], p.deps), 3);
  assert.equal(await fleetMain([...historical, "--detach", "--print-approval"], p.deps), 3);
  const oldApproval = p.output.at(-1).approvalSha256;
  assert.equal(await fleetMain([...historical, "--detach", "--approve-reviewed-merged-ready", oldApproval],
    { ...p.deps, main: async () => 2 }), 2);
  const fleet = readFleet(retained, "r20").manifest, token = fleet.jobs[0].token, at = new Date().toISOString();
  const local = path.join(retained, first, "groups-r20");
  const archiveSha256 = "a".repeat(64);
  fs.mkdirSync(local, { recursive: true });
  fs.writeFileSync(path.join(local, "state.json"), JSON.stringify({
    ...reservation({ round: fleet.round, commit, token, fleet, group: first }, at),
    provider: fleet.provider, fullGroupQualified: false, status: "collected", id: "900", ip: "192.0.2.200",
    createIntentAt: at, collectedAt: at, deletionIntentAt: at, destroyedAt: at, archiveSha256, evidenceSha256: "b".repeat(64),
    evidence: "evidence-Synthetic", extractionAttempts: ["evidence-Synthetic"], evidenceOutcome: "validated", exitCode: 0,
    validation: { status: "verified", campaign: `r20-${token}`, collectionIntegrity: "manifest-verified" },
  }));
  fs.writeFileSync(path.join(p.h.base, "index.json"), JSON.stringify([{ root: retained, checkout: path.join(p.h.temp, "no-measured-checkout"),
    round: fleet.round, commit, archives: { [first]: archiveSha256 } }]));
  const independent = ["r21", "--continuation-root", p.h.base, "--group", group];
  assert.equal(await fleetMain([...independent, "--prepare", ...source], p.deps), 3);
  assert.equal(await fleetMain([...independent, "--detach", "--print-approval"], p.deps), 3);
  const { approvalSha256, subject } = p.output.at(-1), oldLock = path.join(retained, ".fleet-operation.lock");
  assert.deepEqual(subject.continuation.indexedCustody, [{ root: fs.realpathSync(retained),
    manifestSha256: fileHash(path.join(retained, "fleet-r20.json")), lock: null,
    launch: fileHash(path.join(retained, "launch-intent.json")) }]);
  assert.ok(!fs.existsSync(oldLock));
  let barrierReached = false;
  p.deps.WorkerClass = class extends p.deps.WorkerClass {
    constructor(entry, options) {
      assert.ok(fs.existsSync(path.join(p.h.base, group, "launch-intent.json")));
      assert.ok(!fs.existsSync(path.join(retained, "remaining-intent.json")));
      // Model a live remaining owner acquiring its lock before consuming intent.
      fs.writeFileSync(oldLock, JSON.stringify({ pid: process.pid, approvalSha256: digest("remaining action") }), { flag: "wx" });
      barrierReached = true;
      super(entry, options);
    }
  };
  assert.equal(await fleetMain([...independent, "--detach", "--approve-reviewed-merged-ready", approvalSha256], p.deps),
    2, JSON.stringify(p.output.at(-1)));
  assert.ok(barrierReached);
  const trace = p.events().filter(({ boundary }) => boundary === "provider");
  assert.ok(trace.some(({ method, path }) => method === "GET" && path.startsWith("/v2/droplets?")), "child reached its fresh census");
  assert.ok(trace.every(({ method }) => method === "GET"), "no provider mutation");
  assert.equal(p.saved(path.join(group, group)).createIntentAt, undefined);
});

for (const scenario of ["different group", "named replacement", "named replacement after guarded download", "retired original", "retired original changed at dispatch", "changed replacement", "duplicate abandonment"]) test(`a retained terminal download checks a ${scenario}`, { timeout: 120000 }, async (t) => {
  const first = "json-api", second = "localized-marketplace", denied = "hardening", changed = "live-delivery", revoked = "recoverable-live";
  const retiredAtDispatch = scenario === "retired original changed at dispatch";
  const p = fixture(t, "success", undefined, retiredAtDispatch ? {
    path: [first, "receipts", "retained-download-retired.json"], retainedReceipt: true, group: second, round: "r24",
  } : scenario === "changed replacement" ? {
    path: [first, "receipts", "retained-download-abandonment.json"], retainedReceipt: true, group: first, round: "r22",
  } : { path: [first, "receipts", "retained-download.json"], retainedReceipt: true, group: changed, invalidateGroup: revoked });
  fs.writeFileSync(path.join(p.h.base, "index.json"), "[]");
  p.deps.inspect = () => assert.fail("no result to inspect");
  const args = (group, round = "r21") => [round, "--continuation-root", p.h.base, "--group", group];
  const prepare = (group, round, extra = []) => fleetMain([...args(group, round), "--prepare", "--commit", commit,
    "--ssh-key", "42", "--account-id", accountId, "--context", context, ...extra], p.deps);
  const approve = async (group, round) => {
    assert.equal(await fleetMain([...args(group, round), "--detach", "--print-approval"], p.deps), 3);
    return [...args(group, round), "--detach", "--approve-reviewed-merged-ready", p.output.at(-1).approvalSha256];
  };
  assert.equal(await prepare(first), 3);
  assert.equal(await fleetMain(await approve(first), p.deps), 3);
  const slot = path.join(p.h.base, first), { local, savePath, state, download, lock } = interruptDownload(slot, first, "r21");
  await assert.rejects(prepare(second), /unresolved custody/);
  const observationName = "results.tgz.expected.sha256", observation = path.join(local, observationName);
  const retiredOriginal = scenario === "retired original" || retiredAtDispatch;
  const observed = scenario === "named replacement after guarded download" || retiredOriginal;
  const hashLine = `${"a".repeat(64)}  results.tgz\n`;
  if (observed) {
    fs.writeFileSync(observation, `${hashLine}\n`, { flag: "wx" });
    assert.throws(() => retainedDownloadBinding(readFleet(slot, "r21")));
    fs.writeFileSync(observation, hashLine);
  }
  const record = path.join(slot, "receipts", "retained-download.json"), binding = retainedDownloadBinding(readFleet(slot, "r21"));
  assert.equal(Object.hasOwn(binding.files, observationName), observed);
  for (const name of ["RESULTS.TGZ", "results.tgz.synced", "results.tgz.expected.sha256.tmp", "STATE.JSON.TMP", "STREAM-RECOVERY.LOCK", "MONITOR-INVALID.JSON"]) {
    const conflict = path.join(local, name);
    fs.writeFileSync(conflict, "", { flag: "wx" });
    try { assert.throws(() => retainedDownloadBinding(readFleet(slot, "r21")), /conflicting launch, recovery or collection custody/, name); }
    finally { fs.unlinkSync(conflict); }
  }
  fs.writeFileSync(record, JSON.stringify({ schema: "benchmark-retained-download/v1", binding, operatorProofSha256: "e".repeat(64) }), { flag: "wx" });
  const original = p.events().filter((row) => row.group === first);
  const protectedFiles = [savePath, lock, download, record, ...(observed ? [observation] : [])], before = protectedFiles.map((file) => fs.readFileSync(file));
  if (scenario === "named replacement after guarded download")
    assert.equal(await prepare(second), 3, "a valid original hash does not block a different monitored group");
  await assert.rejects(prepare(first, "r22"), /already reserved/);
  if (scenario !== "different group") {
    const abandonment = path.join(slot, "receipts", "retained-download-abandonment.json");
    const named = { schema: "benchmark-retained-download-abandonment/v1",
      retainedReceiptSha256: fileHash(record), successorRound: "r22", operatorProofSha256: "f".repeat(64) };
    fs.writeFileSync(abandonment, JSON.stringify(named), { flag: "wx" });
    await assert.rejects(prepare(first, "r23"), /already reserved/);
    await assert.rejects(prepare(first, "r22", ["--offline-handoff"]), /offline handoff/);
    assert.equal(await prepare(first, "r22"), 3, "only the named monitored replacement can prepare");
    await assert.rejects(prepare(first, "r23"), /already reserved/);
    const replacement = await inspectContinuation(p.h.base, p.deps);
    const history = replacement.report.groups.find((row) => row.group === first);
    assert.deepEqual(history.attempts.map(({ round, outcome }) => [round, outcome]), [["r21", "retained-download"], ["r22", "prepared"]]);
    assert.equal(history.result, undefined);
    const launch = await approve(first, "r22"), approval = p.output.at(-1).subject.continuation;
    const successor = path.join(p.h.base, `${first}--r22`), manifest = readFleet(successor, "r22").manifest;
    if (scenario === "changed replacement") {
      assert.equal(await fleetMain(launch, p.deps), 2, "the dispatch fence must refuse a change after create intent");
      assert.equal(JSON.parse(fs.readFileSync(abandonment)).operatorProofSha256, "0".repeat(64));
      assert.ok(p.refusals().flat().includes("local custody or cancellation refused create before dispatch"));
      assert.deepEqual(p.events().filter((row) => row.method === "POST").map(({ group }) => group), [first]);
      const refused = JSON.parse(fs.readFileSync(path.join(successor, first, "groups-r22/state.json")));
      assert.equal(refused.status, "reserved"); assert.equal(refused.createIntentAt, undefined);
      assert.ok(protectedFiles.every((file, i) => fs.readFileSync(file).equals(before[i])));
      return;
    }
    const checkPeers = (round) => recheckContinuationPeers(p.h.base, approval.indexSha256, manifest.provider, first, approval.peers, round);
    assert.deepEqual(approval.peers[0].replacement, { round: "r22", receipt: fileHash(abandonment) });
    assert.throws(() => checkPeers("r23"), /only its named replacement/);
    const current = checkPeers("r22"), census = JSON.parse(fs.readFileSync(p.hosts));
    assert.equal(assertFleetCensus(census, manifest, undefined, current), true);
    assert.throws(() => assertFleetCensus([], manifest, undefined, current), /owned droplet missing/);
    assert.throws(() => assertFleetCensus(census, manifest, undefined, [state]), /different reservation/);
    for (const [change, error] of [[{ retainedReceiptSha256: "0".repeat(64) }, /abandonment binding differs/],
      [{ successorRound: "r21" }, /separately reviewed higher round/], [{ operatorProofSha256: "e".repeat(64) }, /separately reviewed higher round/],
      [{ operatorProofSha256: "0".repeat(64) }, /approved peer changed/]]) {
      fs.writeFileSync(abandonment, JSON.stringify({ ...named, ...change }));
      try { assert.throws(() => checkPeers("r22"), error); }
      finally { fs.writeFileSync(abandonment, JSON.stringify(named)); }
    }
    try {
      fs.writeFileSync(abandonment, JSON.stringify({ ...named, operatorProofSha256: "0".repeat(64) }));
      await assert.rejects(fleetMain(launch, p.deps), /fleet-exact-approval-required/);
    } finally { fs.writeFileSync(abandonment, JSON.stringify(named)); }
    assert.equal(await fleetMain(launch, p.deps), 3, JSON.stringify(p.output.at(-1)));
    assert.deepEqual(p.events().filter((row) => row.method === "POST").map(({ group }) => group), [first, first]);
    assert.equal(p.events().some(({ method }) => method === "DELETE"), false);
    if (scenario === "duplicate abandonment") {
      interruptDownload(successor, first, "r22");
      const nextRecord = path.join(successor, "receipts", "retained-download.json");
      fs.writeFileSync(nextRecord, JSON.stringify({ schema: "benchmark-retained-download/v1",
        binding: retainedDownloadBinding(readFleet(successor, "r22")), operatorProofSha256: "c".repeat(64) }), { flag: "wx" });
      assert.equal(await prepare(second), 3, "two owned peers are allowed when the second does not authorize another replacement");
      fs.writeFileSync(path.join(successor, "receipts", "retained-download-abandonment.json"), JSON.stringify({ ...named,
        retainedReceiptSha256: fileHash(nextRecord), successorRound: "r23" }), { flag: "wx" });
      await assert.rejects(approve(second), /duplicate retained download abandonment/);
      assert.equal(fs.existsSync(path.join(p.h.base, second, "launch-intent.json")), false);
      assert.equal(p.events().filter(({ method }) => method === "POST").length, 2);
      return;
    }
    const successorState = JSON.parse(fs.readFileSync(path.join(successor, first, "groups-r22/state.json")));
    const saved = syntheticCollected(successor, manifest, first, successorState, new Date().toISOString());
    const replayDeps = { ...p.deps, inspect(input) {
      assert.equal(input.folder, saved.folder); assert.equal(input.round, "r22"); assert.equal(input.commit, manifest.commit);
      return saved.report;
    } };
    const replayed = await inspectContinuation(p.h.base, replayDeps);
    const verified = replayed.report.groups.find(({ group }) => group === first);
    assert.deepEqual(verified.attempts.map(({ round, outcome }) => [round, outcome]), [["r21", "retained-download"], ["r22", "verified"]]);
    assert.equal(verified.result.archiveSha256, fileHash(saved.file));
    if (retiredOriginal) {
      const retired = path.join(slot, "receipts", "retained-download-retired.json");
      const archived = { schema: "benchmark-retained-download-retired/v1", retainedReceiptSha256: fileHash(record),
        abandonmentSha256: fileHash(abandonment), replacementLaunchSha256: fileHash(path.join(successor, "launch-intent.json")),
        archiveSha256: "a".repeat(64), operatorProofSha256: digest("verified original removal") };
      fs.writeFileSync(retired, JSON.stringify(archived), { flag: "wx" });
      assert.throws(() => checkPeers("r22"), /retained download is retired/);
      const scan = await continuationAdmission(p.h.base, second, replayDeps);
      assert.equal(scan.subject.peers, undefined);
      assert.equal(scan.subject.unconfirmed[0].id, state.id);
      if (retiredAtDispatch) {
        fs.writeFileSync(p.hosts, "[]");
        assert.equal(await prepare(second, "r24"), 3);
        const next = await approve(second, "r24");
        const nextSlot = fs.readdirSync(p.h.base).find((name) => name === second || name === `${second}--r24`);
        assert.ok(nextSlot);
        const savedPath = path.join(p.h.base, nextSlot, second, "groups-r24", "state.json");
        assert.equal(await fleetMain(next, p.deps), 2, JSON.stringify(p.refusals()));
        assert.equal(JSON.parse(fs.readFileSync(retired)).operatorProofSha256, "0".repeat(64), "proof changed after create intent");
        assert.ok(p.refusals().flat().includes("local custody or cancellation refused create before dispatch"));
        const refused = JSON.parse(fs.readFileSync(savedPath));
        assert.equal(refused.status, "reserved");
        assert.equal(refused.createIntentAt, undefined);
        assert.deepEqual(p.events().filter((row) => row.method === "POST").map(({ group }) => group), [first, first]);
        assert.ok(protectedFiles.every((file, i) => fs.readFileSync(file).equals(before[i])));
        return;
      }
      for (const earlierProof of ["e".repeat(64), named.operatorProofSha256]) {
        fs.writeFileSync(retired, JSON.stringify({ ...archived, operatorProofSha256: earlierProof }));
        await assert.rejects(continuationAdmission(p.h.base, second, replayDeps), /retained download retirement requires a new operator proof/);
      }
      fs.writeFileSync(retired, JSON.stringify({ ...archived, replacementLaunchSha256: digest("wrong launch") }));
      await assert.rejects(continuationAdmission(p.h.base, second, replayDeps), /retained download retirement binding differs/);
      fs.writeFileSync(retired, JSON.stringify({ ...archived, archiveSha256: digest("different archive") }));
      await assert.rejects(continuationAdmission(p.h.base, second, replayDeps), /differs from its saved archive hash/);
      fs.writeFileSync(retired, JSON.stringify(archived));
      const hosts = JSON.parse(fs.readFileSync(p.hosts));
      fs.writeFileSync(p.hosts, JSON.stringify(hosts.filter(({ id }) => String(id) === state.id)));
      assert.equal(await prepare(denied, "r23"), 3);
      assert.equal(await fleetMain(await approve(denied, "r23"), p.deps), 2, "a listed original still blocks create");
      assert.equal(p.events().filter(({ method }) => method === "POST").length, 2);
      fs.writeFileSync(p.hosts, "[]");
      assert.equal(await prepare(second, "r24"), 3);
      assert.equal(await fleetMain(await approve(second, "r24"), p.deps), 3, JSON.stringify(p.output.at(-1)));
      assert.deepEqual(p.events().filter(({ method }) => method === "POST").map(({ group }) => group), [first, first, second]);
      assert.equal(p.events().some(({ method }) => method === "DELETE"), false);
      assert.ok(protectedFiles.every((file, i) => fs.readFileSync(file).equals(before[i])));
      return;
    }
    try {
      fs.writeFileSync(abandonment, JSON.stringify({ ...named, operatorProofSha256: "0".repeat(64) }));
      await assert.rejects(inspectContinuation(p.h.base, replayDeps), /named replacement launch did not approve this retained receipt/);
      await assert.rejects(prepare(second), /named replacement launch did not approve this retained receipt/);
    } finally { fs.writeFileSync(abandonment, JSON.stringify(named)); }
    assert.ok(protectedFiles.every((file, i) => fs.readFileSync(file).equals(before[i])), "old custody remains byte-identical after replacement");
    if (observed) {
      fs.writeFileSync(observation, `${"b".repeat(64)}  results.tgz\n`);
      assert.throws(() => checkPeers("r22"), /retained download binding differs/);
      assert.equal(p.events().filter(({ method }) => method === "POST").length, 2);
    }
    return;
  }
  await assert.rejects(prepare(second, undefined, ["--offline-handoff"]), /offline handoff/);
  assert.equal(await prepare(second), 3);
  assert.equal(await prepare(denied), 3);
  assert.equal(await prepare(changed), 3);
  assert.equal(await prepare(revoked), 3);
  const reject = await approve(denied), report = await inspectContinuation(p.h.base, p.deps);
  assert.equal(report.report.status, "incomplete");
  const prior = report.report.groups.find((row) => row.group === first);
  assert.equal(prior.outcome, "retained-download"); assert.equal(prior.retryable, undefined); assert.equal(prior.result, undefined);
  assert.equal(p.output.at(-1).subject.continuation.peers[0].kind, "retained-download");
  const inventory = fs.readFileSync(p.hosts), altered = JSON.parse(inventory);
  altered[0].tags = [];
  fs.writeFileSync(p.hosts, JSON.stringify(altered));
  try {
    assert.equal(await fleetMain(reject, p.deps), 2);
    assert.ok(p.refusals().some((messages) => messages.some((message) => /tag/.test(message))));
    assert.equal(p.events().filter((row) => row.method === "POST").length, 1);
  } finally { fs.writeFileSync(p.hosts, inventory); }
  try {
    assert.equal(await fleetMain(await approve(changed), p.deps), 2);
    assert.equal(JSON.parse(fs.readFileSync(record)).operatorProofSha256, "0".repeat(64), "fixture changed custody after intent");
    const refused = p.saved(path.join(changed, changed));
    assert.equal(refused.status, "reserved"); assert.equal(refused.createIntentAt, undefined);
    assert.equal(refused.id, undefined);
    assert.equal(p.events().filter((row) => row.method === "POST").length, 1);
    assert.ok(protectedFiles.slice(0, -1).every((file, i) => fs.readFileSync(file).equals(before[i])), "original collector files unchanged");
  } finally { fs.writeFileSync(record, before.at(-1)); }
  const invalid = path.join(local, "monitor-invalid.json");
  try {
    assert.equal(await fleetMain(await approve(revoked), p.deps), 2, "a revocation after the final snapshot blocks dispatch");
    assert.ok(fs.existsSync(invalid), "fixture revoked the old monitor after intent");
    const refused = p.saved(path.join(revoked, revoked));
    assert.equal(refused.status, "reserved"); assert.equal(refused.createIntentAt, undefined);
    assert.equal(p.events().filter((row) => row.method === "POST").length, 1);
    assert.ok(protectedFiles.every((file, i) => fs.readFileSync(file).equals(before[i])), "prior custody unchanged");
  } finally { if (fs.existsSync(invalid)) fs.unlinkSync(invalid); }
  assert.equal(await fleetMain(await approve(second), p.deps), 3);
  assert.deepEqual(p.events().filter((row) => row.method === "POST").map(({ group }) => group), [first, second]);
  assert.deepEqual(p.events().filter((row) => row.group === first), original);
  assert.ok(protectedFiles.every((file, i) => fs.readFileSync(file).equals(before[i])), "old custody remains byte-identical");

});

test("independent approved detach plans once under both locks and consumes only the exact approval", { timeout: 60000 }, async (t) => {
  const group = "localized-marketplace", p = fixture(t, "success", group);
  const root = path.join(p.h.base, group), lock = path.join(root, ".fleet-operation.lock");
  const outer = path.join(p.h.base, continuationLock), intent = path.join(root, "launch-intent.json");
  const args = ["r21", "--continuation-root", p.h.base, "--group", group];
  fs.writeFileSync(path.join(p.h.base, "index.json"), "[]");
  const plans = [], { catalogProvider } = p.deps;
  let change = false, placements = 0;
  p.deps.plan = async (options, deps) => {
    plans.push([fs.existsSync(outer), fs.existsSync(lock)]);
    const result = await productionPlan(options, { ...deps, roleCheck: () => [] });
    if (!change) return result;
    const subject = { ...result.subject, declaration: "different synthetic action" };
    return { ...result, subject, approvalSha256: digest(JSON.stringify(subject)) };
  };
  p.deps.catalogProvider = (...args) => { placements++; return catalogProvider(...args); };
  assert.equal(await fleetMain([...args, "--prepare", "--commit", commit, "--ssh-key", "42", "--account-id", accountId,
    "--context", context], p.deps), 3);
  const detach = [...args, "--detach"];
  assert.equal(await fleetMain([...detach, "--print-approval"], p.deps), 3);
  const { approvalSha256, subject } = p.output.at(-1);
  assert.deepEqual(plans.splice(0), [[false, false]]);
  const approved = [...detach, "--approve-reviewed-merged-ready", approvalSha256];
  const posts = () => p.events().filter(({ method }) => method === "POST");
  change = true;
  const before = placements;
  await assert.rejects(fleetMain(approved, p.deps), /fleet-exact-approval-required/);
  const stalePlans = plans.splice(0);
  assert.equal(placements, before, "stale approval cannot reach placement");
  assert.deepEqual(fs.readdirSync(root), ["fleet-r21.json"]);
  assert.ok(!fs.existsSync(outer));
  assert.deepEqual(p.workers, []);
  assert.deepEqual(posts(), []);
  change = false;
  assert.equal(await fleetMain(approved, p.deps), 3);
  assert.deepEqual(plans, [[true, true]]);
  assert.equal(placements, before + 1);
  assert.equal(fs.readFileSync(intent, "utf8"), JSON.stringify({
    schema: "benchmark-group-fleet-staged-launch-intent/v1", approvalSha256, subject,
  }, null, 2) + "\n");
  assert.equal(p.workers.length, 1);
  assert.deepEqual(posts().map((row) => row.group), [group]);
  assert.deepEqual(stalePlans, [[true, true]]);
});

test("independent approved detach refuses an empty receipts directory added under the attempt lock", { timeout: 60000 }, async (t) => {
  for (const stage of ["action build", "final checkpoint"]) await t.test(stage, async (t) => {
    const group = "localized-marketplace", p = fixture(t, "success", group);
    const root = path.join(p.h.base, group), manifest = path.join(root, "fleet-r21.json");
    const outer = path.join(p.h.base, continuationLock), lock = path.join(root, ".fleet-operation.lock");
    const receipts = path.join(root, "receipts");
    const args = ["r21", "--continuation-root", p.h.base, "--group", group];
    fs.writeFileSync(path.join(p.h.base, "index.json"), "[]");
    let armed = false, placementClosed = false, placements = 0, plans = 0, injected = false;
    const inject = () => {
      assert.ok(fs.existsSync(outer) && fs.existsSync(lock));
      fs.mkdirSync(receipts);
      injected = true;
    };
    p.deps.plan = async (options, deps) => {
      const result = await productionPlan(options, { ...deps, roleCheck: () => [] });
      if (armed) {
        plans++;
        if (stage === "action build") inject();
      }
      return result;
    };
    const { catalogProvider } = p.deps;
    p.deps.catalogProvider = (...args) => {
      const run = catalogProvider(...args), { close } = run;
      if (armed) placements++;
      run.close = async () => {
        await close();
        if (armed) placementClosed = true;
      };
      return run;
    };
    p.deps.interrupted = () => {
      if (stage === "final checkpoint" && placementClosed && !injected) inject();
      return false;
    };
    assert.equal(await fleetMain([...args, "--prepare", "--commit", commit, "--ssh-key", "42", "--account-id", accountId,
      "--context", context], p.deps), 3);
    const detach = [...args, "--detach"];
    assert.equal(await fleetMain([...detach, "--print-approval"], p.deps), 3);
    const approved = [...detach, "--approve-reviewed-merged-ready", p.output.at(-1).approvalSha256];
    const before = fs.readFileSync(manifest), stages = new Map();
    armed = true;
    const refusal = await fleetMain(approved, p.deps, stages).then(() => undefined, (error) => error);
    assert.equal(injected, true);
    assert.deepEqual(p.events().filter(({ method }) => method === "POST").map(({ method }) => method), []);
    assert.match(refusal?.message ?? "", /unlaunched attempt changed/);
    assert.equal(stages.get(refusal), stage === "action build" ? "initial-plan" : "final-pre-intent-recheck");
    assert.equal(plans, 1);
    assert.equal(placements, stage === "action build" ? 0 : 1);
    assert.deepEqual(p.workers, []);
    assert.deepEqual(fs.readFileSync(manifest), before);
    assert.deepEqual(fs.readdirSync(root).sort(), ["fleet-r21.json", "receipts"]);
    assert.deepEqual(fs.readdirSync(receipts), []);
    assert.ok(!fs.existsSync(outer));
  });
});

test("independent continuation admits two remote-active hosts and collects a failed terminal host without waiting for its peer", { timeout: 90000 }, async (t) => {
  const p = fixture(t, "independent-overlap"), first = "json-api", second = "localized-marketplace", denied = "catalog-page";
  fs.writeFileSync(path.join(p.h.base, "index.json"), "[]");
  p.deps.inspect = () => assert.fail("no collected results yet");
  const args = (group) => ["r21", "--continuation-root", p.h.base, "--group", group];
  const prepare = (group) => fleetMain([...args(group), "--prepare", "--commit", commit,
    "--ssh-key", "42", "--account-id", accountId, "--context", context], p.deps);
  const approve = async (group) => {
    assert.equal(await fleetMain([...args(group), "--detach", "--print-approval"], p.deps), 3);
    return [...args(group), "--detach", "--approve-reviewed-merged-ready", p.output.at(-1).approvalSha256];
  };
  const wait = async (ready) => {
    const deadline = Date.now() + 30000;
    while (!ready()) { assert.ok(Date.now() < deadline, "synthetic readiness deadline"); await delay(50); }
  };
  const active = (group) => p.events().some((row) => row.group === group && row.boundary === "remote-active");
  const handoff = () => !fs.existsSync(path.join(p.h.base, ".continuation-operation.lock"));
  const finish = (group) => fs.writeFileSync(path.join(p.h.temp, "finish-" + group), "");
  const running = [];
  const launch = (approved) => {
    const promise = fleetMain(approved, p.deps); promise.catch(() => {}); running.push(promise); return promise;
  };
  try {
    assert.equal(await prepare(first), 3);
    const approved = await approve(first);
    const firstRun = launch(approved);
    await wait(() => active(first) && handoff());
    await assert.rejects(fleetMain(approved, p.deps), /already attempted/);
    const firstRoot = path.join(p.h.base, first, first), local = path.join(firstRoot, "groups-r21");
    const registrationPath = path.join(local, "monitor-registration.json"), temporarilyMissing = registrationPath + ".fixture-hold";
    fs.renameSync(registrationPath, temporarilyMissing);
    try { await assert.rejects(prepare(second), (e) => e.code === "ENOENT"); }
    finally { fs.renameSync(temporarilyMissing, registrationPath); }
    assert.equal(fs.existsSync(path.join(p.h.base, second)), false);

    assert.equal(await prepare(denied), 3);
    const deniedApproval = await approve(denied);
    const limit = p.hosts + ".limit";
    const inventory = fs.readFileSync(p.hosts, "utf8");
    assert.equal(JSON.parse(inventory).length, 1);
    fs.writeFileSync(limit, "1");
    try { assert.equal(await fleetMain(deniedApproval, p.deps), 2); }
    finally { fs.unlinkSync(limit); }
    assert.deepEqual(p.output.at(-1).groups, [{ group: denied, outcome: "error", error: "group-operation-failed",
      uncertain: false, providerDiagnostic: { code: "account-capacity" }, controllerStage: "controller-launch" }]);
    const refused = p.saved(path.join(denied, denied));
    assert.equal(refused.status, "reserved"); assert.equal(refused.createIntentAt, undefined); assert.equal(refused.id, undefined);
    assert.deepEqual(refused.control.ledger, []);
    const refusedRoot = path.join(p.h.base, denied, denied);
    assert.ok(!fs.existsSync(path.join(refusedRoot, ".groups-launch.lock")) && !fs.existsSync(path.join(refusedRoot, "groups-r21/operation.lock")));
    assert.ok(!fs.existsSync(path.join(p.h.base, continuationLock)));
    assert.equal(fs.readFileSync(p.hosts, "utf8"), inventory);
    const deniedEvents = p.events().filter((row) => row.group === denied);
    assert.ok(deniedEvents.some((row) => row.method === "GET" && row.path.startsWith("/v2/droplets?")));
    assert.ok(deniedEvents.every((row) => row.boundary !== "provider" || row.method === "GET"));
    assert.ok(!deniedEvents.some((row) => ["ssh", "upload", "monitor"].includes(row.boundary)));
    assert.deepEqual(p.events().filter((row) => row.method === "POST").map(({ group }) => group), [first]);

    assert.equal(await prepare(second), 3);
    const secondApproval = await approve(second);
    assert.deepEqual(p.output.at(-1).subject.continuation.peers.map(({ id }) => id), ["101"]);
    fs.writeFileSync(limit, "2"); // The first host still occupies one slot.
    try {
      launch(secondApproval);
      await wait(() => active(second) && handoff());
    } finally { fs.unlinkSync(limit); }
    const events = p.events();
    assert.deepEqual(events.filter((row) => row.method === "POST").map(({ group }) => group), [first, second]);
    assert.deepEqual(events.filter((row) => row.boundary === "remote-active").map(({ group, id }) => [group, id]), [[first, "101"], [second, "102"]]);
    assert.ok(!events.some((row) => row.boundary === "monitor-terminal"));
    const inFlight = (await inspectContinuation(p.h.base, p.deps)).report.groups.filter((g) => g.outcome === "running");
    assert.deepEqual(inFlight.map((g) => [g.group, g.attempts[0].commit, g.attempts[0].host.size]), [[first, commit, "c-8"], [second, commit, "c-8"]]);

    finish(first);
    assert.equal(await firstRun, 3);
    // Advance only the fixture's post-close timestamp beyond the existing lease embargo.
    const closedPath = path.join(local, "monitor-local-closed.json"), closed = JSON.parse(fs.readFileSync(closedPath));
    const leaseWindow = closed.recoverAfterMs - closed.closedAtMs;
    closed.closedAtMs = Date.now() - leaseWindow - 1; closed.recoverAfterMs = closed.closedAtMs + leaseWindow;
    fs.writeFileSync(closedPath, JSON.stringify(closed));
    const s = p.saved(path.join(first, first)), terminal = JSON.parse(fs.readFileSync(path.join(local, "monitor-terminal.json")));
    const collect = harness(t, { stateRoot: firstRoot, hostId: s.id });
    const report = Object.assign(syntheticInspection("failed"), { schema: "benchmark-isolated-group-campaign-inspection/v1",
      campaign: terminal.campaign, selection: s.selection, placement: savedPlacement(s),
      supervisedTerminal: { registrationSha256: s.control.monitor.registrationSha256, sealSha256: terminal.sealSha256 } });
    collect.setArchive(archive(metadata()));
    assert.equal(await collect.task({ inspect: async () => report, run(...argv) {
      const [binary, args] = argv, droplets = JSON.parse(fs.readFileSync(p.hosts));
      collect.hosts(droplets);
      const result = collect.run(...argv);
      if (binary === "doctl" && args[2] === "delete") {
        assert.equal(args[3], "101");
        assert.ok(!p.events().some((row) => row.group === second && row.boundary === "monitor-terminal"));
        fs.writeFileSync(p.hosts, JSON.stringify(droplets.filter(({ id }) => String(id) !== args[3])));
      }
      return result;
    } }).collect(), 1);
    assert.equal(collect.deletes, 1);
    assert.ok(collect.saved().destroyedAt && fs.existsSync(path.join(local, "results.tgz")));
    assert.equal(collect.saved().validation.status, "failed");
    assert.deepEqual(JSON.parse(fs.readFileSync(p.hosts)).map(({ id }) => id), [102]);
  } finally {
    finish(first); finish(second);
    await Promise.all(running);
  }
});

test("a settled continuation placement refusal leaves the unallocated slot available", async (t) => {
  const p = fixture(t), group = "json-api";
  fs.writeFileSync(path.join(p.h.base, "index.json"), "[]");
  const args = ["r21", "--continuation-root", p.h.base, "--group", group, "--prepare", "--commit", commit,
    "--ssh-key", "42", "--account-id", accountId, "--context", context];
  const available = p.deps.catalogProvider;
  p.deps.catalogProvider = syntheticCatalogProvider(syntheticPlacement([]));
  await assert.rejects(fleetMain(args, p.deps), /no supported c-8/);
  assert.deepEqual(fs.readdirSync(path.join(p.h.base, group)), []);
  p.deps.catalogProvider = available;
  assert.equal(await fleetMain(args, p.deps), 3);
  assert.deepEqual(p.events(), []);
});

for (const change of ["none", "after handoff", "after create intent", "cancel before dispatch", "cancel at provider", "new batch after intent", "state moved during replay", "external failure after intent",
  "sibling offline", "sibling offline with lock after intent"]) test(`a retired setup retry: ${change}`, { timeout: 60000 }, async (t) => {
  const sibling = change.startsWith("sibling "), group = sibling ? "hardening" : "json-api", target = "json-api";
  const lockFile = "stream-recovery.lock", childDir = [group, group, "groups-r19"];
  const markers = { "after create intent": [...childDir, lockFile], "cancel before dispatch": [...childDir, "cancelled"],
    "cancel at provider": [...childDir, "cancelled"], "new batch after intent": [group, ".fleet-operation.lock"],
    "external failure after intent": ["hardening", "hardening", "groups-r20", lockFile],
    "sibling offline with lock after intent": [...childDir, "operation.lock"] };
  const cancel = { "cancel before dispatch": 2, "cancel at provider": 3 }[change];
  const dispatch = markers[change] ? { path: markers[change], cancel } : change === "state moved during replay"
    ? { path: [...childDir, "state.json"], move: true } : undefined;
  const p = fixture(t, "ssh-late", target, dispatch), root = p.h.base, prior = path.join(root, group);
  p.deps.plan = (options, deps) => productionPlan(options, { ...deps, roleCheck: () => [] });
  fs.writeFileSync(path.join(root, "index.json"), "[]");
  const args = (r) => [r, "--continuation-root", root, "--group", r === "r19" ? group : target];
  const prepare = (r) => fleetMain([...args(r), "--prepare", "--commit", commit,
    "--ssh-key", "42", "--account-id", accountId, "--context", context], p.deps);
  const approve = async (r) => {
    assert.equal(await fleetMain([...args(r), "--detach", "--print-approval"], p.deps), 3);
    return [...args(r), "--detach", "--approve-reviewed-merged-ready", p.output.at(-1).approvalSha256];
  };
  assert.equal(await prepare("r19"), 3);
  assert.equal(await fleetMain(await approve("r19"), { ...p.deps, main: async () => 2 }), 2);
  const fleet = readFleet(prior, "r19").manifest, local = path.join(prior, group, "groups-r19");
  const evidence = "evidence-Synthetic", dir = path.join(local, evidence), ms = Date.now(), at = new Date(ms).toISOString();
  fs.mkdirSync(dir, { recursive: true });
  const entries = [{ name: "exit-code", body: "124\n" }], bytes = archive(entries);
  fs.writeFileSync(path.join(dir, entries[0].name), entries[0].body);
  const tar = path.join(local, "results.tgz");
  fs.writeFileSync(tar, bytes);
  const state = { ...reservation({ round: "r19", commit, token: fleet.jobs[0].token, group, fleet }),
    provider: fleet.provider, status: "retired", id: "703", ip: "192.0.2.1", createIntentAt: at, deletionIntentAt: at, destroyedAt: at,
    evidence, extractionAttempts: [evidence], archiveSha256: digest(bytes), evidenceSha256: treeHash(dir), fullGroupQualified: false,
    retirement: { kind: "setup-failed", evidenceSha256: "a".repeat(64) } };
  const observation = JSON.stringify({ schema: "benchmark-failed-setup-host/v1", hostId: state.id, unit: state.unit,
    observedAtMs: ms, setupFailed: true, exitCode: 124 });
  const receipt = JSON.stringify(setupEvidence(observation, state, terminalSetupScript(state, 124), 124, ms, ms));
  fs.writeFileSync(path.join(local, "failed-setup-host.json"), receipt);
  fs.writeFileSync(path.join(local, "state.json"), JSON.stringify({ ...state, retirement: { kind: "setup-failed", evidenceSha256: digest(receipt) } }));
  if (change === "external failure after intent") await externalFailureFixture(p).seed("hardening", "r20");
  if (sibling) for (const payload of [tar, dir]) fs.renameSync(payload, payload + ".offline");

  assert.equal(await prepare("r21"), 3);
  const slot = sibling ? target : `${group}--r21`;
  const approved = await approve("r21"), next = path.join(root, slot);
  let handedOff = false;
  p.deps.WorkerClass = class extends p.deps.WorkerClass {
    constructor(entry, options) {
      assert.ok(fs.existsSync(path.join(next, "launch-intent.json")));
      if (change === "after handoff") fs.writeFileSync(path.join(local, lockFile), "{}", { flag: "wx" });
      handedOff = true;
      super(entry, options);
    }
  };
  const code = await fleetMain(approved, p.deps);
  assert.ok(handedOff);
  const canCreate = change === "none" || change === "sibling offline";
  assert.equal(p.events().filter(({ method }) => method === "POST").length, Number(canCreate),
    `provider POST count: ${JSON.stringify(p.refusals())}`);
  assert.equal(code, canCreate ? 3 : 2);
  if (!canCreate) {
    const lock = dispatch ? path.join(root, ...dispatch.path) : path.join(local, lockFile);
    if (dispatch?.move) assert.ok(!fs.existsSync(lock) && fs.existsSync(lock + ".moved"));
    else assert.ok(fs.existsSync(lock));
    const nextState = p.saved(path.join(slot, target));
    if (change === "external failure after intent") {
      assert.ok(p.refusals().flat().some((message) => /external failure/.test(message)));
      assert.ok(nextState.createIntentAt, "the existing external refusal retains the successor intent");
      fs.unlinkSync(lock);
      return;
    }
    assert.equal(nextState.createIntentAt, undefined); assert.equal(nextState.status, "reserved");
    if (dispatch?.move) fs.renameSync(lock + ".moved", lock);
    else fs.unlinkSync(lock);
    const admission = await continuationAdmission(root, target);
    assert.equal(admission.rows.find((row) => row.group === target).outcome, "not-created");
  }
});

test("continuation appends authorized retries after no-create and retirement while keeping a prepared sibling", { timeout: 60000 }, async (t) => {
  const p = fixture(t), group = "json-api", other = "localized-marketplace";
  const index = path.join(p.h.base, "index.json"), oldSlot = path.join(p.h.base, group), sibling = path.join(p.h.base, other);
  fs.writeFileSync(index, "[]");
  p.deps.inspect = () => { assert.fail("there is no collected evidence to replay"); };
  p.deps.main = async () => 2; // A settled child refusal before its state directory exists.
  const args = (round, group) => [round, "--continuation-root", p.h.base, "--group", group];
  const prepare = (round, group) => fleetMain([...args(round, group), "--prepare", "--commit", commit,
    "--ssh-key", "42", "--account-id", accountId, "--context", context], p.deps);
  const preview = async (round, group) => {
    assert.equal(await fleetMain([...args(round, group), "--detach", "--print-approval"], p.deps), 3);
    return p.output.at(-1).approvalSha256;
  };
  const detach = (round, group, hash) => fleetMain([...args(round, group), "--detach", "--approve-reviewed-merged-ready", hash], p.deps);
  assert.equal(await prepare("r19", group), 3);
  assert.equal(await prepare("r21", other), 3);
  const siblingTree = treeHash(sibling), siblingApproval = await preview("r21", other);
  const oldApproval = await preview("r19", group);
  assert.equal(await detach("r19", group, oldApproval), 2);
  await assert.rejects(detach("r19", group, oldApproval), /already attempted/);
  let { report } = await inspectContinuation(p.h.base, p.deps);
  assert.equal(report.groups.find((r) => r.group === group).outcome, "not-created");
  assert.ok(report.eligibleToRun.includes(other) && report.eligibleToRun.includes(group));
  await assert.rejects(prepare("r19", group), /higher round/);

  const local = path.join(oldSlot, group, "groups-r19"), statePath = path.join(local, "state.json"), fleet = readFleet(oldSlot, "r19").manifest;
  fs.mkdirSync(local, { recursive: true });
  const saved = (fleet) => ({ ...reservation({ round: fleet.round, commit, token: fleet.jobs[0].token, group, fleet }),
    provider: fleet.provider, fullGroupQualified: false });
  for (const status of ["creating", "reserved"]) {
    fs.writeFileSync(statePath, JSON.stringify({ ...saved(fleet), status, createIntentAt: new Date().toISOString() }));
    await assert.rejects(prepare("r20", group), status === "creating" ? /unresolved custody/ : /reserved host already has create intent/);
  }
  fs.writeFileSync(statePath, JSON.stringify(saved(fleet)));
  const oldTree = treeHash(oldSlot);
  assert.equal(await prepare("r20", group), 3);
  const retrySlot = path.join(p.h.base, `${group}--r20`), retryFleet = readFleet(retrySlot, "r20").manifest;
  assert.notEqual(retryFleet.jobs[0].token, fleet.jobs[0].token);
  await assert.rejects(prepare("r21", group), /already reserved/);
  await assert.rejects(detach("r19", group, oldApproval), /already attempted/);
  const retryApproval = await preview("r20", group);
  await assert.rejects(detach("r20", group, oldApproval), /exact-approval-required/);

  const proofDir = path.join(retrySlot, group, "groups-r20"), proofPath = path.join(proofDir, "unused-host.json");
  const ms = Date.now(), at = new Date(ms).toISOString();
  const retired = { ...saved(retryFleet), status: "retired", createIntentAt: at, deletionIntentAt: at, destroyedAt: at,
    id: "997", ip: "192.0.2.10", retirement: { kind: "unused", evidenceSha256: "a".repeat(64) } };
  const observation = JSON.stringify({ schema: "benchmark-unused-host/v1", hostId: retired.id, unit: retired.unit, observedAtMs: ms, unused: true });
  const proof = JSON.stringify(unusedEvidence(observation, retired, unusedHostScript(retired), ms, ms));
  p.deps.main = async () => {
    fs.mkdirSync(proofDir, { recursive: true });
    fs.writeFileSync(proofPath, "false proof");
    fs.writeFileSync(path.join(proofDir, "state.json"), JSON.stringify({ ...retired,
      retirement: { kind: "unused", evidenceSha256: digest(proof) } }));
    return 2;
  };
  assert.equal(await detach("r20", group, retryApproval), 2);
  await assert.rejects(prepare("r21", group), /unresolved custody/);
  fs.writeFileSync(proofPath, proof);
  const retiredTree = treeHash(retrySlot);
  assert.equal(await prepare("r21", group), 3);
  ({ report } = await inspectContinuation(p.h.base, p.deps));
  assert.deepEqual(report.groups.find((r) => r.group === group).attempts.map((r) => [r.round, r.outcome, r.attemptRoot]),
    [["r19", "not-created", oldSlot], ["r20", "unused-retired", retrySlot], ["r21", "prepared", path.join(p.h.base, `${group}--r21`)]]);
  assert.equal(await preview("r21", other), siblingApproval, "prepared sibling's original exact approval is still usable");
  assert.equal(treeHash(sibling), siblingTree);
  assert.deepEqual(p.events(), []);
  delete p.deps.main;
  const newApproval = await preview("r21", group);
  assert.equal(await detach("r21", group, newApproval), 3, JSON.stringify(p.output.at(-1)));
  await assert.rejects(detach("r21", group, newApproval), /unresolved custody|already attempted/);
  assert.deepEqual(p.events().filter((row) => row.method === "POST").map(({ group }) => group), ["json-api"]);
  assert.equal(treeHash(oldSlot), oldTree);
  assert.equal(treeHash(retrySlot), retiredTree);
  assert.equal(fs.readFileSync(index, "utf8"), "[]");
});

for (const scenario of ["admission", "nonterminal sighting", "count-mismatch sighting", "external host sighting", "malformed name sighting", "malformed tags sighting",
  "oversized array sighting", "oversized tags sighting", "incomplete absence", "malformed absence",
  "witnessed census", "absent census", "capacity", "historical ID", "replacement absent", "replacement sighted", "replacement late sighting", "replacement intent changed"]) {
test(`a quarantined unacknowledged create: ${scenario}`, { timeout: 60000 }, async (t) => {
  const mixed = scenario === "historical ID";
  const external = scenario === "external host sighting";
  const replacement = scenario.startsWith("replacement ");
  const group = mixed ? "recoverable-live" : replacement ? "mixed-production" : "json-api", other = "hardening", round = "r19", next = "r21",
    dispatch = scenario === "replacement late sighting" ? { path: [group, "receipts", "create-quarantine-witness.json"], quarantine: true }
      : scenario === "replacement intent changed" ? { path: [`${group}--${next}`, "launch-intent.json"], rewriteIntent: true } : undefined,
    p = fixture(t, "success", replacement ? group : other, dispatch), slot = path.join(p.h.base, group);
  fs.writeFileSync(path.join(p.h.base, "index.json"), "[]");
  p.deps.inspect = () => { assert.fail("no collected evidence"); };
  // This control exercises the admission and approval bytes, not Linux actor
  // source replay; the failed child is a synthetic local controller below.
  p.deps.plan = (options, deps) => productionPlan(options, { ...deps, async roleCheck(subject) {
    assert.ok([group, other, "json-api"].includes(subject.group) || external && subject.group === "fullstack-browser");
    return [];
  } });
  if (mixed) {
    const earlier = await lateCreateAttempt(t, { p });
    assert.equal(await earlier.child(), 1);
    fs.unlinkSync(earlier.locks.outer);
  }
  if (scenario === "witnessed census") retainCatalogFixture(p);
  const args = (which, name) => [which, "--continuation-root", p.h.base, "--group", name];
  const prepare = (which, name, extra = []) => fleetMain([...args(which, name), "--prepare", "--commit", commit,
    "--ssh-key", "42", "--account-id", accountId, "--context", context, ...extra], p.deps);
  assert.equal(await prepare(round, group), 3);
  assert.equal(await fleetMain([...args(round, group), "--detach", "--print-approval"], p.deps), 3);
  const approval = p.output.at(-1).approvalSha256, saved = readFleet(slot, round), fleet = saved.manifest;
  const stateRoot = path.join(slot, group), local = path.join(stateRoot, "groups-r19"), at = new Date().toISOString();
  const dead = spawnSync(process.execPath, ["-e", ""]).pid;
  const pending = { ...reservation({ round, commit, token: fleet.jobs[0].token, group, fleet }), provider: fleet.provider,
    fullGroupQualified: false, status: "creating", createIntentAt: at };
  p.deps.main = async () => {
    fs.mkdirSync(local, { recursive: true });
    fs.writeFileSync(path.join(local, "state.json"), JSON.stringify(pending));
    fs.writeFileSync(path.join(stateRoot, ".groups-launch.lock"), JSON.stringify({ pid: dead, round }));
    fs.writeFileSync(path.join(local, "operation.lock"), JSON.stringify({ pid: dead, at }));
    throw Object.assign(new Error("PRIVATE_MESSAGE"), { controlUncertain: true, controllerStage: "provider-settlement",
      providerDiagnostic: { code: "create-request", detail: "request-error" } });
  };
  assert.equal(await fleetMain([...args(round, group), "--detach", "--approve-reviewed-merged-ready", approval], p.deps), 2);
  delete p.deps.main;
  const batch = path.join(slot, ".fleet-operation.lock"), outer = path.join(p.h.base, continuationLock);
  fs.writeFileSync(batch, JSON.stringify({ ...JSON.parse(fs.readFileSync(batch)), pid: dead }));
  await assert.rejects(prepare("r20", other), /EEXIST/);
  fs.unlinkSync(outer); // synthetic operator's positive custody proof and archive, not a controller action
  await assert.rejects(prepare("r20", other), (error) => error.code === "ESRCH" || error.message.includes("unresolved custody"));
  const record = path.join(slot, "receipts", "create-quarantine.json");
  const receipt = path.join(slot, "receipts", fs.readdirSync(path.join(slot, "receipts"))[0]);
  const failure = fs.readFileSync(receipt);
  fs.writeFileSync(receipt, JSON.stringify({ ...JSON.parse(failure), SAVEDKEYCANARY: "SAVEDVALUECANARY" }));
  assert.throws(() => unacknowledgedCreateBinding(readFleet(slot, round)), (error) =>
    error.message === "create quarantine detach outcome differs" && !String(error).includes("CANARY"));
  fs.writeFileSync(receipt, failure);
  const binding = unacknowledgedCreateBinding(readFleet(slot, round));
  const proof = { schema: "benchmark-create-quarantine/v1", binding, localCustodyProofSha256: "4".repeat(64) };
  fs.writeFileSync(record, JSON.stringify(proof));
  const stopped = external ? (await externalFailureFixture(p).seed("fullstack-browser")).state : undefined;
  const sealed = treeHash(slot);
  const { report } = await inspectContinuation(p.h.base, p.deps);
  assert.ok(report.eligibleToRun.includes(other));
  assert.ok(!report.eligibleToRun.includes(group));
  assert.equal(report.groups.find((row) => row.group === group).outcome, "quarantined-create");
  await assert.rejects(prepare("r20", group), /never allocate again/);
  if (replacement) {
    const quarantineSha256 = fileHash(record), replacementSlot = `${group}--${next}`;
    const eventsBeforePrepare = p.events();
    await assert.rejects(prepare(next, group, ["--replace-quarantined-create", "0".repeat(64)]), /matching create quarantine/);
    assert.deepEqual(p.events(), eventsBeforePrepare);
    assert.ok(!fs.existsSync(path.join(p.h.base, replacementSlot)));
    assert.equal(await prepare(next, group, ["--replace-quarantined-create", quarantineSha256]), 3);
    const selected = readFleet(path.join(p.h.base, replacementSlot), next).manifest;
    assert.notEqual(selected.jobs[0].token, fleet.jobs[0].token);
    assert.equal(await fleetMain([...args(next, group), "--detach", "--print-approval"], p.deps), 3);
    const { approvalSha256, subject } = p.output.at(-1);
    assert.deepEqual(subject.continuation.quarantinedCreates.map(({ sha256 }) => sha256), [quarantineSha256]);
    if (scenario === "replacement sighted") fs.writeFileSync(p.hosts, JSON.stringify([{ id: 123, name: "renamed", tags: [pending.tag] }]));
    const code = await fleetMain([...args(next, group), "--detach", "--approve-reviewed-merged-ready", approvalSha256], p.deps);
    assert.ok(fs.existsSync(path.join(p.h.base, replacementSlot, group, "groups-r21", "state.json")), JSON.stringify(p.refusals()));
    const state = p.saved(path.join(replacementSlot, group));
    const events = p.events(), posts = events.filter((row) => row.method === "POST");
    assert.ok(!events.some((row) => row.method === "DELETE"));
    if (scenario === "replacement absent") {
      assert.equal(code, 3); assert.equal(posts.length, 1); assert.ok(state.createIntentAt);
      assert.equal(treeHash(slot), sealed);
    } else {
      assert.equal(posts.length, 0); assert.equal(code, 2); assert.equal(state.createIntentAt, undefined);
      assert.equal(state.status, "reserved");
      if (scenario === "replacement intent changed") {
        const changed = JSON.parse(fs.readFileSync(path.join(p.h.base, replacementSlot, "launch-intent.json")));
        assert.equal(changed.approvalSha256, "0".repeat(64));
        assert.equal(treeHash(slot), sealed);
      } else {
        const witness = JSON.parse(fs.readFileSync(path.join(slot, "receipts", "create-quarantine-witness.json")));
        assert.deepEqual(witness, { schema: "benchmark-create-quarantine-witness/v1", quarantineSha256, dropletId: "123" });
      }
      assert.equal(fileHash(path.join(local, "state.json")), binding.stateSha256);
    }
    return;
  }
  assert.equal(await prepare(next, other), 3);
  const preview = await fleetMain([...args(next, other), "--detach", "--print-approval"], p.deps);
  assert.equal(preview, 3);
  const [old] = p.output.at(-1).subject.continuation.quarantinedCreates;
  assert.equal(old.sha256, fileHash(record)); assert.equal(old.group, group);
  const nextFleet = readFleet(path.join(p.h.base, other), next).manifest;
  recheckCreateQuarantine(p.h.base, old, nextFleet);
  if (scenario !== "admission") {
    const providerMatch = { id: 123, name: pending.name, tags: [] };
    if (scenario === "nonterminal sighting") fs.writeFileSync(p.hosts + ".census-next", JSON.stringify(providerMatch));
    if (scenario === "count-mismatch sighting") fs.writeFileSync(p.hosts + ".census-first", JSON.stringify({
      droplets: [{ ...providerMatch, name: "renamed", tags: [pending.tag] }, { id: 124, tags: null }], meta: { total: 3 },
    }));
    if (external) fs.writeFileSync(p.hosts + ".census-first", JSON.stringify({
      droplets: [{ id: Number(stopped.id), name: stopped.name, tags: [stopped.tag] }, providerMatch], meta: { total: 2 },
    }));
    if (scenario === "malformed name sighting" || scenario === "malformed tags sighting") {
      const match = scenario === "malformed name sighting"
        ? { ...providerMatch, name: null, tags: [pending.tag] } : { ...providerMatch, tags: null };
      fs.writeFileSync(p.hosts + ".census-first", JSON.stringify({ droplets: [match], meta: { total: 1 } }));
    }
    if (scenario === "oversized array sighting" || scenario === "oversized tags sighting") {
      const rows = scenario === "oversized array sighting"
        ? [...Array.from({ length: 200 }, (_, i) => ({ id: i + 1000, name: "other", tags: [] })), providerMatch]
        : [{ ...providerMatch, name: "renamed", tags: [...Array(256).fill("other"), pending.tag] }];
      fs.writeFileSync(p.hosts + ".census-first", JSON.stringify({ droplets: rows, meta: { total: rows.length } }));
    }
    if (scenario === "incomplete absence" || scenario === "malformed absence")
      fs.writeFileSync(p.hosts + ".census-first", JSON.stringify({
        droplets: [{ id: 123, name: "unrelated", tags: scenario === "malformed absence" ? null : [] }],
        meta: { total: scenario === "malformed absence" ? 1 : 2 },
      }));
    if (mixed) {
      assert.deepEqual(p.output.at(-1).subject.continuation.postedCreates.map(({ dropletId }) => dropletId), ["123"]);
      fs.writeFileSync(p.hosts + ".census-first", JSON.stringify({
        droplets: [{ id: 123, name: "renamed", tags: [] }], meta: { total: 1 },
      }));
    }
    if (scenario === "witnessed census") fs.writeFileSync(p.hosts, JSON.stringify([providerMatch]));
    if (["absent census", "capacity"].includes(scenario)) {
      fs.writeFileSync(p.hosts, JSON.stringify([{ id: 123, name: "unrelated", tags: [] }]));
      if (scenario === "capacity") fs.writeFileSync(p.hosts + ".limit", "1");
    }
    const approved = p.output.at(-1).approvalSha256;
    const code = await fleetMain([...args(next, other), "--detach", "--approve-reviewed-merged-ready", approved], p.deps);
    const events = p.events();
    const state = p.saved(path.join(other, other));
    const firstPost = events.findIndex((row) => row.method === "POST");
    const preCreate = firstPost === -1 ? events : events.slice(0, firstPost);
    const census = preCreate.filter((row) => row.method === "GET" && row.path.startsWith("/v2/droplets?"));
    assert.deepEqual(census.map((row) => row.path), ["/v2/droplets?page=1&per_page=200"], "no second inventory, later page or retake");
    const provider = events.filter((row) => row.boundary === "provider"), at = provider.indexOf(census[0]);
    assert.deepEqual([provider[at - 1]?.path, provider[at + 1]?.path], ["/v2/account", "/v2/account"], "the response is account-bracketed");
    if (scenario === "absent census") {
      assert.equal(code, 3);
      assert.ok(state.createIntentAt);
      assert.equal(events.filter((row) => row.method === "POST" && row.group === other).length, 1);
      assert.equal(treeHash(slot), sealed);
      return;
    }
    assert.equal(code, 2);
    assert.ok(!events.some((row) => row.method === "POST" || row.method === "DELETE"));
    assert.equal(state.createIntentAt, undefined, "no create intent");
    const witness = path.join(slot, "receipts", "create-quarantine-witness.json");
    if (!scenario.endsWith(" sighting") && scenario !== "witnessed census") {
      assert.ok(!fs.existsSync(witness));
      const refusal = mixed ? "historical host is listed" : scenario === "capacity" ? "account capacity unavailable" : "pre-create census incomplete";
      assert.ok(p.refusals().flat().some((line) => line.includes(refusal)));
    }
    else {
      assert.deepEqual(JSON.parse(fs.readFileSync(witness)), { schema: "benchmark-create-quarantine-witness/v1", quarantineSha256: old.sha256, dropletId: "123" });
      if (scenario === "nonterminal sighting") fs.unlinkSync(p.hosts + ".census-next");
      if (scenario.endsWith(" sighting") && scenario !== "nonterminal sighting") fs.unlinkSync(p.hosts + ".census-first");
      fs.writeFileSync(p.hosts, JSON.stringify([{ ...providerMatch, name: "renamed", tags: [] }]));
      await assert.rejects(prepare("r22", "recoverable-live"), /witnessed in provider inventory/);
      assert.ok(!fs.existsSync(path.join(p.h.base, "recoverable-live")));
      assert.deepEqual(p.events(), events, "the witness refuses admission before any new provider command");
      const { report: after } = await inspectContinuation(p.h.base, p.deps);
      assert.deepEqual(after.eligibleToRun, []);
      const blocked = after.groups.find((row) => row.group === group);
      assert.deepEqual([blocked.outcome, blocked.attempts.at(-1).outcome], ["blocked", "quarantined-create-witnessed"]);
      assert.deepEqual(after.groups.find((row) => row.group === "catalog-page"), report.groups.find((row) => row.group === "catalog-page"));
      if (scenario === "witnessed census") {
        const bytes = fs.readFileSync(witness);
        fs.writeFileSync(witness, JSON.stringify({ ...JSON.parse(bytes), dropletId: "WITNESSCANARY" }));
        await assert.rejects(inspectContinuation(p.h.base, p.deps), (error) =>
          error.message === "create quarantine witness differs" && !String(error).includes("CANARY"));
        await assert.rejects(prepare("r22", "recoverable-live"), /witnessed in provider inventory/);
        fs.writeFileSync(witness, bytes);
      }
      assert.equal(fileHash(path.join(local, "state.json")), binding.stateSha256);
      assert.ok(!p.events().some((row) => row.method === "POST" || row.method === "DELETE"));
    }
    return;
  }
  assert.throws(() => recheckCreateQuarantine(p.h.base, old, fleet), /only other groups/);
  assert.throws(() => recheckCreateQuarantine(p.h.base, old, { ...nextFleet, provider: { accountId: "user:elsewhere" } }), /saved account/);
  const census = (rows) => checkQuarantineCensus(p.h.base, [old], nextFleet, rows);
  census([]);
  census([{ id: 123, name: "unrelated", tags: ["production"] }]);
  assert.ok(!JSON.stringify(old).includes(pending.tag), "the next approval need not carry the old provider tag");
  census([{ id: 123, name: "unrelated" }]);
  assert.throws(() => census([{ id: 123, name: "unrelated", tags: [null] }]), /invalid create quarantine census rows/);
  assert.equal(treeHash(slot), sealed);
  assert.equal(p.events().filter((row) => row.method === "POST").length, 0);
  fs.writeFileSync(record, JSON.stringify({ ...proof, binding: { ...binding, stateSha256: "a".repeat(64) } }));
  assert.throws(() => recheckCreateQuarantine(p.h.base, old, nextFleet), /quarantine binding differs/);
  await assert.rejects(prepare("r22", other), /quarantine binding differs/);
  fs.writeFileSync(record, JSON.stringify(proof));
  assert.throws(() => census([{ id: 123, name: "renamed", tags: [pending.tag] }]), /witnessed in provider inventory/);
  assert.deepEqual(JSON.parse(fs.readFileSync(path.join(slot, "receipts", "create-quarantine-witness.json"))), {
    schema: "benchmark-create-quarantine-witness/v1", quarantineSha256: old.sha256, dropletId: "123",
  });
  assert.equal(fileHash(path.join(local, "state.json")), binding.stateSha256);
  // Even if later inventory is empty or has a different name and tags, a new
  // prepare and the locked gate cannot reinterpret the original as unwitnessed.
  await assert.rejects(prepare("r22", other), /witnessed in provider inventory/);
  assert.throws(() => recheckCreateQuarantine(p.h.base, old, nextFleet), /witnessed in provider inventory/);
});
}

test("continuation retries past a create that errored after its launch deadline once the operator released its custody and the child recheck settled it", { timeout: 60000 }, async (t) => {
  const p = fixture(t), group = "json-api", slot = path.join(p.h.base, group);
  fs.writeFileSync(path.join(p.h.base, "index.json"), "[]");
  p.deps.inspect = () => { assert.fail("there is no collected evidence to replay"); };
  const args = (round) => [round, "--continuation-root", p.h.base, "--group", group];
  const prepare = (round, failures) => fleetMain([...args(round), "--prepare", "--commit", commit,
    "--ssh-key", "42", "--account-id", accountId, "--context", context], p.deps, failures);
  assert.equal(await prepare("r19"), 3);
  assert.equal(await fleetMain([...args("r19"), "--detach", "--print-approval"], p.deps), 3);
  const approval = p.output.at(-1).approvalSha256, fleet = readFleet(slot, "r19").manifest;
  const stateRoot = path.join(slot, group), local = path.join(stateRoot, "groups-r19"), at = new Date().toISOString();
  const ids = { dropletId: "123", actionId: "456" }, statePath = path.join(local, "state.json"), receipt = path.join(local, createErroredReceipt);
  const launchLock = path.join(stateRoot, ".groups-launch.lock"), operationLock = path.join(local, "operation.lock");
  const pending = { ...reservation({ round: "r19", commit, token: fleet.jobs[0].token, group, fleet }), provider: fleet.provider,
    fullGroupQualified: false, status: "creating", createIntentAt: at, createPending: ids };
  // The launch reached its create deadline with the action still in progress. Its
  // process has since exited: the child locks are its exact records naming a dead owner.
  const dead = spawnSync(process.execPath, ["-e", ""]).pid;
  p.deps.main = async () => {
    fs.mkdirSync(local, { recursive: true }); fs.writeFileSync(statePath, JSON.stringify(pending));
    fs.writeFileSync(launchLock, `${JSON.stringify({ pid: dead, round: "r19" })}\n`);
    fs.writeFileSync(operationLock, `${JSON.stringify({ pid: dead, at })}\n`);
    throw Object.assign(new Error("PRIVATE_MESSAGE"), { controlUncertain: true, providerDiagnostic: { code: "create-action-pending" } });
  };
  assert.equal(await fleetMain([...args("r19"), "--detach", "--approve-reviewed-merged-ready", approval], p.deps), 2);
  assert.deepEqual(p.output.at(-1).groups.map(({ outcome, uncertain }) => [outcome, uncertain]), [["error", true]]);
  delete p.deps.main;
  // The launch process has since exited: its retained batch lock names a dead owner.
  const batch = path.join(slot, ".fleet-operation.lock");
  fs.writeFileSync(batch, `${JSON.stringify({ ...JSON.parse(fs.readFileSync(batch)), pid: dead })}\n`);
  const outer = path.join(p.h.base, continuationLock);
  assert.ok(fs.existsSync(outer)); await assert.rejects(prepare("r20"), /EEXIST/);
  // The child's own --collect, read-only on the saved account, with the real controller.
  let action = "in-progress";
  const providerReads = [];
  const child = () => controller({ round: "r19", stateDir: stateRoot, collect: true }, { repo: p.deps.repo, sleep: async () => {}, run(binary, argv) {
    assert.equal(binary, "doctl"); assert.deepEqual(argv.slice(-2), ["--context", context]);
    const command = argv.slice(0, -2); providerReads.push(command[0] === "account" ? "account" : command[1] === "action" ? "action" : command[2]);
    const ok = (value) => ({ status: 0, stdout: JSON.stringify(value), stderr: "" });
    if (command[0] === "account") return ok({ uuid: userId, droplet_limit: 20 });
    if (command[1] === "action") return ok([{ id: 456, type: "create", resource_type: "droplet", resource_id: action === "errored" ? 123 : null, status: action }]);
    if (command[2] === "get") return { status: 1, stdout: "", stderr: "", providerDiagnostic: { code: "get-http", httpStatus: 404 } };
    assert.deepEqual(command, ["compute", "droplet", "list", "--single-response", "--output", "json"]); return ok([]);
  } }).collect();
  // A dead PID in the child's lock records is not proof that the launch's process tree
  // settled: the child refuses before any provider read and leaves its locks.
  await assert.rejects(child(), /original launch custody retained/);
  assert.deepEqual(providerReads, []); assert.ok([launchLock, operationLock].every((lock) => fs.existsSync(lock)));
  // The operator's custody step for the child: its controller, provider worker and their
  // descendants are accounted for and gone; then its launch and operation locks are released.
  fs.unlinkSync(launchLock); fs.unlinkSync(operationLock);
  assert.equal(await child(), 3, "still running: nothing changes");
  assert.ok(![launchLock, operationLock].some((lock) => fs.existsSync(lock))); assert.equal(JSON.parse(fs.readFileSync(statePath)).createErrored, undefined);
  action = "errored";
  assert.equal(await child(), 1);
  assert.deepEqual(providerReads.slice(-9), ["account", "action", "account", "account", "get", "account", "account", "list", "account"]);
  const resolved = JSON.parse(fs.readFileSync(statePath)), record = fs.readFileSync(receipt, "utf8");
  assert.deepEqual(resolved.createErrored, { ...ids, evidenceSha256: digest(record) });
  assert.ok(![launchLock, operationLock, path.join(local, "create-recheck.lock")].some((lock) => fs.existsSync(lock)), "no child lock is left");
  // The child recheck settles only the child. The outer continuation lock and the dead
  // batch lock stay; continuation remains closed until the operator's custody step.
  assert.ok(fs.existsSync(outer) && fs.existsSync(batch)); await assert.rejects(prepare("r20"), /EEXIST/);
  // A lock that appears after admission's scan refuses at its final recheck.
  const admission = await continuationAdmission(p.h.base, group, { repo: p.deps.repo, inspect: p.deps.inspect });
  admission.recheck();
  for (const lock of [launchLock, operationLock, path.join(local, "create-recheck.lock")]) {
    fs.writeFileSync(lock, "SYNTHETIC");
    assert.throws(() => admission.recheck(), /custody changed/, path.basename(lock));
    fs.unlinkSync(lock);
  }
  admission.recheck();
  // The operator's documented custody step: the outer lock names this group, its
  // owner and process tree are accounted for and gone; keep its bytes, then release it.
  assert.equal(JSON.parse(fs.readFileSync(outer)).group, group);
  fs.unlinkSync(outer);
  fs.writeFileSync(receipt, record.replace('"droplets": 0', '"droplets": 4'));
  const failures = new Map();
  await assert.rejects(prepare("r20", failures), (error) => /unresolved custody: selected provider-errored create/.test(error.message)
    && failures.get(error) === "continuation-admission; custody-replay", "a changed receipt is not resolved");
  fs.writeFileSync(receipt, record);
  let { report } = await inspectContinuation(p.h.base, p.deps);
  assert.deepEqual(report.groups.find((r) => r.group === group).attempts.map((r) => [r.round, r.outcome]), [["r19", "create-errored"]]);
  assert.ok(report.eligibleToRun.includes(group));
  const tree = treeHash(slot);
  assert.equal(await prepare("r20"), 3);
  ({ report } = await inspectContinuation(p.h.base, p.deps));
  assert.deepEqual(report.groups.find((r) => r.group === group).attempts.map((r) => [r.round, r.outcome]), [["r19", "create-errored"], ["r20", "prepared"]]);
  assert.equal(treeHash(slot), tree, "the resolved attempt is never rewritten");
  assert.deepEqual(p.events().filter((row) => row.method === "POST"), []);
  // Review round 2, finding 2. The successor's real child rechecks the old attempt
  // immediately before its create. Here the old attempt takes its operation lock during
  // the create's own account check, after the new launch intent: no POST is sent.
  assert.equal(await fleetMain([...args("r20"), "--detach", "--print-approval"], p.deps), 3);
  const retryApproval = p.output.at(-1).approvalSha256;
  fs.writeFileSync(`${p.hosts}.late-lock`, operationLock);
  assert.equal(await fleetMain([...args("r20"), "--detach", "--approve-reviewed-merged-ready", retryApproval], p.deps), 2);
  assert.deepEqual(p.output.at(-1).groups.map(({ group: name, outcome }) => [name, outcome]), [[group, "error"]]);
  assert.ok(fs.existsSync(path.join(p.h.base, `${group}--r20`, "launch-intent.json")), "the refusal came after the new launch intent");
  assert.ok(fs.existsSync(operationLock), "the old attempt's lock is left alone");
  assert.deepEqual(p.events().filter((row) => row.method === "POST"), []);
  const retry = JSON.parse(fs.readFileSync(path.join(p.h.base, `${group}--r20`, group, "groups-r20", "state.json")));
  assert.equal(retry.createIntentAt, undefined); assert.notEqual(retry.status, "creating");
});

// Review round 3: the same persisted continuation. A json-api launch, optionally an
// --offline-handoff one, stopped at its create deadline with the POST's IDs. The child
// state is the one the launch saves before its create; the launch's process tree has
// since been accounted for by the operator's custody step for the child locks.
async function lateCreateAttempt(t, { offline = false, p = fixture(t) } = {}) {
  const group = "json-api", slot = path.join(p.h.base, group);
  fs.writeFileSync(path.join(p.h.base, "index.json"), "[]");
  p.deps.inspect = () => { assert.fail("there is no collected evidence to replay"); };
  const args = (round) => [round, "--continuation-root", p.h.base, "--group", group];
  const prepare = (round) => fleetMain([...args(round), "--prepare", "--commit", commit, "--ssh-key", "42", "--account-id", accountId,
    "--context", context, ...(offline && round === "r19" ? ["--offline-handoff"] : [])], p.deps);
  assert.equal(await prepare("r19"), 3);
  assert.equal(await fleetMain([...args("r19"), "--detach", "--print-approval"], p.deps), 3);
  const approval = p.output.at(-1).approvalSha256, fleet = readFleet(slot, "r19").manifest;
  assert.equal(fleet.single.offlineHandoff, offline ? true : undefined);
  const stateRoot = path.join(slot, group), local = path.join(stateRoot, "groups-r19"), statePath = path.join(local, "state.json");
  const locks = { launch: path.join(stateRoot, ".groups-launch.lock"), operation: path.join(local, "operation.lock"),
    batch: path.join(slot, ".fleet-operation.lock"), outer: path.join(p.h.base, continuationLock) };
  const pending = { ...reservation({ round: "r19", commit, token: fleet.jobs[0].token, group, fleet }), provider: fleet.provider,
    fullGroupQualified: false, benchPackage: true, gitSource: true, quietBootstrap: "prelogin",
    control: { schema: "benchmark-control-ledger/v1", helperSha256: guardianSha256, ledger: [], sealed: [],
      ...(offline ? {} : { monitor: { schema: "benchmark-supervised-control/v1", id: "c".repeat(32), phase: "pending" } }) },
    status: "creating", createIntentAt: new Date().toISOString(), createPending: { dropletId: "123", actionId: "456" } };
  const dead = spawnSync(process.execPath, ["-e", ""]).pid;
  p.deps.main = async () => {
    fs.mkdirSync(local, { recursive: true }); fs.writeFileSync(statePath, JSON.stringify(pending));
    fs.writeFileSync(locks.launch, `${JSON.stringify({ pid: dead, round: "r19" })}\n`);
    fs.writeFileSync(locks.operation, `${JSON.stringify({ pid: dead, at: pending.createIntentAt })}\n`);
    throw Object.assign(new Error("PRIVATE_MESSAGE"), { controlUncertain: true, providerDiagnostic: { code: "create-action-pending" } });
  };
  assert.equal(await fleetMain([...args("r19"), "--detach", "--approve-reviewed-merged-ready", approval], p.deps), 2);
  delete p.deps.main;
  fs.writeFileSync(locks.batch, `${JSON.stringify({ ...JSON.parse(fs.readFileSync(locks.batch)), pid: dead })}\n`);
  fs.unlinkSync(locks.launch); fs.unlinkSync(locks.operation); // The custody step for the child.
  // The child's own collect with the real controller and a synthetic provider on the saved account.
  const provider = { action: "errored", droplets: [], reads: [], deletes: 0 };
  const owned = () => { const s = JSON.parse(fs.readFileSync(statePath)); return { id: 123, name: s.name, tags: [...tags, s.tag],
    size_slug: s.host.size, region: { slug: s.host.region }, networks: { v4: [{ type: "public", ip_address: "192.0.2.10" }] } }; };
  const ok = (value) => ({ status: 0, stdout: JSON.stringify(value), stderr: "" });
  const run = (binary, argv) => {
    if (binary === "ssh") {
      provider.reads.push("ssh"); const s = JSON.parse(fs.readFileSync(statePath));
      assert.ok(argv.includes("StrictHostKeyChecking=yes") && argv.at(-1) === unusedHostScript(s, { bootstrap: true }), "only the pinned unused proof");
      return ok({ schema: "benchmark-unused-host/v1", hostId: s.id, unit: s.unit, unused: true, observedAtMs: Date.now() });
    }
    if (binary === "git") return p.h.run(binary, argv, 60000);
    assert.equal(binary, "doctl"); assert.deepEqual(argv.slice(-2), ["--context", context]);
    const command = argv.slice(0, -2);
    provider.reads.push(command[0] === "account" ? "account" : command[1] === "action" ? "action" : command[2]);
    if (command[0] === "account") return ok({ uuid: userId, droplet_limit: 20 });
    if (command[1] === "action") return ok([{ id: 456, type: "create", resource_type: "droplet", resource_id: 123, status: provider.action }]);
    if (command[2] === "get") {
      const rows = provider.droplets.filter(({ id }) => String(id) === command[3]);
      return rows.length ? ok(rows) : { status: 1, stdout: "", stderr: "", providerDiagnostic: { code: "get-http", httpStatus: 404 } };
    }
    if (command[2] === "list") return ok(provider.droplets);
    assert.deepEqual(command, ["compute", "droplet", "delete", "123", "--force"]);
    provider.deletes++; provider.droplets = provider.droplets.filter(({ id }) => id !== 123); return ok([]);
  };
  const child = (options = {}, deps = {}) => controller({ round: "r19", stateDir: stateRoot, collect: true, ...options },
    { repo: p.deps.repo, sleep: async () => {}, run, ...deps }).collect();
  return { p, group, slot, args, prepare, stateRoot, local, statePath, locks, provider, owned, child,
    posts: () => p.events().filter(({ boundary, method }) => boundary === "provider" && method === "POST") };
}

// Review round 3, finding 1. The previous controller refused the witnessing collect but
// left the receipt acceptable, and the successor's census fenced only setup-recovery IDs:
// its real worker sent a POST with droplet 123 still in the inventory.
for (const change of ["witnessed before approval", "witnessed with a stale approval", "renamed posted droplet in the census", "witnessed with a failed publication and a stale approval"]) {
  test(`a continuation successor sends no create when its earlier provider-errored attempt's droplet is ${change}`, { timeout: 60000 }, async (t) => {
    const a = await lateCreateAttempt(t);
    assert.equal(await a.child(), 1, "the errored action and absence settle the attempt");
    const resolved = JSON.parse(fs.readFileSync(a.statePath));
    assert.ok(resolved.createErrored && !resolved.createErrored.reappeared);
    fs.unlinkSync(a.locks.outer); // The documented custody step for the outer continuation lock.
    assert.equal(await a.prepare("r20"), 3);
    assert.equal(await fleetMain([...a.args("r20"), "--detach", "--print-approval"], a.p.deps), 3);
    const stale = a.p.output.at(-1).approvalSha256;
    assert.deepEqual(a.p.output.at(-1).subject.continuation.createFailures.map(({ dropletId, accountId: account }) => [dropletId, account]), [["123", accountId]]);
    const renamed = { ...a.owned(), name: "renamed-by-someone", tags: [] };
    if (change === "renamed posted droplet in the census") fs.writeFileSync(a.p.hosts, JSON.stringify([renamed]));
    else if (change === "witnessed with a failed publication and a stale approval") {
      // Review round 4, finding 2: the contradiction's state rename fails. Custody stays
      // with that collect; after the custody step the gone droplet does not revive the receipt.
      a.provider.droplets = [renamed];
      const createReappearedIo = { durable, rename() { throw Object.assign(new Error("synthetic EIO"), { code: "EIO" }); } };
      await assert.rejects(a.child({}, { createReappearedIo }), { controllerStage: "create-contradiction-unpublished" });
      const lock = path.join(a.stateRoot, "groups-r19", "operation.lock");
      assert.ok(fs.existsSync(lock)); assert.equal(JSON.parse(fs.readFileSync(a.statePath)).createErrored.reappeared, undefined);
      fs.unlinkSync(lock); // The custody step for that collect.
      a.provider.droplets = [];
      await assert.rejects(a.child(), /observed again/);
    } else {
      // The old attempt's collect sees ID 123 again and refuses; the droplet is gone again afterwards.
      a.provider.droplets = [renamed];
      await assert.rejects(a.child(), /observed again/);
      assert.equal(JSON.parse(fs.readFileSync(a.statePath)).createErrored.reappeared.dropletId, "123");
      a.provider.droplets = [];
      await assert.rejects(a.child(), /observed again/);
    }
    let approval = stale;
    if (change === "witnessed before approval") {
      // A fresh approval refuses to admit the contradicted attempt.
      const before = a.p.output.length;
      const printed = await fleetMain([...a.args("r20"), "--detach", "--print-approval"], a.p.deps).catch((error) => error);
      assert.ok(printed !== 3 && !a.p.output.slice(before).some((row) => row.approvalSha256), "no approval for a contradicted attempt");
    }
    const code = await fleetMain([...a.args("r20"), "--detach", "--approve-reviewed-merged-ready", approval], a.p.deps).catch((error) => error);
    assert.notEqual(code, 3);
    assert.deepEqual(a.posts(), [], "no POST from the successor");
    const retry = path.join(a.p.h.base, `${a.group}--r20`, a.group, "groups-r20", "state.json");
    if (fs.existsSync(retry)) assert.equal(JSON.parse(fs.readFileSync(retry)).createIntentAt, undefined, "no create intent");
    assert.equal(a.provider.deletes, 0);
  });
}

// Review round 3, findings 2 and 3, on an actual --offline-handoff child. The previous
// controller refused the errored-but-present allocation before binding, and refused the
// bound never-started child at the regular offline gate with no other admitted route.
for (const action of ["completed", "errored"]) {
  test(`an offline-handoff child whose late ${action} create left its exact droplet binds it, then retires only by the approved pinned unused proof`, { timeout: 60000 }, async (t) => {
    const a = await lateCreateAttempt(t, { offline: true });
    const reserved = JSON.parse(fs.readFileSync(a.statePath));
    assert.equal(reserved.fleet.single.offlineHandoff, true); assert.equal(reserved.control.monitor, undefined);
    a.provider.action = action; a.provider.droplets = [a.owned()];
    assert.equal(await a.child(), 3);
    const bound = JSON.parse(fs.readFileSync(a.statePath));
    assert.equal(bound.status, "preparing"); assert.equal(bound.id, "123"); assert.deepEqual(bound.control.ledger, []);
    assert.ok(!a.provider.reads.includes("ssh") && !a.provider.reads.includes("delete"));
    // Regular collection keeps the offline handoff gate and names the approved route, also
    // through the CLI formatter, which prints only allowlisted stages (review round 4, finding 4).
    await assert.rejects(a.child(), (error) => {
      assert.match(error.message, /offline handoff never started: .*--unused-bootstrap-known-hosts/);
      assert.equal(error.controllerStage, "offline-never-started");
      assert.match(publicError(error), /--collect --unused-bootstrap-known-hosts/); return true;
    });
    const key = path.join(a.p.h.temp, "operator-verified-host-key"), keyBytes = "synthetic operator-verified host key\n";
    fs.writeFileSync(key, keyBytes);
    const gitRun = (binary, argv, timeout = 60000, allowFail) => {
      assert.equal(binary, "git");
      return argv[0] === "show" ? { status: 0, stdout: fs.readFileSync(path.resolve(argv[1].slice(41)), "utf8").replaceAll("\r\n", "\n") }
        : a.p.h.run(binary, argv, timeout, allowFail);
    };
    const plan = await productionPlan({ round: "r19", stateDir: a.stateRoot, collect: true, unusedBootstrapKnownHosts: key }, { repo: a.p.deps.repo, run: gitRun });
    assert.deepEqual(plan.missing, []);
    assert.deepEqual(plan.subject.recovery, { measuredCommit: commit, hostId: "123", ip: "192.0.2.10", knownHostsSha256: digest(keyBytes),
      policy: "offline-never-started-posted-create-unused-only-no-qualification" });
    const pinned = () => a.child({ unusedBootstrapKnownHosts: key }, { unusedBootstrapApproval: { reservationSha256: plan.subject.reservationSha256,
      knownHostsSha256: plan.subject.recovery.knownHostsSha256 } });
    // The launch's retained batch and outer continuation locks are custody too.
    await assert.rejects(pinned(), /original launch custody remains/);
    fs.unlinkSync(a.locks.batch);
    await assert.rejects(pinned(), /continuation custody remains/);
    fs.unlinkSync(a.locks.outer);
    assert.equal(a.provider.deletes, 0);
    assert.equal(await pinned(), 1);
    const retired = JSON.parse(fs.readFileSync(a.statePath));
    assert.equal(retired.status, "retired"); assert.equal(retired.retirement.kind, "unused"); assert.ok(retired.destroyedAt);
    assert.deepEqual(retired.control.ledger, []); assert.equal(a.provider.deletes, 1);
    assert.equal(a.provider.reads.filter((read) => read === "ssh").length, 1, "one fresh pinned unused proof");
    assert.deepEqual(a.posts(), []);
  });
}

test("the offline never-started route needs the exact bound posted create and an empty ledger", { timeout: 60000 }, async (t) => {
  const a = await lateCreateAttempt(t, { offline: true });
  a.provider.action = "completed"; a.provider.droplets = [a.owned()];
  assert.equal(await a.child(), 3);
  const original = fs.readFileSync(a.statePath, "utf8"), bound = JSON.parse(original);
  assert.ok(offlineNeverStarted(bound));
  const ledgerRow = { request: controlRequest(bound, "ssh", ["true"], 30000, "bootstrap", []), localTerminal: false };
  for (const change of [(s) => { delete s.createPending; }, (s) => { s.control.ledger.push(ledgerRow); },
    (s) => { s.launchHostKeySha256 = "a".repeat(64); }, (s) => { delete s.fleet.single.offlineHandoff; s.control.monitor = { schema: "benchmark-supervised-control/v1", id: "c".repeat(32), phase: "pending" }; }]) {
    const s = JSON.parse(original); change(s);
    assert.equal(offlineNeverStarted(s), false);
  }
});
test("remaining approval moves from sfo2 to lon1 through captured workers and dispatches once", { timeout: 120000 }, async (t) => {
  const p = fixture(t, "overlap");
  assert.equal(await fleetMain(await p.prepare(), p.deps), 3);
  const state = p.saved(), group = groupNames[0], campaign = `r21-${state.token}`;
  const local = path.join(p.h.base, group, "groups-r21"), evidence = path.join(local, "evidence-Synthetic");
  const folder = path.join(evidence, "campaign"), report = syntheticInspection("verified");
  const terminal = JSON.parse(fs.readFileSync(path.join(local, "monitor-terminal.json")));
  assert.equal(terminal.campaign, campaign); assert.equal(terminal.id, state.control.monitor.id);
  report.supervisedTerminal = { registrationSha256: state.control.monitor.registrationSha256, sealSha256: terminal.sealSha256 };
  Object.assign(report, { schema: "benchmark-isolated-group-campaign-inspection/v1", campaign,
    selection: state.selection, groups: report.groups.filter((row) => row.group === group), loadLayout: savedLoadLayout(state) });
  fs.mkdirSync(path.join(folder, campaign), { recursive: true });
  fs.writeFileSync(path.join(folder, ".host-attempt.json"), JSON.stringify({ id: campaign, commit, campaignSha256: report.campaignSha256 }));
  report.reservationSha256 = fileHash(path.join(folder, ".host-attempt.json"));
  fs.writeFileSync(path.join(folder, campaign, "plan.json"), JSON.stringify({ round: "r21", commit,
    campaignSha256: report.campaignSha256, sourceSha256: report.sourceSha256 }));
  fs.writeFileSync(path.join(evidence, "exit-code"), "0\n"); fs.writeFileSync(path.join(evidence, "host.txt"), "SYNTHETIC not measured\n");
  fs.writeFileSync(path.join(local, "results.tgz"), archive([{ name: "campaign/" }]));
  const at = new Date().toISOString();
  Object.assign(state, { status: "collected", collectedAt: at, deletionIntentAt: at, destroyedAt: at,
    evidence: "evidence-Synthetic", extractionAttempts: ["evidence-Synthetic"], evidenceSha256: treeHash(evidence),
    archiveSha256: fileHash(path.join(local, "results.tgz")), evidenceOutcome: "validated", exitCode: 0,
    validation: { status: "verified", campaign, collectionIntegrity: "manifest-verified" } });
  fs.writeFileSync(path.join(local, "state.json"), JSON.stringify(state));
  fs.writeFileSync(p.hosts, "[]"); // The synthetic provider no longer has the catalog host.
  // Only this code-only stand-in substitutes the native replay result. Child
  // admission still uses actual captured production/controller/provider workers.
  // The synthetic archive cannot establish native readiness or paid authority.
  p.deps.verify = async (fleet, group, { interrupted }) => ({
    ...await verifyCollectedGroup(fleet, group, { inspect: async () => report, interrupted }), evidenceMode: "native-replay" });
  const args = ["r21", "--fleet-root", p.h.base, "--admit-remaining"];
  const remainingCatalog = (regions) => {
    const catalog = syntheticPlacement(regions);
    catalog.sizes.pop();
    catalog.regions[0].sizes = catalog.regions[0].sizes.filter((size) => size !== "c-16");
    return syntheticCatalogProvider(catalog);
  };
  p.deps.catalogProvider = remainingCatalog(["lon1", "blr1"]);
  assert.equal(await fleetMain([...args, "--print-approval"], p.deps), 3);
  const preview = p.output.at(-1), approval = preview.approvalSha256;
  assert.equal(preview.subject.jobs[0].outcome, "verified");
  assert.equal(preview.subject.remainingRegion, "lon1");
  for (const job of preview.subject.jobs.slice(1)) assert.equal(job.subject.options.group, job.group);
  const approved = [...args, "--approve-reviewed-merged-ready", approval];
  p.deps.catalogProvider = remainingCatalog(["blr1"]);
  await assert.rejects(fleetMain(approved, p.deps), /fleet-exact-approval-required/);
  assert.equal(fs.existsSync(path.join(p.h.base, "remaining-intent.json")), false);
  assert.equal(p.workers.length, 1);
  assert.equal(p.events().filter((row) => row.method === "POST").length, 1);
  p.deps.catalogProvider = remainingCatalog(["lon1"]);
  assert.equal(await fleetMain(approved, p.deps), 3, JSON.stringify(p.output.at(-1)));
  assert.equal(p.workers.length, groupNames.length);
  assert.ok(p.output.at(-1).groups.slice(1).every((row) => row.outcome === "pending"));
  const events = p.events(), posts = events.filter((row) => row.method === "POST");
  assert.deepEqual(posts.map((row) => row.group), groupNames);
  assert.deepEqual(posts.map(({ body }) => [body.size, body.region]),
    [["c-16", "sfo2"], ...groupNames.slice(1).map(() => ["c-8", "lon1"])]);
  const ids = new Set(), ips = new Set();
  for (const group of groupNames) {
    const saved = p.saved(group); ids.add(saved.id); ips.add(saved.ip);
    assert.equal(saved.group, group); assert.equal(saved.status, group === groupNames[0] ? "collected" : "running");
    assert.equal(saved.host.region, group === groupNames[0] ? "sfo2" : "lon1");
    const job = events.find((row) => row.group === group && row.boundary === "upload" && row.to === "/bench/job.sh");
    assert.equal(job.content.includes("--placement 'dedicated-lon1'"), group !== groupNames[0]);
    const start = events.findIndex((row) => row.group === group && row.boundary === "provider-child-start");
    const exit = events.findIndex((row) => row.group === group && row.boundary === "provider-child-exit");
    assert.ok(start >= 0 && exit > start);
    if (group === groupNames[1]) {
      const peer = events.findIndex((row) => row.group === groupNames[2] && row.boundary === "monitor-registered");
      const terminal = events.findIndex((row) => row.group === group && row.boundary === "monitor-terminal");
      assert.ok(start < peer && peer < terminal && terminal < exit, "peer registered while this monitor and provider worker were live");
    }
  }
  assert.equal(ids.size, groupNames.length); assert.equal(ips.size, groupNames.length);
  assert.ok(!events.some((row) => row.method === "DELETE"));
  await assert.rejects(fleetMain(approved, p.deps), /remaining-already-attempted/);
  assert.equal(p.events().filter((row) => row.method === "POST").length, groupNames.length);
  assert.equal(fs.existsSync(path.join(p.h.base, ".fleet-operation.lock")), false);
});

test("completed POST host A cannot provision otherwise owned host B or admit the next group", { timeout: 30000 }, async (t) => {
  const p = fixture(t, "host-id-mismatch");
  assert.equal(await fleetMain(await p.prepare(), p.deps), 2);
  assert.equal(p.workers.length, 1);
  const events = p.events(), saved = p.saved();
  assert.equal(saved.id, "201", "fresh owned identity retained for recovery");
  assert.equal(saved.status, "preparing");
  assert.ok(!events.some((row) => ["ssh", "sftp", "monitor", "upload"].includes(row.boundary)));
  assert.equal(events.filter((row) => row.method === "POST").length, 1);
  assert.deepEqual(events.filter((row) => row.path?.startsWith("/v2/actions/")).map((row) => [row.method, row.path]), [["GET", "/v2/actions/1101"]]);
  assert.ok(!events.some((row) => row.method === "DELETE"));
  assert.ok(p.output.at(-1).groups.slice(1).every((row) => row.outcome === "not-admitted"));
});

test("late completed create preserves uncertainty and locks without provisioning or later admission", { timeout: 30000 }, async (t) => {
  const p = fixture(t, "late-create");
  assert.equal(await fleetMain(await p.prepare(), p.deps), 2);
  assert.equal(p.workers.length, 1);
  const events = p.events(), saved = p.saved();
  assert.equal(saved.status, "creating"); assert.equal(saved.id, undefined);
  assert.ok(!events.some((row) => ["ssh", "sftp", "monitor", "upload"].includes(row.boundary)));
  assert.equal(events.filter((row) => row.method === "POST").length, 1);
  assert.equal(events.filter((row) => row.path?.startsWith("/v2/actions/")).length, 1);
  assert.ok(!events.some((row) => row.method === "DELETE"));
  const first = p.output.at(-1).groups[0];
  assert.equal(first.uncertain, true);
  assert.ok(p.output.at(-1).groups.slice(1).every((row) => row.outcome === "not-admitted"));
  assert.ok(fs.existsSync(path.join(p.h.base, ".fleet-operation.lock")));
  assert.ok(fs.existsSync(path.join(p.h.base, groupNames[0], ".groups-launch.lock")));
  assert.ok(fs.existsSync(path.join(p.h.base, groupNames[0], "groups-r21/operation.lock")));
});

test("captured production rejects Git advertisement before reservation or provider access", { timeout: 15000 }, async (t) => {
  const p = fixture(t, "advertisement");
  assert.equal(await fleetMain(await p.prepare(), p.deps), 2);
  assert.equal(p.workers.length, 1);
  assert.equal(p.events().filter((row) => row.boundary === "provider" || row.boundary === "synthetic-credential").length, 0);
  assert.ok(p.events().some((row) => row.boundary === "git" && row.argv[0] === "ls-remote"));
  for (const group of groupNames) assert.equal(fs.existsSync(path.join(p.h.base, group)), false);
  assert.equal(p.output.at(-1).groups[0].outcome, "error");
  assert.equal(p.output.at(-1).groups[0].controllerStage, "remote-main-advertisement");
  assert.ok(p.output.at(-1).groups.slice(1).every((row) => row.outcome === "not-admitted"));
  assert.equal(fs.existsSync(path.join(p.h.base, ".fleet-operation.lock")), false);
});

function realCatalog(p, mode) {
  let child;
  p.deps.catalogProvider = (deps) => providerTransport({ ...deps, launch(_binary, _args, options) {
    child = fork(new URL("./fleet-provider-test-worker.mjs", import.meta.url),
      [mode, p.trace, p.hosts, p.h.base, "parent", userId, "r21"],
      { ...options, execArgv: [], env: { ...options.env, NODE_OPTIONS: "--max-old-space-size=64 --max-semi-space-size=4" } });
    return child;
  } });
  return () => child.exitCode;
}

const refusedCatalog = { code: "catalog-response" };
const deniedCatalog = { code: "catalog-http", httpStatus: 403 };
const catalogFailure = (diagnostic) => (error) => {
  assert.equal(!!error.controlTreeUncertain, diagnostic === null);
  if (diagnostic) assert.deepEqual(error.providerDiagnostic, diagnostic);
  return true;
};

test("independent approved placement disconnect releases both locks before launch intent", { timeout: 20000 }, async (t) => {
  const p = fixture(t), group = "json-api", peer = "fullstack-browser";
  const root = path.join(p.h.base, group), outer = path.join(p.h.base, continuationLock);
  const args = (group) => ["r21", "--continuation-root", p.h.base, "--group", group];
  fs.writeFileSync(path.join(p.h.base, "index.json"), "[]");
  p.deps.plan = (options, deps) => productionPlan(options, { ...deps, roleCheck: () => [] });
  const approve = async (group) => {
    assert.equal(await fleetMain([...args(group), "--prepare", "--commit", commit,
      "--ssh-key", "42", "--account-id", accountId, "--context", context], p.deps), 3);
    const detach = [...args(group), "--detach"];
    assert.equal(await fleetMain([...detach, "--print-approval"], p.deps), 3);
    return [...detach, "--approve-reviewed-merged-ready", p.output.at(-1).approvalSha256];
  };
  const approved = await approve(group), approvedPeer = await approve(peer);
  const { catalogProvider } = p.deps, errors = [], exitCode = realCatalog(p, "catalog-disconnect");
  const manifest = path.join(root, "fleet-r21.json"), before = fs.readFileSync(manifest);
  assert.equal(await fleetCli(approved, { ...p.deps, writeError: (message) => errors.push(message) }), 2);
  assert.deepEqual(errors, ["fleet-placement-preflight-failed: catalog-read; transport-close-failed; custody-uncertain"]);
  assert.equal(exitCode(), 2);
  assert.deepEqual(p.events().filter(({ boundary }) => boundary === "provider").map(({ method, path }) => [method, path]),
    [["GET", "/v2/account"], ["GET", "/v2/sizes?page=1&per_page=200"]]);
  assert.deepEqual(p.workers, [], "no child capable of mutating the provider started");
  assert.equal(fs.existsSync(path.join(root, "launch-intent.json")), false);
  assert.deepEqual(fs.readFileSync(manifest), before);
  assert.deepEqual({ attemptFiles: fs.readdirSync(root).sort(), continuationLocked: fs.existsSync(outer) },
    { attemptFiles: ["fleet-r21.json"], continuationLocked: false }, "only the original reservation remains");

  const started = [];
  assert.equal(await fleetMain(approvedPeer, { ...p.deps, catalogProvider, main: async (argv) => {
    started.push(parseProductionArgs(argv).options.group);
    return 2; // Stop at admitted child dispatch; no synthetic mutation needed.
  } }), 2);
  assert.deepEqual(started, [peer]);
  assert.ok(fs.existsSync(path.join(p.h.base, peer, "launch-intent.json")));
  assert.ok(p.events().every(({ method }) => method === undefined || method === "GET"));
});

test("prepare CLI distinguishes provider startup, catalog validation and disconnect during the catalog read", { timeout: 15000 }, async (t) => {
  for (const [mode, diagnostic] of [
    ["startup-refusal", "first-account-read-or-worker-start; transport-close-failed; custody-uncertain"],
    ["catalog-shape", "catalog-validation; catalog-response"],
    ["catalog-disconnect", "catalog-read; transport-close-failed; custody-uncertain"],
  ]) await t.test(mode, async (t) => {
    const p = fixture(t), exitCode = realCatalog(p, mode), errors = [];
    const disconnected = mode !== "catalog-shape";
    assert.equal(await fleetCli(p.prepareArgs, { ...p.deps, writeError: (line) => errors.push(line) }), 2);
    assert.deepEqual(errors, [`fleet-placement-preflight-failed: ${diagnostic}`]);
    assert.equal(exitCode(), disconnected ? 2 : 0);
    assert.deepEqual(fs.readdirSync(p.h.base), disconnected ? [".fleet-operation.lock"] : []);
    assert.deepEqual(p.events().filter((row) => row.boundary === "provider").map((row) => [row.method, row.path]),
      mode === "startup-refusal" ? [] : [["GET", "/v2/account"], ["GET", "/v2/sizes?page=1&per_page=200"]]);
    if (mode === "startup-refusal") {
      assert.ok(p.events().some((row) => row.boundary === "before-provider-boot"));
      assert.ok(!p.events().some((row) => row.boundary === "synthetic-credential"));
    }
    assert.equal(p.workers.length, 0);
  });
});

test("prepare can retry a settled invalid listing, but retains the lock on disconnect", { timeout: 15000 }, async (t) => {
  for (const [mode, diagnostic] of [["catalog-shape", refusedCatalog], ["catalog-disconnect", null]]) await t.test(mode, async (t) => {
    const p = fixture(t), exitCode = realCatalog(p, mode);
    await assert.rejects(fleetMain(p.prepareArgs, p.deps), catalogFailure(diagnostic));
    assert.equal(exitCode(), diagnostic ? 0 : 2);
    assert.deepEqual(fs.readdirSync(p.h.base), diagnostic ? [] : [".fleet-operation.lock"]);
    assert.equal(p.workers.length, 0);
    assert.ok(p.events().filter((row) => row.boundary === "provider").every((row) => row.method === "GET"));
    if (diagnostic) {
      const retryExitCode = realCatalog(p, "success");
      assert.equal(await fleetMain(p.prepareArgs, p.deps), 3);
      assert.equal(retryExitCode(), 0);
      assert.equal(readFleet(p.h.base, "r21").manifest.host.region, "sfo3");
      assert.equal(fs.existsSync(path.join(p.h.base, ".fleet-operation.lock")), false);
    }
  });
});

test("settled catalog refusals retry before fleet intent; disconnect retains the lock", { timeout: 20000 }, async (t) => {
  for (const [mode, diagnostic] of [["catalog-denial", deniedCatalog], ["catalog-count", refusedCatalog],
    ["catalog-pagination", refusedCatalog], ["catalog-disconnect", null]]) await t.test(mode, async (t) => {
    const p = fixture(t);
    p.deps.catalogProvider = syntheticCatalogProvider(syntheticPlacement(["sfo2"]));
    const approved = await p.prepare(), exitCode = realCatalog(p, mode);
    await assert.rejects(fleetMain(approved, p.deps), catalogFailure(diagnostic));
    assert.equal(exitCode(), diagnostic ? 0 : 2);
    assert.equal(p.workers.length, 0);
    assert.deepEqual(p.events().filter((row) => row.boundary === "provider").map((row) => [row.method, row.path]),
      [["GET", "/v2/account"], ["GET", "/v2/sizes?page=1&per_page=200"],
        ...(mode === "catalog-pagination" ? [["GET", "/v2/sizes?page=2&per_page=200"]] : [])]);
    assert.equal(fs.existsSync(path.join(p.h.base, "launch-intent.json")), false);
    assert.equal(fs.existsSync(path.join(p.h.base, ".fleet-operation.lock")), diagnostic === null);
    if (diagnostic?.code === "catalog-response") {
      const retryExitCode = realCatalog(p, "success");
      assert.equal(await fleetMain(approved, p.deps), 3);
      assert.equal(retryExitCode(), 0);
      assert.equal(p.events().filter((row) => row.boundary === "provider" && row.method === "POST").length, 1);
      assert.equal(fs.existsSync(path.join(p.h.base, ".fleet-operation.lock")), false);
    }
  });
});

test("settled child catalog refusals release locks without a create; disconnect preserves custody", { timeout: 20000 }, async (t) => {
  for (const [mode, diagnostic] of [["catalog-denial", deniedCatalog], ["catalog-shape", refusedCatalog], ["catalog-disconnect", null]]) await t.test(mode, async (t) => {
    const p = fixture(t, mode), uncertain = diagnostic === null;
    assert.equal(await fleetMain(await p.prepare(), p.deps), 2);
    assert.equal(p.workers.length, 1);
    const state = p.saved(), [row] = p.output.at(-1).groups;
    assert.equal(state.status, "reserved"); assert.equal(state.createIntentAt, undefined);
    assert.equal(row.uncertain, uncertain);
    assert.equal(row.controllerStage, uncertain ? "provider-settlement" : "controller-launch");
    if (diagnostic) assert.deepEqual(row.providerDiagnostic, diagnostic);
    assert.ok(p.events().some((row) => row.path === "/v2/sizes?page=1&per_page=200"));
    assert.ok(p.events().filter((row) => row.boundary === "provider").every((row) => row.method === "GET"));
    for (const lock of [".fleet-operation.lock", "catalog-page/.groups-launch.lock", "catalog-page/groups-r21/operation.lock"])
      assert.equal(fs.existsSync(path.join(p.h.base, lock)), uncertain, lock);
  });
});

test("real provider refusal and withheld close retain locks and stop later admissions", { timeout: 30000 }, async (t) => {
  for (const mode of ["provider-failure", "withhold-close"]) {
    const p = fixture(t, mode);
    assert.equal(await fleetMain(await p.prepare(), p.deps), 2);
    assert.equal(p.workers.length, 1); assert.equal(p.saved().status, mode === "provider-failure" ? "reserved" : "running");
    const requests = p.events().filter((row) => row.boundary === "provider");
    if (mode === "provider-failure") assert.deepEqual(requests.map((row) => [row.method, row.path]), [["GET", "/v2/account"]]);
    else { assert.equal(requests.filter((row) => row.method === "POST").length, 1); assert.ok(p.events().some((row) => row.boundary === "withheld-close")); }
    const rows = p.output.at(-1).groups;
    assert.equal(rows[0].outcome, "error"); assert.equal(rows[0].uncertain, true);
    assert.equal(rows[0].controllerStage, "provider-settlement");
    if (mode === "provider-failure") assert.deepEqual(rows[0].providerDiagnostic, { code: "account-http", httpStatus: 403 });
    else assert.equal(p.events().find((row) => row.boundary === "provider-child-exit").signal, "SIGKILL");
    assert.equal(requests.filter((row) => row.method === "DELETE").length, 0);
    assert.ok(rows.slice(1).every((row) => row.outcome === "not-admitted" && row.reason === "prior-admission-failed"));
    for (const group of groupNames.slice(1)) assert.equal(fs.existsSync(path.join(p.h.base, group)), false);
    for (const lock of [path.join(p.h.base, ".fleet-operation.lock"), path.join(p.h.base, groupNames[0], ".groups-launch.lock"),
      path.join(p.h.base, groupNames[0], "groups-r21/operation.lock")]) assert.equal(fs.existsSync(lock), true, lock);
  }
});

test("source-mismatched common bootstrap marker preserves first running host and stops admission", { timeout: 15000 }, async (t) => {
  const p = fixture(t, "marker");
  assert.equal(await fleetMain(await p.prepare(), p.deps), 2);
  assert.equal(p.workers.length, 1); assert.equal(p.saved().status, "running");
  assert.equal(p.saved().bootstrapReady, undefined);
  assert.equal(p.output.at(-1).groups[0].controllerStage, "controller-launch");
  assert.equal(p.events().filter((row) => row.method === "POST").length, 1);
  assert.ok(p.output.at(-1).groups.slice(1).every((row) => row.outcome === "not-admitted"));
});

test("refused authenticated peer capture preserves the host without uploading or starting a unit", { timeout: 15000 }, async (t) => {
  const p = fixture(t, "owner-capture-fail");
  assert.equal(await fleetMain(await p.prepare(), p.deps), 2);
  const saved = p.saved(), events = p.events(), request = saved.control.ledger.at(-1).request;
  assert.equal(saved.status, "preparing");
  assert.equal(saved.bootstrapReady, undefined);
  assert.equal(p.workers.length, 1);
  assert.equal(events.filter((row) => row.method === "POST").length, 1);
  assert.ok(!events.some((row) => row.method === "DELETE" || ["monitor", "upload"].includes(row.boundary)
    || row.boundary === "ssh" && row.options.input.includes(`systemctl start ${saved.unit}`)));
  const [capture] = events.filter((row) => row.boundary === "ssh" && row.options.input.includes(captureSshOwner));
  assert.equal(request.invocation.requestSha256, digest(capture.options.input));
  assert.ok(p.output.at(-1).groups.slice(1).every((row) => row.outcome === "not-admitted"));
});

// Review round 4, finding 5 (benchmark lane). Only the selected group's earlier
// provider-errored attempts were fenced: another group's launch sent a POST with
// json-api's posted droplet 123 still in the census, renamed and untagged.
for (const listed of [true, false]) {
  test(`another group's launch ${listed ? "sends no create while" : "proceeds when"} an earlier provider-errored attempt's posted ID is ${listed ? "listed, renamed and untagged" : "absent"}`, { timeout: 60000 }, async (t) => {
    const a = await lateCreateAttempt(t);
    assert.equal(await a.child(), 1, "the errored action and absence settle the attempt");
    fs.unlinkSync(a.locks.outer); // The documented custody step for the outer continuation lock.
    const other = groupNames.find((group) => group !== a.group);
    const args = (round) => [round, "--continuation-root", a.p.h.base, "--group", other];
    assert.equal(await fleetMain([...args("r20"), "--prepare", "--commit", commit, "--ssh-key", "42", "--account-id", accountId, "--context", context], a.p.deps), 3);
    assert.equal(await fleetMain([...args("r20"), "--detach", "--print-approval"], a.p.deps), 3);
    const approval = a.p.output.at(-1).approvalSha256;
    // Each earlier posted create is snapshotted for the final pre-POST recheck (review round 6, finding 3).
    assert.deepEqual(a.p.output.at(-1).subject.continuation.postedCreates, [{ root: a.slot, round: "r19", group: a.group,
      manifestSha256: fileHash(path.join(a.slot, "fleet-r19.json")), stateSha256: fileHash(a.statePath), outcome: "available", contradicted: false,
      accountId, dropletId: "123" }]);
    if (listed) fs.writeFileSync(a.p.hosts, JSON.stringify([{ ...a.owned(), name: "renamed-by-someone", tags: [] }]));
    const code = await fleetMain([...args("r20"), "--detach", "--approve-reviewed-merged-ready", approval], a.p.deps).catch((error) => error);
    if (listed) {
      assert.notEqual(code, 3);
      assert.deepEqual(a.posts(), [], "no POST from the other group");
      const state = path.join(a.p.h.base, other, other, "groups-r20", "state.json");
      if (fs.existsSync(state)) assert.equal(JSON.parse(fs.readFileSync(state)).createIntentAt, undefined, "no create intent");
    } else assert.equal(a.posts().length, 1, "the other group creates its own host");
    assert.equal(a.provider.deletes, 0);
  });
}

// Review round 6, finding 3. Only the selected group's earlier attempts were rechecked at the
// final gate: a contradiction of json-api's settled attempt recorded after the other group's
// census (here during the account read that opens its create) still let it record create intent and POST.
// Review round 7, finding 1: a create-recheck or launch lock taken in that attempt at the same
// point also still let it POST; the gate saw only its operation lock.
const postedRefusal = /an earlier provider-errored create on this account changed, took custody or was contradicted before this create/;
for (const late of ["provider-create-reappeared", "create-recheck.lock", ".groups-launch.lock", null]) {
  test(`another group's create ${late ? `is refused when ${late} is written in` : "proceeds beside"} an earlier provider-errored attempt after its census`, { timeout: 60000 }, async (t) => {
    const a = await lateCreateAttempt(t);
    assert.equal(await a.child(), 1, "the errored action and absence settle the attempt");
    fs.unlinkSync(a.locks.outer); // The documented custody step for the outer continuation lock.
    const other = groupNames.find((group) => group !== a.group);
    const args = (round) => [round, "--continuation-root", a.p.h.base, "--group", other];
    assert.equal(await fleetMain([...args("r20"), "--prepare", "--commit", commit, "--ssh-key", "42", "--account-id", accountId, "--context", context], a.p.deps), 3);
    assert.equal(await fleetMain([...args("r20"), "--detach", "--print-approval"], a.p.deps), 3);
    const approval = a.p.output.at(-1).approvalSha256;
    const marker = late && path.join(late === ".groups-launch.lock" ? a.stateRoot : a.local, late);
    if (late) fs.writeFileSync(a.p.hosts + ".late-lock", marker);
    const code = await fleetMain([...args("r20"), "--detach", "--approve-reviewed-merged-ready", approval], a.p.deps).catch((error) => error);
    if (late) {
      assert.ok(fs.existsSync(marker), "the marker was written during the create's account read");
      assert.notEqual(code, 3);
      assert.deepEqual(a.posts(), [], "no POST from the other group");
      const state = path.join(a.p.h.base, other, other, "groups-r20", "state.json");
      if (fs.existsSync(state)) assert.equal(JSON.parse(fs.readFileSync(state)).createIntentAt, undefined, "no create intent");
      // Refused by the cross-group final gate, not by an unrelated failure.
      assert.deepEqual(a.p.output.at(-1).groups.map(({ group, outcome, controllerStage }) => [group, outcome, controllerStage]),
        [[other, "error", "controller-launch"]]);
      const refusals = a.p.refusals();
      assert.equal(refusals.length, 1, JSON.stringify(refusals));
      assert.match(refusals[0][0], postedRefusal);
      if (late !== "provider-create-reappeared") assert.match(refusals[0][1], /provider-errored create still holds custody/);
    } else {
      assert.equal(a.posts().length, 1, "the other group creates its own host");
      // What happens after the POST is outside this test; the cross-group gate did not refuse.
      assert.ok(!a.p.refusals().flat().some((message) => postedRefusal.test(message)), JSON.stringify(a.p.refusals()));
    }
    assert.equal(a.provider.deletes, 0);
  });
}

// Review round 6, finding 4. A contradicted attempt retired by the pinned route lost its
// createErrored record, and with it its place in the posted-ID census fence.
async function retiredContradictedAttempt(t) {
  const a = await lateCreateAttempt(t, { offline: true });
  assert.equal(await a.child(), 1, "the errored action and absence settle the attempt");
  a.provider.droplets = [a.owned()];
  assert.equal(await a.child(), 3, "the reappeared posted droplet is bound as contradicted");
  assert.ok(JSON.parse(fs.readFileSync(a.statePath)).createContradicted);
  const key = path.join(a.p.h.temp, "operator-verified-host-key"), keyBytes = "synthetic operator-verified host key\n";
  fs.writeFileSync(key, keyBytes);
  const gitRun = (binary, argv, timeout = 60000, allowFail) => {
    assert.equal(binary, "git");
    return argv[0] === "show" ? { status: 0, stdout: fs.readFileSync(path.resolve(argv[1].slice(41)), "utf8").replaceAll("\r\n", "\n") }
      : a.p.h.run(binary, argv, timeout, allowFail);
  };
  const plan = await productionPlan({ round: "r19", stateDir: a.stateRoot, collect: true, unusedBootstrapKnownHosts: key }, { repo: a.p.deps.repo, run: gitRun });
  assert.equal(plan.subject.recovery.policy, "contradicted-create-posted-droplet-unused-only-no-qualification");
  fs.unlinkSync(a.locks.batch); fs.unlinkSync(a.locks.outer); // The custody steps for the launch's retained locks.
  assert.equal(await a.child({ unusedBootstrapKnownHosts: key }, { unusedBootstrapApproval: { reservationSha256: plan.subject.reservationSha256,
    knownHostsSha256: plan.subject.recovery.knownHostsSha256 } }), 1);
  const retired = JSON.parse(fs.readFileSync(a.statePath));
  assert.ok(retired.destroyedAt && retired.createContradicted && !retired.createErrored); assert.equal(a.provider.deletes, 1);
  return a;
}
for (const listed of [true, false]) {
  test(`another group's launch ${listed ? "still fences" : "proceeds beside"} a retired contradicted attempt's posted ID ${listed ? "listed, renamed and untagged" : "that is absent"}`, { timeout: 90000 }, async (t) => {
    const a = await retiredContradictedAttempt(t);
    const other = groupNames.find((group) => group !== a.group);
    const args = (round) => [round, "--continuation-root", a.p.h.base, "--group", other];
    assert.equal(await fleetMain([...args("r20"), "--prepare", "--commit", commit, "--ssh-key", "42", "--account-id", accountId, "--context", context], a.p.deps), 3);
    assert.equal(await fleetMain([...args("r20"), "--detach", "--print-approval"], a.p.deps), 3);
    const approval = a.p.output.at(-1).approvalSha256;
    assert.deepEqual(a.p.output.at(-1).subject.continuation.postedCreates.map(({ accountId: account, dropletId, contradicted }) => [account, dropletId, contradicted]),
      [[accountId, "123", true]]);
    if (listed) fs.writeFileSync(a.p.hosts, JSON.stringify([{ ...a.owned(), name: "renamed-by-someone", tags: [] }]));
    const code = await fleetMain([...args("r20"), "--detach", "--approve-reviewed-merged-ready", approval], a.p.deps).catch((error) => error);
    if (listed) {
      assert.notEqual(code, 3);
      assert.deepEqual(a.posts(), [], "no POST from the other group");
      const state = path.join(a.p.h.base, other, other, "groups-r20", "state.json");
      if (fs.existsSync(state)) assert.equal(JSON.parse(fs.readFileSync(state)).createIntentAt, undefined, "no create intent");
    } else assert.equal(a.posts().length, 1, "the other group creates its own host");
    assert.equal(a.provider.deletes, 1);
  });
}

// Issue #2019. The final gate refuses a create beside an earlier posted attempt that holds a
// launch, operation or recheck lock, retired or not, but admission accepted a retired one: the
// operator approved a launch the gate was certain to refuse. Admission now applies the gate's
// custody check to every posted attempt, so the refusal comes before the approval prompt.
for (const lock of ["launch", "operation", "recheck", null]) {
  test(`another group's admission ${lock ? `refuses before approval while a retired posted attempt holds its ${lock} lock` : "admits a retired posted attempt that holds no lock"}`, { timeout: 90000 }, async (t) => {
    const a = await retiredContradictedAttempt(t);
    const other = groupNames.find((group) => group !== a.group), otherSlot = path.join(a.p.h.base, other);
    const args = (round) => [round, "--continuation-root", a.p.h.base, "--group", other];
    const prepare = (failures) => fleetMain([...args("r20"), "--prepare", "--commit", commit, "--ssh-key", "42", "--account-id", accountId,
      "--context", context], a.p.deps, failures);
    const preview = (failures) => fleetMain([...args("r20"), "--detach", "--print-approval"], a.p.deps, failures);
    const dead = spawnSync(process.execPath, ["-e", ""]).pid;
    const held = lock && { launch: a.locks.launch, operation: a.locks.operation, recheck: path.join(a.local, "create-recheck.lock") }[lock];
    const take = () => fs.writeFileSync(held, `${JSON.stringify({ pid: dead, round: "r19" })}\n`);
    const refused = async (action) => {
      const failures = new Map(), before = a.p.output.length;
      await assert.rejects(action(failures), (error) => /unresolved custody: an earlier provider-errored create still holds a lock/.test(error.message)
        && /provider-errored create still holds custody/.test(error.cause?.message)
        && failures.get(error) === "continuation-admission; posted-custody");
      assert.ok(!a.p.output.slice(before).some((row) => row?.approvalSha256), "no approval prompt");
      assert.ok(fs.existsSync(held), "the lock is left alone");
      assert.ok(!fs.existsSync(path.join(otherSlot, "launch-intent.json")), "no launch intent");
      assert.ok(!fs.existsSync(path.join(otherSlot, other, "groups-r20", "state.json")), "no create intent");
      assert.ok(!fs.existsSync(path.join(a.p.h.base, continuationLock)), "admission releases the continuation lock");
      assert.deepEqual(a.posts(), [], "no POST");
    };
    if (lock) {
      // Present at prepare: no reservation is made for the other group.
      take();
      await refused(prepare);
      assert.ok(!fs.existsSync(otherSlot), "no reservation");
      // Taken after prepare: the approval prompt itself refuses.
      fs.unlinkSync(held); // Only the test's own synthetic lock; the controller never clears it.
      assert.equal(await prepare(), 3);
      take();
      await refused(preview);
    } else {
      assert.equal(await prepare(), 3);
      assert.equal(await preview(), 3);
      const approval = a.p.output.at(-1).approvalSha256;
      assert.deepEqual(a.p.output.at(-1).subject.continuation.postedCreates.map(({ dropletId, contradicted }) => [dropletId, contradicted]), [["123", true]]);
      await fleetMain([...args("r20"), "--detach", "--approve-reviewed-merged-ready", approval], a.p.deps).catch((error) => error);
      assert.equal(a.posts().length, 1, "the other group creates its own host");
    }
    assert.equal(a.provider.deletes, 1);
  });
}
