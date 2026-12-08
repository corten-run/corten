import assert from "node:assert/strict";
import { execFileSync, fork, spawnSync } from "node:child_process";
import fs, { appendFileSync, existsSync, lstatSync, mkdirSync, readdirSync, readFileSync, renameSync, unlinkSync, utimesSync, writeFileSync } from "node:fs";
import { syncBuiltinESMExports } from "node:module";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { accountId, archive, commit, context, harness, metadata, syntheticCatalogProvider, syntheticInspection, syntheticPlacement, userId } from "./cloud-fixtures.mjs";
import { fleetPlan, reservation, selection, tags } from "./cloud-contract.mjs";
import { controlRequest, guardianSha256 } from "./cloud-control-runtime.mjs";
import { digest, extractArchive, treeHash } from "./cloud-local.mjs";
import { productionMain, productionPlan } from "./cloud-production.mjs";
import { providerTransport } from "./cloud-provider.mjs";
import { remoteFiles } from "./cloud-remote.mjs";
import { failedExitOneScope, unusedEvidence, unusedHostScript, verifyFailedExitOneCustody, verifyFailedNativeRetirement } from "./cloud-retirement.mjs";
import { shellTransport } from "./cloud-transport.mjs";
import { deploymentSha256 } from "./deployments.mjs";
import { fleetChildOptions, readFleet, readGroup, recheckContinuationPeers, recheckOrdinaryScopedRetirement, retainedDownloadBinding, retainedDownloadPeer, verifyFleet } from "./fleet-verify.mjs";
import { fleetMain } from "./fleet.mjs";
import { continuationAdmission, inspectContinuation } from "./group-continuation.mjs";
import { registration } from "./test-fixtures/control-stream-fixture.mjs";
import { streamLimits } from "./isolated/control-stream.mjs";
import { processRecordKey } from "./isolated/host-lifetime.mjs";

const round = "r37", campaign = "r37-0123456789abcdef";
const retiredPid = 2147483647;
const retainedOperation = JSON.stringify({ pid: retiredPid, at: "2026-11-21T00:00:00.000Z" });
const retainedLaunch = JSON.stringify({ pid: retiredPid, round });
const establishedKey = "synthetic established host key\n";
const browserR191Commit = "b89c0b7d9d480ff69c54859276441c42c110bf3b";
const canonical = (value) => JSON.stringify(value, (_, v) => v && typeof v === "object" && !Array.isArray(v)
  ? Object.fromEntries(Object.keys(v).sort().map((k) => [k, v[k]])) : v);

function fixture(t, group, flags = {}) {
  const json = group === "json-api", { preplan, handoff, exitOne, browserExitOne } = flags;
  const closed = json || handoff || exitOne, phase = closed ? "closed" : "invalid";
  const single = preplan || handoff || exitOne || flags.namedReplacement;
  const measured = flags.otherMeasuredCommit ?? (flags.r191ExitOne ? browserR191Commit
    : browserExitOne ? "c610af4f6090bad7ba3b38aa206f15ff0ef9bd57"
    : exitOne ? "7c13920f87b6baa6c7f967027d2eff9358201e4c" : commit);
  const measuredRound = flags.otherMeasuredRound ?? (flags.r191ExitOne ? "r191" : browserExitOne ? "r175" : exitOne ? "r78" : round);
  const campaignId = exitOne || browserExitOne ? `${measuredRound}-0123456789abcdef` : campaign;
  const fleetGroup = single ? join(flags.baseSlot || exitOne && !browserExitOne ? group : `${group}--${measuredRound}`, group) : flags.fleetLayout ? group : undefined;
  const h = harness(t, { ...flags, round: measuredRound, fleetGroup });
  if (fleetGroup) mkdirSync(h.base, { recursive: true });
  h.seed();
  const root = dirname(h.base);
  const region = json ? "blr1" : "sfo3";
  const child = fleetPlan({ round: measuredRound, commit: measured, token: "a".repeat(16), sshKey: "42", provider: { accountId, context },
    tokens: single ? { [group]: "1".repeat(16) } : Object.fromEntries(h.saved().selection.groups.map(({ group }, index) => [group, String(index).padStart(16, "0")])) },
  "2026-11-21T00:00:00.000Z", "sfo3", { stagedPlacement: !flags.fleetLayout || single,
    ...(single ? { single: { group, indexSha256: flags.indexSha256 ?? (exitOne || browserExitOne ? digest("[]") : "b".repeat(64)), checkout: h.repo } } : {}) });
  if (exitOne || browserExitOne) writeFileSync(join(dirname(root), "index.json"), "[]");
  if (browserExitOne) {
    const prior = join(dirname(root), group);
    mkdirSync(prior);
    const manifest = fleetPlan({ round: "r174", commit: "d".repeat(40), token: "e".repeat(16),
      sshKey: "42", provider: child.provider, tokens: { [group]: "3".repeat(16) } },
    "2026-11-20T00:00:00.000Z", "sfo3", { stagedPlacement: true, single: child.single });
    writeFileSync(join(prior, "fleet-r174.json"), JSON.stringify(manifest));
  }
  if (fleetGroup) writeFileSync(join(root, `fleet-${measuredRound}.json`), JSON.stringify(child));
  const token = child.jobs.find((j) => j.group === group).token;
  const saved = { ...h.saved(), ...reservation({ round: measuredRound, commit: measured, token, group, fleet: child,
    ...(!fleetGroup ? { remainingPlacement: { region, intentSha256: "a".repeat(64) } } : {}) }), provider: child.provider, status: "running",
    ...(!flags.legacyKey ? { launchHostKeySha256: digest(establishedKey) } : {}),
    ...(exitOne ? { bootstrapReady: { observedAt: "2026-11-21T00:00:00.000Z", sha256: digest("started") } } : {}) };
  const helperSha256 = flags.helperSha256 ?? guardianSha256;
  const binding = { round: measuredRound, commit: measured, token, helperSha256 };
  const reg = { ...structuredClone(registration), binding,
    host: { ...registration.host, hostname: flags.foreignHostname ? "different-host" : saved.name } };
  const boot = { schema: "benchmark-control-ledger/v1", helperSha256, ledger: [], sealed: ["bootstrap"] };
  saved.control = { ...boot, monitor: { schema: "benchmark-supervised-control/v1", phase, id: reg.id,
    registrationSha256: digest(JSON.stringify(reg)) } };
  const intent = controlRequest(saved, "ssh", [`root@${saved.ip}`, `systemctl start ${saved.unit}`], 60000, "bootstrap");
  saved.control.ledger.push({ request: { ...intent, helperSha256 }, localTerminal: true, code: 0 });
  const sealControl = controlRequest(saved, "ssh", [`root@${saved.ip}`, ":"], 60000, "bootstrap", [intent.invocation]);
  saved.control.ledger.push({ request: { ...sealControl, helperSha256 }, localTerminal: true, code: 0 });
  h.change((s) => Object.assign(s, saved));
  h.hosts([{ ...h.host(), name: saved.name, tags: [...tags, saved.tag], size_slug: saved.host.size, region: { slug: saved.host.region } }]);
  const put = (name, value) => writeFileSync(join(h.local, name), JSON.stringify(value));
  put("monitor-registration.json", reg);
  const closedAtMs = Date.now() - 2 * streamLimits.leaseMs - 1000;
  put("monitor-local-closed.json", { binding, id: reg.id, code: closed ? 0 : 255, signal: null, remoteDrained: false,
    closedAtMs, recoverAfterMs: closedAtMs + 2 * streamLimits.leaseMs });
  const seal = exitOne ? JSON.stringify({ schema: "benchmark-control-stream-seal/v1", registration: reg,
    lease: { id: reg.id, host: reg.host, expiresMonoNs: "4000000" }, sealedMonoNs: "2000000",
    observations: [{ sequence: 1, monoNs: "1500000", registrationSha256: digest(JSON.stringify(reg)) }] }) : "synthetic seal";
  const terminal = { id: reg.id, nativeTerminal: true, campaign: campaignId, sealSha256: digest(seal) };
  put(closed ? "monitor-terminal.json" : "monitor-invalid.json", { binding, id: reg.id, ...(closed
    ? { ...terminal, localClosed: true, remoteDrained: false }
    : { publicationRevoked: true, remoteTerminal: false }) });
  if (closed) writeFileSync(join(h.local, "monitor-journal.jsonl"),
    [[1, "registered", reg], [2, "terminal", terminal]].map(([sequence, kind, payload]) =>
      JSON.stringify({ schema: "benchmark-control-frame/v1", id: reg.id, sequence, kind, payload }) + "\n").join(""));
  if (!closed) {
    writeFileSync(join(h.local, "operation.lock"), retainedOperation);
    writeFileSync(join(h.base, ".groups-launch.lock"), flags.foreignLock ? "{}" : retainedLaunch);
  }
  const sibling = join(h.base, "sibling.lock"); writeFileSync(sibling, "sibling stays locked");
  writeFileSync(join(h.local, "known_hosts"), flags.replaceKey ? "synthetic replacement\n" : establishedKey);

  const nativeRound = "w" + measuredRound.slice(1);
  const mainRoot = json ? "bench/json-api/results/j75" : exitOne || browserExitOne ? `bench/${group}/work/${nativeRound}`
    : handoff ? `bench/marketplace/results/${round}` : "bench/fullstack-browser/work/w37";
  const outputRoots = json ? ["bench/json-api/results/j74", mainRoot] : [mainRoot];
  const plan = { schema: "benchmark-isolated-group-campaign/v1", round: measuredRound, commit: measured, order: [group],
    bindings: [{ campaignMode: json && !single && !flags.fleetLayout ? "dedicated-blr1" : "dedicated", request: { group, round: json ? "j75" : exitOne || browserExitOne ? nativeRound : handoff ? round : "w37", commit: measured },
      validation: { artifactRoot: mainRoot },
      ...(exitOne ? { preparation: { fixtures: [] }, execution: { invocation: {
        executable: "node", argv: [`bench/${group}/run.mjs`, "--out", mainRoot], cwd: "repository-root", shell: false } } } : {}) }] };
  plan.campaignSha256 = deploymentSha256(plan);
  const nativePayload = "preserved raw failure output\n";
  const nativeEntries = [{ path: "", type: "directory" },
    ...(flags.emptyNative ? [] : [{ path: "failure.txt", type: "file", bytes: nativePayload.length, sha256: digest(nativePayload) }])];
  const nativeManifestSha256 = deploymentSha256(nativeEntries);
  const attempt = { schema: "benchmark-isolated-campaign-reservation/v1", id: campaignId, commit: measured, campaignSha256: plan.campaignSha256 };
  const status = { schema: "benchmark-isolated-campaign-status/v1", state: closed ? "finished" : "preserved-uncertain", round: measuredRound,
    campaign: campaignId, campaignSha256: plan.campaignSha256, controllerReady: false, isolation: "unverified", executionVersion: 5,
    outcomes: [{ group, outcome: flags.lateSealFailure ? "native-validated" : json || exitOne ? "failed" : "preserved-uncertain",
      ...(exitOne ? { nativeManifestSha256 } : {}) }],
    uncollectedNativeRoots: json || flags.lateSealFailure || exitOne && !flags.pending ? [] : [{ group, phase: "timing", artifactRoot: flags.foreignPath ?? mainRoot }],
    ...(exitOne ? { nextGroup: null } : {}) };
  const result = { status, wholeHostTerminal: "parent-must-observe", deletionAuthorized: false }, prefix = `campaign/${campaignId}/`;
  const entries = [{ name: "campaign/" }, ...(preplan ? [] : [{ name: "campaign/.host-attempt.json", body: JSON.stringify(attempt) },
    { name: prefix }, { name: prefix + "plan.json", body: JSON.stringify(plan) },
    { name: prefix + "campaign-result.json", body: JSON.stringify(result) },
    ...(closed ? [{ name: prefix + "control-stream-seal.json", body: seal }] : [])])];
  const wrapperFiles = metadata().map((e) => e.name === "exit-code" ? { ...e, body: exitOne ? `${flags.rawExit ?? 1}\n` : "2\n" } : e);
  if (exitOne) {
    const phaseDir = `00-${flags.otherPhaseGroup ?? group}-timing/`, phaseBinding = { group, phase: "timing", artifactRoot: flags.foreignPath ?? mainRoot };
    const bootstrap = JSON.stringify({ binding, apparatus: reg });
    const code = flags.commandExit ?? 1;
    const exit = { terminal: true, code, signal: null, success: code === 0, cancelled: false, forced: false, error: null };
    const parent = "/system.slice/" + saved.unit, path = parent + "/native-0-" + "f".repeat(16);
    const ancestors = [parent, "/system.slice", "/"].map(path => ({ path }));
    const process = { stat: "2000 (node) S " + [...Array(18).fill("0"), "1234"].join(" "), cgroup: `0::${path}\n` };
    const processKey = processRecordKey(process);
    const host = {
      "binding.json": { schema: "benchmark-isolated-host-lifetime/v1", campaign: campaignId, group, round: nativeRound, commit: measured,
        bindingSha256: deploymentSha256(plan.bindings[0]), invocation: plan.bindings[0].execution.invocation, bootId: reg.host.bootId,
        parent, path, command: 0, leaderPid: 2000, leaderIdentity: { pid: 2000, startTicks: "1234", comm: "node" }, ancestors },
      "terminal.json": { terminal: true, attached: true, empty: true, command: exit, bootId: reg.host.bootId, ancestors, samples: 3 },
      "samples.jsonl": [false, true, false].map((live, at) => ({ at, processes: live ? [processKey] : [],
        groups: [{ path, files: { "cgroup.procs": live ? "2000\n" : "", "cgroup.events": live ? "populated 1\n" : "populated 0\n" } }] })),
      [`processes/${processKey}.json`]: process,
    };
    flags.editHost?.(host);
    const inventory = (root) => entries.filter(({ name }) => name.startsWith(root))
      .map(({ name, body }) => ({ path: name.slice(root.length).replace(/\/$/, ""), type: name.endsWith("/") ? "directory" : "file",
        ...(body === undefined ? {} : { bytes: Buffer.byteLength(body), sha256: digest(body) }) }))
      .sort((a, b) => {
        const left = a.path.split("/"), right = b.path.split("/");
        for (let i = 0; i < Math.min(left.length, right.length); i++)
          if (left[i] !== right[i]) return left[i] < right[i] ? -1 : 1;
        return left.length - right.length;
      });
    entries.push(
      { name: prefix + "control-bootstrap.json", body: bootstrap },
        { name: prefix + phaseDir }, { name: prefix + phaseDir + "native/" },
        ...(flags.emptyNative ? [] : [{ name: prefix + phaseDir + "native/failure.txt", body: nativePayload }]),
      { name: prefix + phaseDir + "native-manifest.json", body: JSON.stringify({ entries: nativeEntries, sha256: nativeManifestSha256 }) },
      { name: prefix + phaseDir + "command-0.log", body: "observed exit\n" },
      { name: prefix + phaseDir + "command-0-host/" },
      { name: prefix + phaseDir + "command-0-host/processes/" },
      ...Object.entries(host).map(([name, value]) => ({ name: prefix + phaseDir + "command-0-host/" + name,
        body: name.endsWith(".jsonl") ? value.map(row => JSON.stringify(row) + "\n").join("") : JSON.stringify(value) })),
      { name: prefix + "control-stream-drain.json", body: JSON.stringify({ schema: "benchmark-control-stream-drain/v1", id: reg.id,
        registrationSha256: digest(JSON.stringify(reg)), host: reg.host, identitiesAbsent: true, monoNs: "2500000",
        listener: reg.listener, scopes: [{ path: "/user.slice/session-1.scope", exists: false, members: [], events: null }] }) });
    const journal = [["authorized", {}], ["control-admitted", { epoch: "bootstrap", path: "control-bootstrap.json", sha256: digest(bootstrap), binding }],
      ["started", {}], ["native-output-reserved", phaseBinding],
      ["command-intent", { group, invocation: plan.bindings[0].execution.invocation }], ["command-started", { pid: 2000 }],
      ["command-exited", { ...exit,
        hostManifestSha256: deploymentSha256(inventory(prefix + phaseDir + "command-0-host/")) }],
      ["phase-sealed", { ...phaseBinding, nativeManifestSha256, phaseManifestSha256: deploymentSha256(inventory(prefix + phaseDir)) }],
      ["group-finished", { group, outcome: status.outcomes[0].outcome, nativeManifestSha256 }],
      ["stream-sealed", { path: "control-stream-seal.json", sha256: digest(seal), binding }], ["finished", { status }]];
    flags.editJournal?.(journal);
    entries.push(
      ...journal.map(([kind, detail], sequence) => ({ name: prefix + `${String(sequence).padStart(5, "0")}-${kind}.json`,
        body: JSON.stringify({ schema: "benchmark-isolated-campaign-event/v1", kind, sequence,
          campaign: campaignId, round: measuredRound, campaignSha256: plan.campaignSha256,
          status: kind === "finished" ? status : { ...status, state: "active", nextGroup: sequence < 8 ? group : null,
            outcomes: sequence < 8 ? [] : status.outcomes, uncollectedNativeRoots: sequence >= 3 && sequence <= 7 ? [phaseBinding] : [] },
          ...detail }) })));
    const records = inventory(prefix);
    if (!flags.noManifest) entries.push({ name: prefix + "collection-manifest.json",
      body: JSON.stringify({ ...result, manifest: { entries: records, sha256: deploymentSha256(records) } }) });
    entries.push({ name: "control/" }, { name: "control/stream-terminal.json", body: "{}" });
  }
  if (preplan || exitOne && !flags.noNativeExitLog) {
    const line = remoteFiles(saved)["job.sh"].split("\n").lastIndexOf("bootstrap_stage=native-entry") + 2;
    wrapperFiles[0].body += `benchmark job failed: stage=native-entry line=${line} exit=${exitOne ? 1 : 2}\n`;
  }
  // Process-observation filenames are longer than the fixture tar's name field.
  const members = entries.flatMap((entry) => entry.name.length <= 100 ? [entry] : [
    { name: "././@LongLink", type: "L", body: entry.name + "\0" }, { ...entry, name: "long-name-member" },
  ]);
  const wrapper = archive([...wrapperFiles, ...members]); h.setArchive(wrapper);
  const copy = join(h.temp, "fixture-copy");
  for (const { name, body } of entries) {
    if (name.endsWith("/")) mkdirSync(join(copy, name), { recursive: true });
    else writeFileSync(join(copy, name), body);
  }
  const native = join(copy, "native"); mkdirSync(native);
  writeFileSync(join(native, "failure.txt"), nativePayload);
  const roots = [{ path: "/bench/campaign", present: true, treeSha256: treeHash(join(copy, "campaign")), nodes: entries.length, bytes: 100 },
    ...outputRoots.map((name, index) => index ? { path: `/bench/repo/${name}`, present: false }
      : { path: `/bench/repo/${name}`, present: true, treeSha256: treeHash(native), nodes: 2, bytes: nativePayload.length }),
    ...(exitOne ? [{ path: "/bench/control", present: true, treeSha256: treeHash(join(copy, "control")), nodes: 2, bytes: 2 }] : []),
    ...[...wrapperFiles, { name: "results.tgz", body: wrapper }].map(({ name, body }) => {
      const bytes = Buffer.from(body);
      return { path: `/bench/${name}`, present: true, nodes: 1, bytes: bytes.length,
        treeSha256: digest(Buffer.concat([Buffer.from(`f\0\0${bytes.length}\0`), bytes])) };
    })];
  const meta = "[]", metadataSha256 = digest(meta), snapshot = canonical({ roots, metadataSha256 });
  const custody = archive([...wrapperFiles, { name: "campaign/" }, { name: "campaign/custody-metadata.json", body: meta },
    { name: "campaign/custody-files.json", body: "{}" }, { name: "campaign/custody-snapshot.json", body: snapshot },
    ...entries.map((e) => ({ ...e, name: e.name.replace(/^campaign/, "campaign/root-0") })),
    { name: "campaign/root-1/" }, { name: "campaign/root-1/failure.txt", body: nativePayload }]);
  let probes = 0, custodyDownloads = 0, deleteExpiry;
  const run = (binary, args, ...rest) => {
    const script = args.at(-1);
    if ((exitOne || browserExitOne) && binary === "git" && args[0] === "rev-parse" && args[1] === "HEAD")
      return { status: 0, stdout: measured };
    if (preplan && ["ssh", "scp"].includes(binary)) {
      assert.ok(existsSync(join(h.local, "stream-recovery.lock")));
      assert.ok(binary === "ssh" ? script.includes("CORTEN_FAILED_NATIVE_HOST") : args.at(-2).endsWith(":/bench/failed-native-custody.tgz"));
    }
    if (binary === "ssh" && script.includes("pack.sh") && !script.includes("CORTEN_FAILED_NATIVE_HOST")) {
      assert.equal(phase, "closed", "an invalid monitor must never repack the wrapper");
      assert.ok(script.includes("grep -qx '[01]'"), "absent raw-2 wrappers must not be synthesized");
    }
    if (binary === "ssh" && script.includes("CORTEN_FAILED_NATIVE_HOST")) {
      probes++;
      assert.ok(args.includes("StrictHostKeyChecking=yes"));
      assert.ok(outputRoots.every((root) => script.includes(`/bench/repo/${root}`)));
      assert.ok(script.includes(reg.host.bootId));
      if (exitOne) {
        assert.ok(script.includes("v['ExecMainStatus'] == '1'"));
        assert.ok(script.includes("small('/bench/exit-code', 16) == b'1\\n'"));
        assert.ok(!script.includes("tarfile.open") && !script.includes("pack.sh;"));
        flags.checkProbe?.(script);
        if (flags.activeProof && probes === 2) return { status: 1, stdout: "" };
        const observed = { schema: "benchmark-failed-native-host/v1", custody: true, historicalAccountingQualified: false,
          hostId: saved.id, unit: saved.unit, roots: structuredClone(roots), metadataSha256,
          snapshotSha256: digest(snapshot), archiveSha256: digest(wrapper), observedAtMs: Date.now(),
          wrapper: { runLog: digest(wrapperFiles[0].body), host: digest(wrapperFiles[1].body) } };
        flags.alterProof?.(observed, probes);
        observed.snapshotSha256 = deploymentSha256({ roots: observed.roots, metadataSha256: observed.metadataSha256 });
        return { status: 0, stdout: JSON.stringify(observed) };
      }
      if (flags.refuseFirstProbe && probes === 1) {
        const id = rest[3].request.invocation.id;
        return shellTransport({ repo: h.repo, spawn: () => ({ status: 1, stdout: "",
          stderr: `CORTEN_CONTROL ${id} ${"a".repeat(64)}\nCORTEN_RESULT ${id} 1\n` }) })(binary, args, ...rest);
      }
      if (flags.busyFence && probes === 3) return { status: 1, stdout: "" };
      return { status: 0, stdout: JSON.stringify({ schema: "benchmark-failed-native-host/v1", custody: true,
        historicalAccountingQualified: false, hostId: saved.id, unit: saved.unit, roots,
        metadataSha256: flags.rehashDrift && probes === 2 ? digest("synthetic changed inventory") : metadataSha256,
        snapshotSha256: digest(snapshot), archiveSha256: digest(custody), observedAtMs: Date.now() }) };
    }
    if (binary === "scp" && args.at(-2).endsWith(":/bench/failed-native-custody.tgz")) {
      custodyDownloads++;
      writeFileSync(script, flags.corruptCustody ? "bad download" : custody);
      return { status: 0, stdout: "" };
    }
    if (binary === "doctl" && args[2] === "delete") {
      deleteExpiry = rest[2];
      if (flags.uncertainDelete) {
        try { return h.run(binary, args, ...rest); }
        catch (error) { throw Object.assign(error, { controlUncertain: true }); }
      }
    }
    return h.run(binary, args, ...rest);
  };
  return { h, root, sibling, wrapper, custody, roots, run, measured, measuredRound, get probes() { return probes; }, get downloads() { return custodyDownloads; },
    get deleteExpiry() { return deleteExpiry; }, task: (deps = {}, options) => h.task({ run,
      inspect: () => assert.fail("native replay must not decide custody"), ...deps }, options) };
}

function singleIntent(fleet) {
  const { root, manifest: { round, commit, single: { group } } } = fleet, child = fleetChildOptions(fleet, group, "detach");
  const job = { action: "detach", stateRoot: child.stateDir, controllerCommit: commit, options: child, fleetSha256: fleet.manifestSha256 };
  const subject = { schema: "benchmark-group-fleet-staged-approval/v1", action: "detach", controllerCommit: commit,
    stateRoot: root, requestedRoot: root, round, manifestSha256: fleet.manifestSha256, fleet: fleet.manifest, records: {},
    admission: { mode: "first-group-only", firstGroup: group, gate: "collected-verified-deleted", nativeReadiness: false },
    jobs: [{ group, outcome: "planned", missing: [], options: child, subject: job, approvalSha256: digest(JSON.stringify(job)) }] };
  return { schema: "benchmark-group-fleet-staged-launch-intent/v1", subject,
    approvalSha256: digest(JSON.stringify(subject)) };
}

function singleFixture(t, flags, group) {
  const f = fixture(t, group, flags);
  const { measured: commit, measuredRound: round } = f;
  const { h, root, wrapper } = f, options = { round, stateDir: h.base, retireFailedNative: true };
  const intentPath = join(root, "launch-intent.json"), intent = singleIntent(readFleet(root, round));
  writeFileSync(intentPath, JSON.stringify(intent));
  // A synthetic earlier download has already preserved the original wrapper and extraction.
  const archivePath = join(h.local, "results.tgz"), evidence = "evidence-preplan", extracted = join(h.local, evidence);
  const preserveWrapper = async () => {
    const archiveSha256 = digest(wrapper);
    writeFileSync(archivePath, wrapper, { flag: "wx" }); mkdirSync(extracted);
    const evidenceSha256 = await extractArchive(archivePath, extracted, archiveSha256);
    h.change(s => Object.assign(s, { archiveSha256, evidenceSha256, evidence, extractionAttempts: [evidence] }));
  };
  const repairCommit = "c".repeat(40);
  const preview = (changedRegistry = false) => productionPlan(options, { repo: h.repo, async run(binary, args) {
    assert.equal(binary, "git", "preview must be local");
    let stdout = "";
    if (args[0] === "rev-parse") stdout = args[1] === "HEAD" ? repairCommit : h.repo;
    else if (args[0] === "show") {
      const [source, path] = args[1].split(":");
      assert.ok([commit, repairCommit].includes(source));
      stdout = readFileSync(new URL(`../../${path}`, import.meta.url), "utf8").replaceAll("\r\n", "\n");
      if (changedRegistry && source === commit && path.endsWith("/registry.mjs")) stdout += "\n// changed measured registry\n";
    } else if (args[0] === "merge-base") assert.deepEqual(args, ["merge-base", "--is-ancestor", commit, repairCommit]);
    else assert.ok(["cat-file", "status"].includes(args[0]));
    return { status: 0, stdout };
  } });
  const retire = (approved, change = {}) => f.task({ recoveryApproval: { controllerCommit: approved.subject.controllerCommit,
    reservationSha256: approved.subject.reservationSha256, ...approved.subject.recovery, ...change },
    async authorizeAudit() {
      assert.ok(existsSync(join(h.local, "stream-recovery.lock")));
      const current = await preview();
      assert.equal(current.approvalSha256, approved.approvalSha256, "locked action changed after approval");
      return current.subject;
    } }, { ...options, collect: undefined }).retireFailedNative();
  return { ...f, get probes() { return f.probes; }, get downloads() { return f.downloads; }, get deleteExpiry() { return f.deleteExpiry; },
    intent, intentPath, preview, preserveWrapper, retire, repairCommit };
}

const preplanFixture = (t, flags) => singleFixture(t, { ...flags, preplan: true }, "fullstack-browser");

function indexedUnusedRetirement(t, round, group) {
  const { base: root, repo: checkout } = harness(t);
  const tokens = Object.fromEntries(selection().groups.map(({ group }, index) => [group, String(index).padStart(16, "0")]));
  const provider = { accountId, context }, fleet = fleetPlan({ round, commit, token: "a".repeat(16), sshKey: "42", provider, tokens });
  const { token } = fleet.jobs.find((job) => job.group === group);
  const ms = Date.now(), at = new Date(ms).toISOString();
  const state = { ...reservation({ round, commit, token, group, fleet }), provider, status: "retired", fullGroupQualified: false,
    createIntentAt: at, deletionIntentAt: at, destroyedAt: at, id: "126", ip: "192.0.2.12",
    retirement: { kind: "unused", evidenceSha256: "a".repeat(64) } };
  const observation = JSON.stringify({ schema: "benchmark-unused-host/v1", hostId: state.id, unit: state.unit, observedAtMs: ms, unused: true });
  const proof = JSON.stringify(unusedEvidence(observation, state, unusedHostScript(state), ms, ms));
  const local = join(root, group, `groups-${round}`);
  mkdirSync(local, { recursive: true });
  writeFileSync(join(root, `fleet-${round}.json`), JSON.stringify(fleet));
  writeFileSync(join(local, "unused-host.json"), proof);
  writeFileSync(join(local, "state.json"), JSON.stringify({ ...state, retirement: { kind: "unused", evidenceSha256: digest(proof) } }));
  return { root, checkout, round, commit, archives: {} };
}

function retainedReplacementFixture(t, indexed = []) {
  const group = "json-api", oldRound = "r36", index = JSON.stringify(indexed), indexSha256 = digest(index);
  const f = singleFixture(t, { namedReplacement: true, hostId: "124", indexSha256 }, group);
  const { h, root: namedRoot, intent, intentPath } = f, root = dirname(namedRoot), original = join(root, group);
  const oldRoot = join(original, group), local = join(oldRoot, `groups-${oldRound}`);
  const provider = { accountId, context }, token = "2".repeat(16), target = `root@192.0.2.11`;
  const manifest = fleetPlan({ round: oldRound, commit, token: "b".repeat(16), sshKey: "42", provider, tokens: { [group]: token } },
    undefined, "sfo3", { stagedPlacement: true, single: { group, checkout: h.repo, indexSha256 } });
  mkdirSync(local, { recursive: true });
  mkdirSync(join(original, "receipts"));
  writeFileSync(join(root, "index.json"), index);
  writeFileSync(join(original, `fleet-${oldRound}.json`), JSON.stringify(manifest));
  const state = { ...reservation({ group, fleet: manifest, round: oldRound, commit, token }), provider, status: "running",
    id: "125", ip: "192.0.2.11", createIntentAt: new Date().toISOString(), fullGroupQualified: false,
    bootstrapReady: { observedAt: new Date().toISOString(), sha256: digest("started") }, launchHostKeySha256: digest(establishedKey) };
  const binding = { round: oldRound, commit, token, helperSha256: guardianSha256 };
  const reg = { ...structuredClone(registration), binding, host: { ...registration.host, hostname: state.name } };
  const id = reg.id;
  state.control = { schema: "benchmark-control-ledger/v1", helperSha256: guardianSha256, ledger: [], sealed: ["bootstrap"],
    monitor: { schema: "benchmark-supervised-control/v1", phase: "closed", id, registrationSha256: digest(JSON.stringify(reg)) } };
  const start = controlRequest(state, "ssh", [target, `systemctl start ${state.unit}`], 60000, "bootstrap");
  state.control.ledger.push({ request: start, localTerminal: true, code: 0 });
  const seal = controlRequest(state, "ssh", [target, ":"], 60000, "bootstrap", [start.invocation]);
  state.control.ledger.push({ request: seal, localTerminal: true, code: 0 });
  const download = join(local, "results.tgz.download");
  state.control.ledger.push({ request: controlRequest(state, "scp", [`${target}:/bench/results.tgz`, download], 60000, "collection"),
    localTerminal: false });
  const terminal = { id, nativeTerminal: true, campaign: `${oldRound}-${token}`, sealSha256: digest("uncollected seal") };
  const closedAtMs = Date.now() - 2 * streamLimits.leaseMs - 1000;
  const put = (name, value) => writeFileSync(join(local, name), JSON.stringify(value));
  put("state.json", state);
  put("monitor-registration.json", reg);
  put("monitor-terminal.json", { ...terminal, binding, localClosed: true, remoteDrained: false });
  put("monitor-local-closed.json", { binding, id, code: 0, signal: null, remoteDrained: false,
    closedAtMs, recoverAfterMs: closedAtMs + 2 * streamLimits.leaseMs });
  put("operation.lock", { pid: retiredPid, at: new Date().toISOString() });
  writeFileSync(download, "");
  writeFileSync(join(local, "known_hosts"), establishedKey);
  writeFileSync(join(local, "monitor-journal.jsonl"), [[1, "registered", reg], [2, "terminal", terminal]].map(([sequence, kind, payload]) =>
    JSON.stringify({ schema: "benchmark-control-frame/v1", id, sequence, kind, payload }) + "\n").join(""));
  const fleet = readFleet(original, oldRound), record = join(original, "receipts", "retained-download.json");
  writeFileSync(join(original, "launch-intent.json"), JSON.stringify(singleIntent(fleet)));
  writeFileSync(record, JSON.stringify({ schema: "benchmark-retained-download/v1", binding: retainedDownloadBinding(fleet),
    operatorProofSha256: "e".repeat(64) }));
  writeFileSync(join(original, "receipts", "retained-download-abandonment.json"), JSON.stringify({
    schema: "benchmark-retained-download-abandonment/v1", retainedReceiptSha256: digest(readFileSync(record)),
    successorRound: round, operatorProofSha256: "f".repeat(64) }));
  intent.subject.continuation = { indexSha256, indexedCustody: [], verified: [], priorAttempts: [],
    peers: [retainedDownloadPeer(fleet).proof] };
  intent.approvalSha256 = digest(JSON.stringify(intent.subject));
  writeFileSync(intentPath, JSON.stringify(intent));
  return { f, root, group, state, original, local };
}

function retainedRetry(t, next = "r38", indexed) {
  const { f, root, group, state, original, local } = retainedReplacementFixture(t, indexed), output = [];
  let head = commit;
  const args = [next, "--continuation-root", root, "--group", group];
  const prepare = [...args, "--prepare", "--commit", commit, "--ssh-key", "42", "--account-id", accountId, "--context", context];
  const preview = [...args, "--detach", "--print-approval"];
  const compiler = () => true, roleCheck = async () => [];
  const spawn = (binary, argv, opts) => {
    assert.equal(binary, "git", "synthetic retry must stop before SSH");
    if (argv[0] === "rev-parse" && argv[1] === "HEAD") return { status: 0, stdout: head };
    if (argv[0] === "ls-remote") return { status: 0, stdout: `${head}\trefs/heads/main\n` };
    return argv[0] === "show"
      ? { status: 0, stdout: readFileSync(new URL(`../../${argv[1].slice(41)}`, import.meta.url), "utf8").replaceAll("\r\n", "\n") }
      : f.h.run(binary, argv, opts.timeout);
  };
  const deps = { repo: f.h.repo, spawn, catalogProvider: syntheticCatalogProvider(), write: (line) => output.push(JSON.parse(line)),
    plan: (opts, deps) => productionPlan(opts, { ...deps, compiler, roleCheck }) };
  const slot = join(root, `${group}--${next}`), childRoot = join(slot, group), owned = { id: Number(state.id), name: state.name,
    tags: [...tags, state.tag], size_slug: state.host.size, region: { slug: state.host.region },
    networks: { v4: [{ type: "public", ip_address: state.ip }] } };
  const originalFiles = ["state.json", "known_hosts", "operation.lock", "results.tgz.download", "monitor-journal.jsonl"].map((name) => join(local, name));
  originalFiles.push(...["retained-download.json", "retained-download-abandonment.json"].map((name) => join(original, "receipts", name)));
  const originalBytes = originalFiles.map((file) => readFileSync(file));
  return { f, root, group, next, slot, childRoot, deps, prepare, preview, args, output, compiler, roleCheck, owned,
    useCommit: (commit) => { head = commit; },
    sameOriginal: () => originalFiles.every((file, i) => readFileSync(file).equals(originalBytes[i])) };
}

const writeRetryIntent = (slot, { subject, approvalSha256 }) => writeFileSync(join(slot, "launch-intent.json"),
  JSON.stringify({ schema: "benchmark-group-fleet-staged-launch-intent/v1", subject, approvalSha256 }));

async function consumeRetryWithoutCreate({ root, group, next, prepare, preview, deps, output }) {
  const first = `r${Number(next.slice(1)) - 1}`, prior = join(root, `${group}--${first}`);
  assert.equal(await fleetMain([first, ...prepare.slice(1)], deps), 3);
  assert.equal(await fleetMain([first, ...preview.slice(1)], deps), 3);
  writeRetryIntent(prior, output.at(-1));
  return prior;
}

test("a named monitored replacement needs its verified retirement to prepare and preview a higher attempt", async (t) => {
  const { f, root, group, prepare, preview, deps, output, args, sameOriginal } = retainedRetry(t);
  await assert.rejects(fleetMain(prepare, deps), /already reserved|unresolved custody/);
  assert.equal(await f.task().collect(), 1);
  assert.ok(f.h.saved().destroyedAt);
  const { report } = await inspectContinuation(root, { repo: f.h.repo, inspect: () => assert.fail("no successful result") });
  assert.ok(report.eligibleToRun.includes(group));
  const receipt = join(f.h.local, "failed-native-host.json"), valid = readFileSync(receipt), intent = readFileSync(f.intentPath);
  const retired = readFileSync(f.h.statePath);
  const checks = [
    [f.h.statePath, JSON.stringify({ ...f.h.saved(), destroyedAt: undefined }), /already reserved|unresolved custody/],
    [f.h.statePath, JSON.stringify({ ...f.h.saved(), deletionIntentAt: undefined }), /requires deletion intent/],
    [f.intentPath, undefined, /no original group launch intent/],
    [f.intentPath, (() => {
      const wrong = JSON.parse(intent); wrong.subject.continuation.peers = [];
      wrong.approvalSha256 = digest(JSON.stringify(wrong.subject)); return JSON.stringify(wrong);
    })(), /did not approve this retained receipt/],
    [receipt, Buffer.concat([valid, Buffer.from("\n")]), /retirement is not verified/],
    [join(f.root, ".fleet-operation.lock"), "{}", /competing or retained custody/],
    [join(f.h.base, ".groups-launch.lock"), "{}", /competing or retained custody/],
    [join(f.h.local, "stream-recovery.lock"), "{}", /retirement is not verified/],
    [join(f.h.local, "operation.lock"), retainedOperation, /retirement is not verified|settled monitored/],
    [f.h.statePath, JSON.stringify({ ...f.h.saved(), retirement: undefined, status: "collected", exitCode: 0,
      collectedAt: f.h.saved().destroyedAt, evidenceOutcome: "validated", validation: {
        status: "verified", campaign: `${round}-${f.h.saved().token}`, collectionIntegrity: "manifest-verified",
      } }), /group already verified or pinned/],
  ];
  for (const [file, bytes, error] of checks) {
    const before = existsSync(file) ? readFileSync(file) : undefined;
    try {
      if (bytes === undefined) unlinkSync(file); else writeFileSync(file, bytes);
      await assert.rejects(fleetMain(prepare, deps), error);
    } finally { if (before === undefined) unlinkSync(file); else writeFileSync(file, before); }
  }
  assert.deepEqual(readFileSync(f.h.statePath), retired);
  await assert.rejects(fleetMain([...prepare, "--offline-handoff"], deps), /offline handoff/);
  assert.equal(await fleetMain(prepare, deps), 3);
  assert.equal(await fleetMain(preview, deps), 3);
  const { subject, approvalSha256 } = output.at(-1), { peers, settledRetainedReplacement: proof } = subject.continuation;
  assert.equal(proof.id, f.h.saved().id);
  assert.equal(proof.launch, digest(intent));
  assert.equal(proof.stateSha256, digest(retired));
  const provider = f.h.saved().provider;
  assert.throws(() => recheckContinuationPeers(root, subject.continuation.indexSha256, provider, group, peers, subject.round),
    /only its named replacement/, "older approval cannot acquire the higher-round authority");
  assert.throws(() => recheckContinuationPeers(root, subject.continuation.indexSha256, { ...provider, accountId: "other" },
    group, peers, subject.round, proof), /another provider account/);
  const capture = JSON.parse(readFileSync(receipt)).capture;
  const payloads = ["results.tgz", f.h.saved().evidence, "failed-native-results.tgz", capture.evidence].map(name => join(f.h.local, name));
  for (const path of payloads) renameSync(path, path + ".offline");
  try {
    const sibling = await continuationAdmission(root, "hardening", { repo: f.h.repo });
    sibling.recheck();
    const bound = sibling.subject.ordinaryScopedRetirements.find((row) => row.id === proof.id);
    const dispatch = () => recheckOrdinaryScopedRetirement(root, bound);
    assert.match(bound.terminalSha256, /^[a-f0-9]{64}$/);
    dispatch();
    const sidecar = join(f.h.local, "monitor-terminal.json"), journal = join(f.h.local, "monitor-journal.jsonl");
    const [savedSidecar, savedJournal] = [readFileSync(sidecar), readFileSync(journal)];
    try {
      replaceTerminal(f.h.local, false);
      assert.throws(() => sibling.recheck(), /retirement|terminal/);
      assert.throws(dispatch, /retirement|terminal/);
      await assert.rejects(continuationAdmission(root, "hardening", { repo: f.h.repo }), /retirement|terminal/);
      writeFileSync(sidecar, savedSidecar);
      replaceTerminal(f.h.local);
      assert.throws(() => sibling.recheck(), /retirement|terminal/);
      assert.throws(dispatch, /terminal observation differs from approval/);
      const rebound = await continuationAdmission(root, "hardening", { repo: f.h.repo });
      assert.notDeepEqual(rebound.subject, sibling.subject);
    } finally { writeFileSync(sidecar, savedSidecar); writeFileSync(journal, savedJournal); }
    await assert.rejects(continuationAdmission(root, group, { repo: f.h.repo }), /ENOENT/);
  } finally {
    for (const path of payloads) renameSync(path + ".offline", path);
  }
  appendFileSync(f.intentPath, "\n");
  await assert.rejects(fleetMain([...args, "--detach", "--approve-reviewed-merged-ready", approvalSha256], deps), /fleet-exact-approval-required/);
  assert.ok(sameOriginal());
});

test("without a settled replacement only the named round or another group can preview, with the legacy peer bytes", async (t) => {
  const { f, group, deps, prepare, preview, output, sameOriginal } = retainedRetry(t);
  const old = JSON.stringify(f.intent.subject.continuation.peers);
  renameSync(f.root, join(f.h.temp, "not-prepared"));
  await assert.rejects(fleetMain(prepare, deps), /already reserved/);
  assert.equal(await fleetMain([round, ...prepare.slice(1)], deps), 3);
  assert.equal(await fleetMain([round, ...preview.slice(1)], deps), 3);
  const named = output.at(-1).subject.continuation;
  assert.equal(JSON.stringify(named.peers), old);
  assert.equal(Object.hasOwn(named, "settledRetainedReplacement"), false);
  const other = (args) => args.map((arg) => arg === group ? "hardening" : arg);
  assert.equal(await fleetMain(other(prepare), deps), 3);
  assert.equal(await fleetMain(other(preview), deps), 3);
  assert.equal(JSON.stringify(output.at(-1).subject.continuation), JSON.stringify(named));
  assert.ok(sameOriginal());
});

test("removing an abandoned download host does not advertise a same-group retry", async (t) => {
  const { f, root, group, prepare, preview, deps, sameOriginal } = retainedRetry(t);
  assert.equal(await f.task().collect(), 1);
  const read = () => inspectContinuation(root, { repo: f.h.repo, inspect: () => assert.fail("no successful result") });
  assert.ok((await read()).report.eligibleToRun.includes(group));
  assert.equal(await fleetMain(prepare, deps), 3);
  assert.ok((await read()).report.eligibleToRun.includes(group), "the higher prepared retry is initially eligible");
  const dir = join(root, group, "receipts");
  const sha = (path) => digest(readFileSync(path));
  writeFileSync(join(dir, "retained-download-retired.json"), JSON.stringify({
    schema: "benchmark-retained-download-retired/v1",
    retainedReceiptSha256: sha(join(dir, "retained-download.json")),
    abandonmentSha256: sha(join(dir, "retained-download-abandonment.json")),
    replacementLaunchSha256: sha(f.intentPath),
    archiveSha256: digest("archive with no previous recorded hash"),
    operatorProofSha256: digest("operator proof of exact absence"),
  }), { flag: "wx" });
  const { report } = await read();
  const row = report.groups.find((candidate) => candidate.group === group);
  assert.equal(row.outcome, "prepared");
  assert.equal(row.retryable, undefined);
  assert.equal(row.retryBlocked, "retired-original");
  assert.equal(row.result, undefined);
  assert.ok(!report.eligibleToRun.includes(group));
  await assert.rejects(fleetMain(preview, deps), /retired retained download does not approve retrying its own group/);
  assert.ok(sameOriginal());
});

test("a consumed higher retry with no create permits preparing the next round", async (t) => {
  const retry = retainedRetry(t, "r39"), { f, prepare, preview, deps, output, sameOriginal } = retry;
  assert.equal(await f.task().collect(), 1);
  await consumeRetryWithoutCreate(retry);
  assert.equal(await fleetMain(prepare, deps), 3);
  assert.equal(await fleetMain(preview, deps), 3);
  assert.ok(output.at(-1).subject.continuation.priorAttempts.some(({ round }) => round === "r38"));
  assert.ok(sameOriginal());
});

async function prepareRetryWithWithdrawnPlacement({ root, group, next, prepare, preview, deps, output }) {
  const round = `r${Number(next.slice(1)) - 1}`, slot = join(root, `${group}--${round}`);
  const path = join(slot, `fleet-${round}.json`), calls = [];
  const { catalogProvider } = deps;
  try {
    deps.catalogProvider = syntheticCatalogProvider(syntheticPlacement(), calls);
    assert.equal(await fleetMain([round, ...prepare.slice(1)], deps), 3);
    const bytes = readFileSync(path);
    assert.equal(await fleetMain([round, ...preview.slice(1)], deps), 3);
    const approval = output.at(-1);
    deps.catalogProvider = syntheticCatalogProvider(syntheticPlacement([]), calls);
    await assert.rejects(fleetMain([round, ...preview.slice(1, -1), "--approve-reviewed-merged-ready", approval.approvalSha256],
      { ...deps, main: () => assert.fail("must not start the child") }), /reserved fleet placement not advertised/);
    assert.deepEqual(readdirSync(slot), [basename(path)]);
    assert.deepEqual(readFileSync(path), bytes);
    assert.ok(calls.some(([domain, verb]) => domain === "compute" && verb === "placement"));
    return { round, slot, path, bytes, approval };
  } finally { deps.catalogProvider = catalogProvider; }
}

const nextRetainedCommit = "b".repeat(40);
test("a higher retry left manifest-only by placement withdrawal can be superseded on a new commit", async (t) => {
  const retry = retainedRetry(t, "r39"), { f, slot, prepare, preview, deps, output, sameOriginal } = retry;
  assert.equal(await f.task().collect(), 1);
  const prior = await prepareRetryWithWithdrawnPlacement(retry);
  const calls = [], noCreate = { ...deps, catalogProvider: syntheticCatalogProvider(syntheticPlacement(), calls),
    main: () => assert.fail("prepare and preview must not start a child") };
  await assert.rejects(fleetMain(prepare, noCreate), /group already reserved/);
  assert.ok(!existsSync(slot), "same-commit prepare must not reserve");
  retry.useCommit(nextRetainedCommit);
  assert.equal(await fleetMain(prepare.map((arg) => arg === commit ? nextRetainedCommit : arg), noCreate), 3);
  assert.equal(await fleetMain(preview, noCreate), 3);
  const { priorAttempts } = output.at(-1).subject.continuation;
  assert.deepEqual(priorAttempts.find(({ round }) => round === prior.round),
    { round: prior.round, commit, manifestSha256: digest(prior.bytes) });
  assert.deepEqual(readdirSync(prior.slot), [basename(prior.path)]);
  assert.deepEqual(readFileSync(prior.path), prior.bytes);
  assert.deepEqual(readdirSync(slot), ["fleet-r39.json"]);
  assert.ok(calls.some(([domain, verb]) => domain === "compute" && verb === "placement"));
  assert.ok(sameOriginal());
});

test("an indexed higher retirement does not require a local retained retry slot", async (t) => {
  const indexed = indexedUnusedRetirement(t, "r38", "json-api");
  const { f, root, group, prepare, preview, deps, output, sameOriginal } = retainedRetry(t, "r39", [indexed]);
  assert.equal(await f.task().collect(), 1);
  const admission = await continuationAdmission(root, group, deps);
  assert.ok(admission.rows.find((row) => row.group === group).attempts.some(({ round, outcome }) =>
    round === indexed.round && outcome === "unused-retired"));
  assert.equal(await fleetMain(prepare, deps), 3);
  assert.equal(await fleetMain(preview, deps), 3);
  const { indexedCustody, priorAttempts } = output.at(-1).subject.continuation;
  const [custody] = indexedCustody;
  assert.equal(custody.root, indexed.root);
  assert.ok(priorAttempts.some(({ round, manifestSha256 }) => round === indexed.round && manifestSha256 === custody.manifestSha256));
  assert.equal(existsSync(join(root, `${group}--${indexed.round}`)), false);
  assert.ok(sameOriginal());
});

for (const scenario of ["absent", "renamed replacement", "original missing", "original changed", "incomplete census", "wrong account",
  "account capacity", "dispatch mutation", "prior unchanged", "prior removed", "prior fleet locked", "indexed prior",
  "prepared unchanged", "prepared launch intent", "prepared state", "prepared lock", "prepared receipt", "prepared manifest replaced"]) {
  test(`higher retained retry private dispatch: ${scenario}`, async (t) => {
    const priorRetry = scenario.startsWith("prior ");
    const priorPrepared = scenario.startsWith("prepared ");
    const indexed = scenario === "indexed prior" ? [indexedUnusedRetirement(t, "r38", "json-api")] : undefined;
    const retry = retainedRetry(t, priorRetry || priorPrepared || indexed ? "r39" : "r38", indexed);
    const { f, root, group, next, slot, childRoot, deps, prepare, preview, output, compiler, roleCheck, owned, sameOriginal } = retry;
    assert.equal(await f.task().collect(), 1);
    const retired = f.h.saved(), receipt = join(f.h.local, "failed-native-host.json");
    const prior = priorRetry ? await consumeRetryWithoutCreate(retry) : undefined;
    const prepared = priorPrepared ? await prepareRetryWithWithdrawnPlacement(retry) : undefined;
    const measured = prepared ? nextRetainedCommit : commit;
    retry.useCommit(measured);
    // Place the prepared fixture independently of the prepare-history control.
    const parked = join(f.h.temp, "prior-retry");
    if (prior) renameSync(prior, parked);
    assert.equal(await fleetMain(prepare.map((arg) => arg === commit ? measured : arg), deps), 3);
    if (prior) renameSync(parked, prior);
    assert.equal(await fleetMain(preview, deps), 3);
    const { subject, approvalSha256 } = output.at(-1);
    if (prior) assert.ok(subject.continuation.priorAttempts.some(({ round }) => round === "r38"));
    if (prepared) assert.deepEqual(subject.continuation.priorAttempts.find(({ round }) => round === prepared.round),
      { round: prepared.round, commit, manifestSha256: digest(prepared.bytes) });
    // Use the exact fleet approval and locks that the private fleet worker
    // requires, with the existing fake REST boundary in a provider worker.
    writeRetryIntent(slot, output.at(-1));
    writeFileSync(join(slot, ".fleet-operation.lock"), JSON.stringify({ pid: process.pid, approvalSha256 }));
    writeFileSync(join(root, ".continuation-operation.lock"), JSON.stringify({ pid: process.pid, group }));
    const hosts = join(f.h.temp, "inventory.json"), trace = join(f.h.temp, "trace.jsonl");
    const rows = scenario === "original missing" ? [] : [scenario === "original changed" ? { ...owned, tags: [] } : owned];
    if (scenario === "renamed replacement") rows.push({ id: Number(retired.id), name: "renamed-instance", tags: [] });
    writeFileSync(hosts, JSON.stringify(rows));
    if (scenario === "incomplete census") writeFileSync(hosts + ".census-first", JSON.stringify({ droplets: rows, meta: { total: 2 } }));
    if (scenario === "account capacity") writeFileSync(hosts + ".limit", "1");
    const cli = [next, "--state-dir", childRoot, "--detach", "--commit", measured, "--ssh-key", "42", "--account-id", accountId,
      "--context", context, "--group", group, "--fleet", join(slot, `fleet-${next}.json`),
      "--approve-reviewed-merged-ready", subject.jobs[0].approvalSha256];
    let fired = false;
    const lateHistoryMutation = (priorRetry && scenario !== "prior unchanged") || (priorPrepared && scenario !== "prepared unchanged");
    const saved = join(childRoot, `groups-${next}`, "state.json");
    const run = productionMain(cli, { repo: f.h.repo, compiler, roleCheck, spawn: deps.spawn,
      interrupted() {
        if (!fired && (scenario === "dispatch mutation" || lateHistoryMutation)
            && existsSync(saved) && JSON.parse(readFileSync(saved)).createIntentAt) {
          if (scenario === "prior removed") renameSync(prior, parked);
          else if (scenario === "prior fleet locked") {
            const { approvalSha256 } = JSON.parse(readFileSync(join(prior, "launch-intent.json")));
            writeFileSync(join(prior, ".fleet-operation.lock"), JSON.stringify({ pid: process.pid, approvalSha256 }));
          }
          else if (scenario === "prepared launch intent") writeRetryIntent(prepared.slot, prepared.approval);
          else if (scenario === "prepared state") {
            const local = join(prepared.slot, group, `groups-${prepared.round}`);
            mkdirSync(local, { recursive: true });
            writeFileSync(join(local, "state.json"), "{}");
          } else if (scenario === "prepared lock") writeFileSync(join(prepared.slot, ".fleet-operation.lock"), "{}");
          else if (scenario === "prepared receipt") {
            mkdirSync(join(prepared.slot, "receipts"));
            writeFileSync(join(prepared.slot, "receipts", "unexpected.json"), "{}");
          } else if (scenario === "prepared manifest replaced") {
            const staged = prepared.path + ".new";
            writeFileSync(staged, Buffer.concat([prepared.bytes, Buffer.from("\n")]));
            renameSync(staged, prepared.path);
          } else appendFileSync(receipt, "\n");
          fired = true;
        }
        return false;
      },
      providerFactory: (options) => providerTransport({ ...options, launch: (_binary, _argv, opts) => {
        const worker = fileURLToPath(new URL("./fleet-provider-test-worker.mjs", import.meta.url));
        const observedAccount = scenario === "wrong account" ? "00000000-0000-0000-0000-000000000001" : userId;
        return fork(worker, ["host-id-mismatch", trace, hosts, childRoot, group, observedAccount, next], { ...opts, cwd: process.cwd(),
          execArgv: [], env: { ...opts.env, NODE_OPTIONS: "--max-old-space-size=64 --max-semi-space-size=4" } });
      } }),
    });
    const refusal = { absent: /completed create and owned host differ/, "renamed replacement": /retired named replacement host is listed/,
      "original missing": /owned droplet missing/, "original changed": /tag/, "incomplete census": /census incomplete/,
      "account capacity": /account capacity/, "dispatch mutation": /refused create before dispatch/, "wrong account": /provider account identity changed/ };
    await assert.rejects(run, refusal[scenario] ?? (lateHistoryMutation ? refusal["dispatch mutation"] : refusal.absent));
    const events = readFileSync(trace, "utf8").trim().split("\n").map((line) => JSON.parse(line));
    assert.equal(events.filter(({ method, path }) => method === "POST" && path === "/v2/droplets").length,
      ["absent", "prior unchanged", "indexed prior", "prepared unchanged"].includes(scenario) ? 1 : 0);
    assert.equal(events.some(({ method, path }) => method === "GET" && path === "/v2/droplets?page=1&per_page=200"), scenario !== "wrong account");
    assert.ok(!events.some(({ method, path }) => method === "DELETE" || path === `/v2/droplets/${owned.id}`));
    if (scenario === "dispatch mutation" || lateHistoryMutation) {
      assert.ok(fired);
      assert.equal(JSON.parse(readFileSync(saved)).createIntentAt, undefined);
    }
    if (scenario === "prepared unchanged") {
      assert.deepEqual(readdirSync(prepared.slot), [basename(prepared.path)]);
      assert.deepEqual(readFileSync(prepared.path), prepared.bytes);
    }
    assert.ok(sameOriginal());
  });
}

async function handoffFixture(t, flags = {}) {
  const f = flags.exitOne ? singleFixture(t, flags, flags.browserExitOne ? "fullstack-browser" : "client-heavy")
    : singleFixture(t, { ...flags, handoff: true, lateSealFailure: true }, flags.browserExitOne ? "fullstack-browser" : "localized-marketplace");
  const { measured: commit, measuredRound: round } = f;
  if (flags.exitOne) {
    if (flags.collectFirst) {
      let attempts = 0;
      await assert.rejects(f.task({ inspect: () => { attempts++; throw new Error("synthetic offline replay unavailable"); } }).collect(),
        /native campaign validation unavailable or invalid/);
      assert.equal(attempts, 1);
    } else await f.preserveWrapper();
  } else assert.equal(await f.task().collect(), 3);
  const { h, repairCommit } = f, args = [round, "--state-dir", h.base, "--retire-failed-native"];
  const launched = [], knobs = {};
  let approval;
  const deps = { repo: h.repo, sleep: async () => {}, inspect: () => assert.fail("handoff retirement cannot validate native timing"),
    interrupted() {
      if (knobs.afterIntent && h.saved().deletionIntentAt) {
        const hook = knobs.afterIntent; delete knobs.afterIntent; hook();
      }
      return false;
    },
    write: (line) => { approval = JSON.parse(line); },
    spawn(binary, argv, options) {
      if (binary === "git") {
        const [verb, name, subject] = argv;
        if (verb === "rev-parse") return { status: 0, stdout: name === "HEAD" ? repairCommit : h.repo };
        if (verb === "ls-remote") return { status: 0, stdout: `${repairCommit}\trefs/heads/main\n` };
        if (verb === "merge-base" && subject === repairCommit && knobs.unmerged) return { status: 1, stdout: "" };
        if (verb === "show") {
          const [source, file] = name.split(":");
          assert.ok([commit, repairCommit].includes(source));
          let stdout = readFileSync(new URL(`../../${file}`, import.meta.url), "utf8").replaceAll("\r\n", "\n");
          if (source === commit && flags.measuredSource) stdout = flags.measuredSource(file, stdout);
          if (source === commit && file.endsWith("/registry.mjs") && knobs.sourceDrift) stdout += "\n// changed measured registry\n";
          if (source === repairCommit && knobs.lockedDrift && existsSync(join(h.local, "operation.lock"))) {
            knobs.lockedDrift = false;
            writeFileSync(f.intentPath, readFileSync(f.intentPath, "utf8") + "\n");
          }
          return { status: 0, stdout };
        }
        assert.ok(["cat-file", "merge-base", "status", "fetch"].includes(verb));
        return { status: 0, stdout: "" };
      }
      launched.push([binary]);
      assert.equal(binary, "ssh", "handoff recovery must not transfer or repack");
      assert.ok(existsSync(join(h.local, "operation.lock")));
      const request = h.saved().control.ledger.at(-1).request, id = request.invocation.id;
      const parts = [...argv];
      parts[parts.length - 1] = options.input.slice(JSON.stringify(request).length)
        .replace(/^set -euo pipefail\n/, "").replace(/\n$/, "");
      const result = f.run(binary, parts, options.timeout);
      if (f.probes === (flags.exitOne ? 2 : 3)) {
        knobs.expire?.();
        knobs.finalFence?.();
      }
      return { ...result, stderr: `CORTEN_CONTROL ${id} ${"a".repeat(64)}\nCORTEN_RESULT ${id} ${result.status}\n` };
    },
    providerFactory: ({ createMode }) => Object.assign((argv, timeout, allowFail, expiry) => {
      assert.equal(createMode, null); launched.push(["provider", ...argv]);
      if (knobs.beforeFinalPending && argv[2] === "get" && f.probes === 2) knobs.beforeFinalPending();
      if (knobs.beforeIntent && argv[2] === "get" && f.probes === (flags.exitOne ? 2 : 3) && !h.saved().deletionIntentAt) knobs.beforeIntent();
      if (knobs.dispatchAccount && argv[0] === "account" && h.saved().deletionIntentAt) knobs.dispatchAccount();
      if (argv[0] === "account" && f.probes === 2) knobs.finalAccount?.();
      if (knobs.exactRead && argv[2] === "get" && h.saved().deletionIntentAt) knobs.exactRead();
      if (knobs.failExactRead && argv[2] === "get")
        return { status: 1, providerDiagnostic: { code: "get-http", httpStatus: 500 } };
      if (argv[2] === "delete") {
        assert.ok(Number.isSafeInteger(expiry) && Date.now() < expiry && expiry - Date.now() <= 60000);
        assert.ok(existsSync(join(h.local, "failed-native-host.json")));
        if (knobs.unsent) return { status: 1, stdout: "", stderr: "", deleteNotDispatched: true };
      }
      const result = f.run("doctl", argv, timeout, allowFail, expiry);
      if (argv[2] === "delete") knobs.afterDelete?.();
      return result;
    }, { close: async () => { knobs.close?.(); } }),
  };
  return { f, launched, knobs, deps,
    async preview() { assert.equal(await productionMain([...args, "--print-approval"], deps), 3); return approval; },
    retire: (approved) => productionMain([...args, "--approve-reviewed-merged-ready", approved.approvalSha256], deps) };
}

const probeCodeTest = `
import ast, contextlib, hashlib, sys
from types import SimpleNamespace
source = sys.stdin.read()
compile(source, 'retirement probe', 'exec')
method = next(node for node in ast.parse(source).body if isinstance(node, ast.FunctionDef) and node.name == 'accounted_work')
def opened(path, flags):
    assert path == '/bench/repo/bench/client-heavy/work' and flags == 3
    return 42
def scan(fd):
    assert fd == 42
    return contextlib.nullcontext(entries)
os = SimpleNamespace(O_RDONLY=1, O_DIRECTORY=2, scandir=scan, close=lambda fd: None)
c = {'roots': ['/bench/campaign', '/bench/repo/bench/client-heavy/work/w78']}
exec(compile(ast.Module(body=[method], type_ignores=[]), 'work proof', 'exec'))
def entry(name, directory=True):
    def is_dir(*, follow_symlinks):
        assert follow_symlinks is False
        return directory
    return SimpleNamespace(name=name, is_dir=is_dir)
for entries, valid in [([], True), ([entry('w78')], True), ([entry('w78', False)], False),
        ([entry('w78'), entry('w78.compiler')], False), ([entry('.compiler-owner-leftover')], False)]:
    try:
        accounted_work()
    except AssertionError:
        assert not valid
    else:
        assert valid
first = source.index('# Read-only: this route')
last = source.index('# Both the captured paths', first)
archive = compile(source[first:last], 'archive proof', 'exec')
c.update(captureSha256='snapshot', fence={}, bounds={'compressed': 16}, archiveSha256=hashlib.sha256(b'original').hexdigest())
snapshot_sha = 'snapshot'
inventories = [[{'kind': 'f', 'metadata': [0, 0, 0, 1, 8]}]]
def consume(path, row, write):
    assert path == '/bench/results.tgz' and row is inventories[-1][0]
    write(payload)
for payload in [b'original', b'modified']:
    try:
        exec(archive)
    except AssertionError:
        assert payload == b'modified'
    else:
        assert payload == b'original'
`;

test("exit-one custody derives the old native digest without extra payload reads", async (t) => {
  const f = singleFixture(t, { exitOne: true }, "client-heavy");
  await f.preserveWrapper();
  const { h } = f, state = h.saved(), extracted = join(h.local, state.evidence);
  const campaignRoot = join(extracted, "campaign"), controlRoot = join(extracted, "control");
  const nativeRoot = join(campaignRoot, `${state.round}-0123456789abcdef`, "00-client-heavy-timing", "native");
  const path = join(nativeRoot, "failure.txt"), size = lstatSync(path).size;
  const expected = [treeHash(campaignRoot), treeHash(nativeRoot), treeHash(controlRoot)];
  for (const { pin, drift } of [{ pin: false }, { pin: true }, { pin: false, drift: true }]) {
    let member, bytes = 0, closes = 0;
    const { openSync, readSync, closeSync } = fs;
    const open = t.mock.method(fs, "openSync", function (file, ...args) {
      const fd = openSync(file, ...args);
      if (file === path) member = fd;
      return fd;
    });
    const read = t.mock.method(fs, "readSync", function (fd, ...args) {
      const count = readSync(fd, ...args);
      if (fd === member) bytes += count;
      return count;
    });
    const close = t.mock.method(fs, "closeSync", function (fd) {
      const watched = fd === member;
      const result = closeSync(fd);
      if (watched) {
        member = undefined;
        // Mark a change immediately after the independent manifest member read.
        if (++closes === 2 && drift) utimesSync(path, 946684800, 946684800);
      }
      return result;
    });
    syncBuiltinESMExports();
    const started = performance.now();
    let proof;
    try {
      const verify = () => verifyFailedExitOneCustody(h.local, state, { pin });
      if (drift) assert.throws(verify, /local handoff custody changed: extraction/);
      else { proof = verify(); proof.assertCustody(); }
    } finally {
      for (const mock of [open, read, close]) mock.mock.restore();
      syncBuiltinESMExports();
    }
    t.diagnostic(`pin=${pin} drift=${!!drift} native member=${size} B; read=${bytes} B in ${(performance.now() - started).toFixed(1)} ms`);
    if (proof) {
      assert.deepEqual([proof.hashes.campaign, proof.hashes.native, proof.hashes.control], expected);
      assert.equal(proof.hashes.empty, false);
    }
    // One pass for the wrapper and another for the separate collection manifest.
    assert.equal(bytes, 2 * size);
  }
});

test("exit-one custody retains the empty native directory digest", async (t) => {
  const f = singleFixture(t, { exitOne: true, emptyNative: true }, "client-heavy");
  await f.preserveWrapper();
  const { h } = f, state = h.saved();
  const { hashes, assertCustody } = verifyFailedExitOneCustody(h.local, state, { pin: true });
  assert.equal(hashes.native, digest("d\0\0"));
  assert.equal(hashes.empty, true);
  assertCustody();
});

test("exit-one retired custody replays the prior guardian but cannot authorize new custody", async (t) => {
  const helperSha256 = "bef1442e38eac8fa4b65d503a7d334ca2a005559a44e8cd49801cbf6a25e0924";
  const f = singleFixture(t, { exitOne: true, helperSha256 }, "client-heavy");
  await f.preserveWrapper();
  const { h } = f, state = h.saved();
  assert.throws(() => verifyFailedExitOneCustody(h.local, state), /original control source changed/);
  const retired = { ...state, status: "retired", deletionIntentAt: "2026-11-21T00:01:00.000Z",
    retirement: { kind: "native-failed", evidenceSha256: digest("synthetic retirement") } };
  const proof = verifyFailedExitOneCustody(h.local, retired, { pin: true });
  proof.assertCustody();
  assert.equal(proof.hashes.empty, false);
  const mixed = structuredClone(retired);
  mixed.control.ledger[0].request.helperSha256 = guardianSha256;
  assert.throws(() => verifyFailedExitOneCustody(h.local, mixed), /original bootstrap seal was not acknowledged/);
  retired.control.helperSha256 = "f".repeat(64);
  assert.throws(() => verifyFailedExitOneCustody(h.local, retired), /original control source changed/);
});

test("bound exit one needs new approval, and continuation waits for exact absence", async (t) => {
  const python = process.platform === "win32" ? "python" : "python3";
  const available = spawnSync(python, ["--version"], { timeout: 3000, windowsHide: true }).status === 0;
  if (!available) t.diagnostic("Python unavailable; generated probe source checks skipped");
  const checkProbe = available ? (script) => {
    const program = script.split("\n").slice(1, -1).join("\n");
    const r = spawnSync(python, ["-I", "-c", probeCodeTest], { input: program, encoding: "utf8", timeout: 5000, windowsHide: true });
    assert.equal(r.status, 0, r.stderr);
  } : undefined;
  const { f, preview, retire, knobs, launched } = await handoffFixture(t, { exitOne: true, collectFirst: true, deleteLost: true, checkProbe });
  const { h } = f, input = { repo: h.repo, inspect: () => assert.fail("retirement cannot replay native timing") };
  const continuation = dirname(f.root);
  const admit = () => continuationAdmission(continuation, "client-heavy", input);
  const report = () => verifyFleet({ root: f.root, round: f.measuredRound, commit: f.measured }, input);
  const original = readFileSync(h.statePath), extract = join(h.local, h.saved().evidence), originalTree = treeHash(extract);
  assert.equal(h.saved().validation, undefined);
  assert.equal(h.saved().deletionIntentAt, undefined);
  assert.deepEqual(readFileSync(join(h.local, "results.tgz")), f.wrapper);
  await assert.rejects(admit(), /requires confirmed absence/);
  const p = await preview();
  assert.equal(p.recovery.policy, "r78-client-heavy-sealed-exit-one-retirement-only");
  assert.equal(p.recovery.intent.launch, digest(readFileSync(f.intentPath)));
  assert.equal(p.reservationSha256, digest(original));
  assert.deepEqual(launched, []);
  await assert.rejects(retire(p), /acknowledgement lost/);
  assert.equal(h.saved().status, "retired");
  assert.equal(h.saved().destroyedAt, undefined);
  assert.equal((await report()).groups[0].outcome, "cleanup-pending");
  await assert.rejects(admit(), /requires confirmed absence/);
  await assert.rejects(retire(p), /explicit operator-approved exact action required/);
  const before = launched.length;
  knobs.failExactRead = true;
  await assert.rejects(retire(await preview()), /exact host observation failed/);
  assert.equal(h.saved().destroyedAt, undefined);
  knobs.failExactRead = false;
  assert.equal(await retire(await preview()), 1);
  assert.ok(launched.slice(before).every((row) => row[0] === "provider" && row.includes("get")));
  const saved = h.saved(), receipt = verifyFailedNativeRetirement(h.local, saved);
  assert.equal(receipt.schema, "benchmark-failed-native-retirement/v3");
  assert.equal(receipt.reservationSha256, digest(original));
  assert.equal(receipt.observation.proof.archiveSha256, saved.archiveSha256);
  assert.equal(saved.fullGroupQualified, false);
  assert.ok(saved.destroyedAt && ["validation", "exitCode", "collectedAt", "evidenceOutcome"].every(k => saved[k] === undefined));
  assert.equal(h.deletes, 1); assert.equal(h.creates, 0);
  assert.equal(f.probes, 2); assert.equal(f.downloads, 0);
  assert.deepEqual(readFileSync(join(h.local, "results.tgz")), f.wrapper);
  assert.equal(treeHash(extract), originalTree);
  assert.deepEqual(readFileSync(join(h.local, "failed-native-reservation.json")), original);
  assert.equal((await report()).groups[0].outcome, "native-failed-retired");
  const retry = await admit();
  assert.equal(retry.rows.find(r => r.group === "client-heavy").retryable, true);
  const mixed = await continuationAdmission(continuation, "mixed-production", input);
  assert.equal(mixed.subject.exitOneRetirements.length, 1);
  assert.deepEqual(mixed.subject.exitOneRetirements, retry.subject.exitOneRetirements);
  const after = await inspectContinuation(continuation, input);
  assert.ok(after.report.eligibleToRun.includes("client-heavy"));
  assert.equal(after.report.publishableBaseline, false);
});

const browserMeasuredSource = (file, current) => file !== "bench/workloads/registry.mjs" ? current : current
  .replace("No matched cross-framework save-to-reload harness exists; see the separate Watchlist diagnostic.",
    "No save-to-browser-reload harness exists; retained implementation requirement, not measured evidence.")
  .replace('  { id: "watchlist-save-to-reload", entry: "bench/fullstack/watchlist-reload.mjs", scope: "corten-only" },\n', "")
  .replace('// Separate from retainedFamilies (including its historical wording), which is\n'
    + '// serialized verbatim into official workload plans and receipts.\n'
    + 'export const standaloneDiagnostics = freeze([\n'
    + '  { id: "paired-save-to-reload", entry: "bench/fullstack/paired-reload.mjs", apps: ["corten", "nextjs"] },\n'
    + ']);\n\n', "");

test("r175 sealed Browser exit one retires without qualifying and is bound at continuation", async (t) => {
  const { f, preview, retire, knobs, launched } = await handoffFixture(t, {
    exitOne: true, browserExitOne: true, measuredSource: browserMeasuredSource, deleteLost: true,
  });
  const { h } = f, root = dirname(f.root), deps = { repo: h.repo, inspect: () => assert.fail("no native timing replay") };
  const admit = (group) => continuationAdmission(root, group, deps);
  const approval = await preview();
  assert.equal(approval.recovery.policy, "r175-fullstack-browser-sealed-exit-one-retirement-only");
  assert.equal(approval.recovery.intent.launch, digest(readFileSync(f.intentPath)));
  assert.deepEqual(approval.recovery.roots, ["/bench/campaign", "/bench/repo/bench/fullstack-browser/work/w175", "/bench/control"]);
  assert.deepEqual(launched, []);
  await assert.rejects(admit("fullstack-browser"), /requires confirmed absence/);
  await assert.rejects(retire(approval), /acknowledgement lost/);
  assert.equal(h.saved().destroyedAt, undefined);
  await assert.rejects(admit("mixed-production"), /requires confirmed absence/);
  knobs.failExactRead = true;
  const absence = await preview(), before = launched.length;
  assert.equal(absence.recovery.operation, "reconcile-absence-only");
  await assert.rejects(retire(absence), /exact host observation failed/);
  assert.equal(h.saved().destroyedAt, undefined);
  knobs.failExactRead = false;
  assert.equal(await retire(await preview()), 1);
  assert.ok(launched.slice(before).every(row => row[0] === "provider" && !row.includes("delete")));
  const saved = h.saved();
  assert.ok(saved.destroyedAt && saved.fullGroupQualified === false);
  for (const key of ["validation", "exitCode", "collectedAt", "evidenceOutcome"]) assert.equal(saved[key], undefined);
  assert.equal(h.deletes, 1); assert.equal(h.creates, 0);
  assert.equal(f.probes, 2); assert.equal(f.downloads, 0);
  assert.deepEqual(readFileSync(join(h.local, "results.tgz")), f.wrapper);
  assert.equal((await verifyFleet({ root: f.root, round: f.measuredRound, commit: f.measured }, deps)).groups[0].outcome, "native-failed-retired");
  const browser = await admit("fullstack-browser"), mixed = await admit("mixed-production");
  assert.equal(browser.rows.find(r => r.group === "fullstack-browser").retryable, true);
  assert.equal(mixed.subject.exitOneRetirements.length, 1);
  assert.deepEqual(mixed.subject.exitOneRetirements, browser.subject.exitOneRetirements);
  const terminalPath = join(h.local, "monitor-terminal.json"), terminalBytes = readFileSync(terminalPath);
  const changeSeal = () => writeFileSync(terminalPath, JSON.stringify({ ...JSON.parse(terminalBytes), sealSha256: digest("different seal") }));
  changeSeal();
  try { await assert.rejects(admit("fullstack-browser"), /retirement is not verified/); }
  finally { writeFileSync(terminalPath, terminalBytes); }
  const marker = join(h.local, saved.evidence, "exit-code"), markerBytes = readFileSync(marker);
  writeFileSync(marker, "2\n");
  try {
    await assert.rejects(admit("fullstack-browser"), /retirement is not verified/);
    (await admit("mixed-production")).recheck();
  } finally { writeFileSync(marker, markerBytes); }
  // The retained payload can live offline. Launch admission for a different
  // group must neither open the archive nor walk the extraction.
  const payloads = [join(h.local, "results.tgz"), join(h.local, saved.evidence)];
  for (const path of payloads) renameSync(path, path + ".offline");
  try {
    const offline = await admit("mixed-production");
    assert.deepEqual(offline.subject.exitOneRetirements, mixed.subject.exitOneRetirements);
    offline.recheck();
    await assert.rejects(admit("fullstack-browser"), /ENOENT|retirement is not verified/);
    changeSeal();
    try {
      await assert.rejects(admit("mixed-production"), /retirement is not verified/);
      assert.throws(() => offline.recheck(), /retirement changed/);
    } finally { writeFileSync(terminalPath, terminalBytes); }
    const journal = join(h.local, "monitor-journal.jsonl"), journalBytes = readFileSync(journal);
    writeFileSync(journal, journalBytes.subarray(0, -1));
    try { await assert.rejects(admit("mixed-production"), /retirement is not verified/); }
    finally { writeFileSync(journal, journalBytes); }
    const receipt = join(h.local, "failed-native-host.json"), original = readFileSync(receipt);
    appendFileSync(receipt, "\n");
    try {
      await assert.rejects(admit("mixed-production"), /retirement is not verified/);
      assert.throws(() => offline.recheck(), /retirement changed/);
    } finally { writeFileSync(receipt, original); }
    const stage = join(h.local, "state.json.review-control.tmp");
    writeFileSync(stage, "");
    try {
      await assert.rejects(admit("mixed-production"), /retirement is not verified/);
      assert.throws(() => offline.recheck(), /retirement changed/);
    } finally { unlinkSync(stage); }
    const before = readFileSync(h.statePath), changed = JSON.parse(original);
    changed.fence.scriptSha256 = "e".repeat(64);
    const rebound = JSON.stringify(changed);
    writeFileSync(receipt, rebound);
    writeFileSync(h.statePath, JSON.stringify({ ...saved, retirement: { ...saved.retirement, evidenceSha256: digest(rebound) } }));
    try { await assert.rejects(admit("mixed-production"), /retirement is not verified/); }
    finally { writeFileSync(h.statePath, before); writeFileSync(receipt, original); }
    const rejected = (await verifyFleet({ root: f.root, round: f.measuredRound, commit: f.measured }, deps)).groups[0];
    assert.notEqual(rejected.outcome, "native-failed-retired");
  } finally {
    for (const path of payloads) renameSync(path + ".offline", path);
  }
});

test("an ordinary Browser retirement in an exit-one-capable slot is not an exit-one binding", async (t) => {
  const { f, preview, retire } = await handoffFixture(t, { browserExitOne: true });
  assert.equal(await retire(await preview()), 1);
  const { h } = f, saved = h.saved();
  assert.equal(verifyFailedNativeRetirement(h.local, saved).schema, "benchmark-failed-native-retirement/v2");
  const deps = { repo: h.repo, inspect: () => assert.fail("no native timing replay") };
  for (const path of [join(h.local, "results.tgz"), join(h.local, saved.evidence)]) renameSync(path, path + ".offline");
  const mixed = await continuationAdmission(dirname(f.root), "mixed-production", deps);
  assert.equal(mixed.subject.exitOneRetirements, undefined);
  assert.equal(mixed.subject.ordinaryScopedRetirements.length, 1);
  assert.equal(mixed.subject.ordinaryScopedRetirements[0].id, saved.id);
  mixed.recheck();
});

test("r175 sealed Browser refuses changed source, phase, exit or quiescence before DELETE", async (t) => {
  for (const [name, flags, error] of [
    ["unrelated registry change", { measuredSource: (file, source) => browserMeasuredSource(file, source)
      + (file.endsWith("/registry.mjs") ? "// unrelated edit\n" : "") }, /measured group layout or remote job differs/],
    ["changed job generator", { measuredSource: (file, source) => browserMeasuredSource(file, source)
      + (file.endsWith("/cloud-remote.mjs") ? "// unrelated edit\n" : "") }, /measured group layout or remote job differs/],
    ["wrong measured commit", { otherMeasuredCommit: "a".repeat(40) }, /measured group layout or remote job differs/],
    ["wrong round", { otherMeasuredRound: "r176" }, /measured group layout or remote job differs/],
    ["Client Heavy phase", { otherPhaseGroup: "client-heavy" }, /required evidence subtree missing/],
    ["wrapper succeeded", { rawExit: 0 }, /measured group layout or remote job differs/],
    ["Browser command succeeded", { commandExit: 0 }, /exit-one command journal/],
    ["second host observation refuses", { activeProof: true }, null],
  ]) await t.test(name, async (t) => {
    const { f, preview, retire, launched } = await handoffFixture(t, {
      exitOne: true, browserExitOne: true, measuredSource: browserMeasuredSource, ...flags,
    });
    if (error) {
      await assert.rejects(preview(), error);
      assert.deepEqual(launched, []);
    } else {
      await assert.rejects(retire(await preview()), /control process failed or uncertain; preserve state\/evidence\/host/);
      assert.equal(f.probes, 2);
    }
    assert.equal(f.h.saved().deletionIntentAt, undefined);
    assert.equal(f.h.deletes, 0);
  });
});

test("r191 sealed Browser retirement does not qualify the round", async (t) => {
  const { f, preview, retire, launched } = await handoffFixture(t, { exitOne: true, browserExitOne: true, r191ExitOne: true });
  const approval = await preview();
  assert.equal(approval.recovery.policy, "r191-fullstack-browser-sealed-exit-one-retirement-only");
  assert.equal(approval.recovery.operation, "observe-terminal-and-retire");
  assert.ok(approval.recovery.roots.includes("/bench/repo/bench/fullstack-browser/work/w191"));
  assert.deepEqual(launched, []);
  assert.equal(await retire(approval), 1);
  const saved = f.h.saved();
  assert.ok(saved.destroyedAt && saved.fullGroupQualified === false);
  for (const key of ["validation", "collectedAt", "evidenceOutcome"]) assert.equal(saved[key], undefined);
  assert.equal(f.h.deletes, 1);
  assert.equal(f.h.creates, 0);
  assert.deepEqual(readFileSync(join(f.h.local, "results.tgz")), f.wrapper);
});

test("r196 sealed Browser retirement applies to the exact measured commit only", async (t) => {
  const scope = { exitOne: true, browserExitOne: true, otherMeasuredRound: "r196" };
  const { f, preview, retire, launched } = await handoffFixture(t, {
    ...scope, otherMeasuredCommit: "dc8e204b97584b7bae75183cc4f0d3583e49f1e9",
  });
  const approval = await preview();
  assert.equal(approval.recovery.policy, "r196-fullstack-browser-sealed-exit-one-retirement-only");
  assert.equal(approval.recovery.operation, "observe-terminal-and-retire");
  assert.ok(approval.recovery.roots.includes("/bench/repo/bench/fullstack-browser/work/w196"));
  assert.deepEqual(launched, []);
  assert.equal(await retire(approval), 1);
  const saved = f.h.saved();
  assert.ok(saved.destroyedAt && saved.fullGroupQualified === false);
  assert.equal(saved.validation, undefined);
  assert.equal(f.h.deletes, 1);
  assert.equal(f.h.creates, 0);
  assert.deepEqual(readFileSync(join(f.h.local, "results.tgz")), f.wrapper);

  const wrong = await handoffFixture(t, { ...scope, otherMeasuredCommit: "a".repeat(40) });
  assert.equal(failedExitOneScope(wrong.f.h.saved()), undefined);
  await assert.rejects(wrong.preview(), { code: "ENOENT", path: join(wrong.f.h.local, "failed-native-capture.json") });
  assert.deepEqual(wrong.launched, []);
  assert.equal(wrong.f.h.deletes, 0);
});

test("r191 production preview checks the exact audited Live source delta", async (t) => {
  const git = (...args) => execFileSync("git", args, { cwd: new URL("../..", import.meta.url), encoding: "utf8", windowsHide: true });
  if (git("rev-parse", "--is-shallow-repository").trim() === "true") return t.skip("requires full benchmark history");
  const paths = ["registry.mjs", "cloud-contract.mjs", "cloud-remote.mjs"].map(name => `bench/workloads/${name}`);
  const original = new Map(paths.map(path => [path, git("show", `${browserR191Commit}:${path}`)]));
  const audited = new Map(paths.map(path => [path, git("show", `b03bd8e3bf80291c4869f72d6a9493d0476eedf5:${path}`)]));
  for (const path of paths) assert.notEqual(original.get(path), audited.get(path));
  const compatible = paths.every(path => {
    const loaded = readFileSync(new URL(`../../${path}`, import.meta.url), "utf8").replaceAll("\r\n", "\n");
    return loaded === original.get(path) || loaded === audited.get(path);
  });
  const { f, preview, launched, knobs } = await handoffFixture(t, { exitOne: true, browserExitOne: true, r191ExitOne: true,
    measuredSource: (path, current) => original.get(path) ?? current });
  if (compatible) {
    assert.equal((await preview()).recovery.operation, "observe-terminal-and-retire");
    knobs.sourceDrift = true;
  }
  // A later job-source change must refuse rather than inheriting this exception.
  await assert.rejects(preview(), /measured group layout or remote job differs/);
  assert.deepEqual(launched, []);
  assert.equal(f.h.saved().deletionIntentAt, undefined);
});

test("r191 refuses a successful command, unrelated remote source edit, or wrong round before provider access", async (t) => {
  for (const [name, flags, error] of [
    ["successful command", { commandExit: 0 }, /exit-one command journal/],
    ["unrelated source", { measuredSource: (file, current) => file.endsWith("/cloud-remote.mjs") ? current + "\n// other\n" : current },
      /measured group layout or remote job differs/],
    ["wrong round", { otherMeasuredRound: "r192" }, /handoff|failed-native/],
  ]) await t.test(name, async (t) => {
    const { f, preview, launched } = await handoffFixture(t, { exitOne: true, browserExitOne: true, r191ExitOne: true, ...flags });
    await assert.rejects(preview(), error);
    assert.deepEqual(launched, []);
    assert.equal(f.h.saved().deletionIntentAt, undefined);
  });
});

test("only pinned Browser attempts replay a sealed sample journal larger than the small-file limit", async (t) => {
  for (const round of ["r175", "r191", "r78"]) await t.test(round, async (t) => {
    const browserExitOne = round !== "r78";
    const { preview, launched } = await handoffFixture(t, {
      exitOne: true, browserExitOne, r191ExitOne: round === "r191",
      ...(round === "r175" ? { measuredSource: browserMeasuredSource } : {}),
      editHost(host) {
        const [opening, live, closing] = host["samples.jsonl"];
        const padding = "x".repeat(1024 * 1024);
        host["samples.jsonl"] = [opening,
          ...Array.from({ length: 17 }, (_, i) => ({ ...live, at: i + 1, padding })), { ...closing, at: 18 }];
        host["terminal.json"].samples = host["samples.jsonl"].length;
      },
    });
    if (browserExitOne) assert.equal((await preview()).recovery.operation, "observe-terminal-and-retire");
    else await assert.rejects(preview(), /exit-one command journal/);
    assert.deepEqual(launched, []);
  });
});

test("exit-one preview refuses unsafe saved scopes before provider access", async (t) => {
  for (const [name, flags, refusal] of [
    ["successful raw exit", { rawExit: 0 }, /failed-native-capture/], ["unknown raw exit", { rawExit: 3 }, /failed-native-capture/],
    ["native validated", { lateSealFailure: true }, /intrinsically failed/], ["pending root", { pending: true }, /pending native output/],
    ["unaccounted journal root", { foreignPath: "bench/client-heavy/work/foreign" }, /exit-one command journal/],
    ["incomplete campaign", { noManifest: true }, /collection-manifest/],
    ["wrong registered host", { foreignHostname: true }, /registered host differs/],
    ["unbound known hosts", { legacyKey: true }, /no launch-established host key/],
    ["unbound native exit", { noNativeExitLog: true }, /source-bound final native-entry failure/],
  ]) await t.test(name, async (t) => {
    const { f, preview, launched } = await handoffFixture(t, { exitOne: true, ...flags });
    await assert.rejects(preview(), refusal);
    assert.deepEqual(launched, []);
    assert.equal(f.h.deletes, 0); assert.equal(f.h.creates, 0);
  });
  for (const lock of ["operation.lock", "stream-recovery.lock", "audit-delivery.lock", "create-recheck.lock", "../.groups-launch.lock",
    "../../.fleet-operation.lock", "../../../.continuation-operation.lock"]) await t.test(lock, async (t) => {
    const { f, preview, launched } = await handoffFixture(t, { exitOne: true });
    writeFileSync(join(f.h.local, lock), "foreign-live-or-retained\n");
    await assert.rejects(preview(), /competing or retained custody/);
    assert.deepEqual(launched, []);
  });
});

test("exit-one rejects a rehashed incomplete or contradictory command journal before access", async (t) => {
  for (const [kind, edit] of [
    ["no authorization or start", (rows) => rows.splice(0, 3)],
    ["no command exit", (rows) => rows.splice(6, 1)],
    ["wrong invocation", (rows) => { rows[4][1].invocation = { command: "wrong" }; }],
    ["wrong starting PID", (rows) => { rows[5][1].pid++; }],
    ["unobserved exit", (rows) => { rows[6][1].terminal = false; }],
    ["contradictory exit", (rows) => { rows[6][1].success = true; }],
    ["clean exit contradicts sealed command observation", (rows) => { Object.assign(rows[6][1], { code: 0, success: true }); }],
  ]) await t.test(kind, async (t) => {
    const { f, preview, launched } = await handoffFixture(t, { exitOne: true, editJournal: edit });
    await assert.rejects(preview(), /exit-one command journal/);
    assert.deepEqual(launched, []);
    assert.equal(f.h.deletes, 0);
  });
});

test("exit-one refuses rehashed missing or contradictory host lifetime observations before access", async (t) => {
  for (const [kind, editHost] of [
    ["no binding", host => { delete host["binding.json"]; }],
    ["no samples", host => { delete host["samples.jsonl"]; }],
    ["unrelated boot", host => { host["terminal.json"].bootId = "f".repeat(36); }],
    ["missing leader start identity", host => { delete host["binding.json"].leaderIdentity; }],
    ["wrong leader start ticks", host => { host["binding.json"].leaderIdentity.startTicks = "9999"; }],
    ["no observed leader", host => { host["samples.jsonl"][1].groups[0].files["cgroup.procs"] = "2001\n"; }],
    ["leader record outside the command", host => {
      const [key] = host["samples.jsonl"][1].processes;
      const record = host[`processes/${key}.json`]; delete host[`processes/${key}.json`];
      record.cgroup = "0::/other\n";
      const changed = processRecordKey(record);
      host["samples.jsonl"][1].processes[0] = changed; host[`processes/${changed}.json`] = record;
    }],
    ["non-leader record under a stale identity key", host => {
      const sample = host["samples.jsonl"][1], path = host["binding.json"].path;
      const stat = (ticks) => "2001 (node) S " + [...Array(18).fill("0"), ticks].join(" ");
      const record = { stat: stat("2345"), cgroup: `0::${path}\n` };
      const key = processRecordKey(record);
      sample.groups[0].files["cgroup.procs"] += "2001\n"; sample.processes.push(key);
      host[`processes/${key}.json`] = { ...record, stat: stat("4321") };
    }],
    ["unrelated sample cgroup", host => { host["samples.jsonl"][1].groups[0].path += "-other"; }],
    ["leader listed in two cgroups", host => {
      const sample = host["samples.jsonl"][1], duplicate = structuredClone(sample.groups[0]);
      duplicate.path += "/other"; sample.groups.push(duplicate);
    }],
    ["malformed reference after a valid leader", host => {
      host["samples.jsonl"][1].processes.push("../terminal");
    }],
  ]) await t.test(kind, async (t) => {
    const { f, preview, launched } = await handoffFixture(t, { exitOne: true, editHost });
    await assert.rejects(preview(), /exit-one command journal/);
    assert.deepEqual(launched, []);
    assert.equal(f.h.deletes, 0);
  });
});

test("exit-one accepts repeated references to the same process across samples", async (t) => {
  const { preview, launched } = await handoffFixture(t, { exitOne: true, editHost(host) {
    const samples = host["samples.jsonl"];
    samples.splice(2, 0, { ...structuredClone(samples[1]), at: 2 });
    samples[3].at = 3;
    host["terminal.json"].samples = 4;
  } });
  assert.equal((await preview()).recovery.operation, "observe-terminal-and-retire");
  assert.deepEqual(launched, []);
});

test("exit-one retains the operation lock when custody changes after DELETE dispatch", async (t) => {
  for (const mode of ["exact 404", "GET throws", "DELETE throws", "absence-only collect"]) await t.test(mode, async (t) => {
    const { f, preview, retire, knobs, launched } = await handoffFixture(t,
      { exitOne: true, deleteLost: mode === "absence-only collect" });
    const { h } = f;
    if (mode === "absence-only collect") await assert.rejects(retire(await preview()), /acknowledgement lost/);
    const approved = await preview(), before = launched.length;
    let ownedLock;
    const drift = () => {
      ownedLock = readFileSync(join(h.local, "operation.lock"));
      appendFileSync(join(h.local, "results.tgz"), "drift");
      if (mode.endsWith("throws")) throw new Error("synthetic provider call threw");
    };
    if (mode === "DELETE throws") knobs.afterDelete = drift;
    else knobs.exactRead = drift;
    await assert.rejects(retire(approved), /local exit-one custody changed|synthetic provider call threw/);
    assert.equal(h.deletes, 1);
    assert.ok(h.saved().deletionIntentAt);
    assert.equal(h.saved().destroyedAt, undefined);
    assert.deepEqual(readFileSync(join(h.local, "operation.lock")), ownedLock);
    if (mode === "absence-only collect")
      assert.ok(launched.slice(before).every((row) => row[0] === "provider" && row.includes("get")));
  });
});

test("exit-one retains custody when evidence changes during provider close", async (t) => {
  for (const mode of ["normal DELETE", "absence-only", "uncertain DELETE", "unsent DELETE"]) await t.test(mode, async (t) => {
    const { f, preview, retire, knobs, launched } = await handoffFixture(t,
      { exitOne: true, deleteLost: mode === "uncertain DELETE" || mode === "absence-only" });
    const { h } = f, lock = join(h.local, "operation.lock");
    if (mode === "absence-only") await assert.rejects(retire(await preview()), /acknowledgement lost/);
    const approved = await preview(), before = launched.length;
    if (mode === "unsent DELETE") knobs.unsent = true;
    let held, destroyedAtDuringClose;
    knobs.close = () => {
      delete knobs.close;
      held = readFileSync(lock);
      const saved = h.saved();
      destroyedAtDuringClose = saved.destroyedAt;
      const path = mode === "absence-only" ? join(saved.evidence, "run.log")
        : mode === "uncertain DELETE" ? "failed-native-host.json" : "results.tgz";
      appendFileSync(join(h.local, path), "close-time drift");
    };
    await assert.rejects(retire(approved), mode === "uncertain DELETE" ? /exit-one receipt replaced/ : /custody changed/);
    assert.ok(held);
    assert.equal(destroyedAtDuringClose, undefined);
    assert.equal(h.saved().destroyedAt, undefined);
    assert.equal(h.deletes, mode === "unsent DELETE" ? 0 : 1);
    assert.equal(!!h.saved().deletionIntentAt, mode !== "unsent DELETE");
    assert.deepEqual(readFileSync(lock), held);
    if (mode === "absence-only")
      assert.ok(launched.slice(before).every(row => row[0] === "provider" && row.includes("get")));
    await assert.rejects(preview(), /competing or retained custody/);
  });
});

test("exit-one preflight expiry and positively unsent DELETE require a fresh approval and fence", async (t) => {
  for (const mode of ["preflight expiry", "dispatch-boundary expiry", "worker unsent"]) await t.test(mode, async (t) => {
    const { f, preview, retire, knobs } = await handoffFixture(t, { exitOne: true });
    const { h } = f, first = await preview(), now = Date.now;
    if (mode === "preflight expiry") {
      let count = 0;
      knobs.finalAccount = () => { if (++count === 3) Date.now = () => now() + 60000; };
    } else if (mode === "dispatch-boundary expiry") knobs.afterIntent = () => { Date.now = () => now() + 60000; };
    else knobs.unsent = true;
    try { await assert.rejects(retire(first), mode === "preflight expiry" ? /retirement proof expired/ : /DELETE not dispatched/); }
    finally { Date.now = now; knobs.finalAccount = undefined; knobs.unsent = false; }
    assert.equal(f.probes, 2);
    assert.equal(h.deletes, 0);
    assert.equal(h.saved().status, "running");
    assert.equal(h.saved().deletionIntentAt, undefined);
    assert.equal(existsSync(join(h.local, "failed-native-host.json")), false);
    assert.equal(existsSync(join(h.local, "failed-native-reservation.json")), false);
    const history = readdirSync(h.local).filter((name) => name.startsWith("failed-native-unsent-"));
    assert.equal(history.length, mode === "preflight expiry" ? 0 : 2);
    if (history.length) {
      const name = history.find((name) => /^failed-native-unsent-[a-f0-9]{64}\.json$/.test(name));
      const bytes = readFileSync(join(h.local, name)), hash = digest(bytes);
      assert.equal(name, "failed-native-unsent-" + hash + ".json");
      assert.equal(digest(readFileSync(join(h.local, "failed-native-unsent-reservation-" + hash + ".json"))),
        JSON.parse(bytes).reservationSha256);
    }
    const next = await preview();
    assert.equal(next.recovery.operation, "observe-terminal-and-retire");
    assert.notEqual(next.approvalSha256, first.approvalSha256);
    await assert.rejects(retire(first), /explicit operator-approved exact action required/);
    assert.equal(await retire(next), 1);
    assert.equal(f.probes, 4);
    assert.equal(h.deletes, 1);
    assert.deepEqual(readFileSync(join(h.local, "results.tgz")), f.wrapper);
    assert.equal(verifyFailedNativeRetirement(h.local, h.saved()).schema, "benchmark-failed-native-retirement/v3");
  });
});

test("a torn exit-one withdrawal of a positively unsent DELETE leaves its own stage, keeps the intent and the lock, and refuses", async (t) => {
  const { f, preview, retire, knobs } = await handoffFixture(t, { exitOne: true });
  const { h } = f, lock = join(h.local, "operation.lock");
  knobs.unsent = true;
  // The first exclusive state stage written after the intent's (the withdrawal's) is torn.
  const fds = new Set(); let intentWritten = false, torn = false;
  t.mock.method(fs, "openSync", ((original) => (file, flags, ...rest) => {
    const fd = original(file, flags, ...rest);
    if (!torn && flags === "wx" && /^state\.json\..*tmp$/.test(basename(String(file)))) fds.add(fd);
    return fd;
  })(fs.openSync));
  t.mock.method(fs, "writeFileSync", ((original) => (target, data, ...rest) => {
    if (!fds.has(target)) return original(target, data, ...rest);
    fds.delete(target);
    if (String(data).includes('"deletionIntentAt"')) intentWritten = true;
    else if (intentWritten && !torn) { torn = true; fs.writeSync(target, Buffer.from(data).subarray(0, 80)); throw new Error("injected torn write"); }
    return original(target, data, ...rest);
  })(fs.writeFileSync));
  syncBuiltinESMExports();
  t.after(() => { fs.openSync.mock?.restore(); fs.writeFileSync.mock?.restore(); syncBuiltinESMExports(); });
  await assert.rejects(retire(await preview()), /injected torn write/);
  fs.openSync.mock.restore(); fs.writeFileSync.mock.restore(); syncBuiltinESMExports(); knobs.unsent = false;
  assert.ok(torn); assert.equal(h.deletes, 0);
  // The intent stays, and the withdrawal's custody (the lock) is preserved: fail closed.
  const saved = h.saved();
  assert.equal(saved.status, "retired"); assert.ok(saved.deletionIntentAt); assert.ok(existsSync(lock));
  assert.equal(existsSync(join(h.local, "state.json.tmp")), false);
  const stages = readdirSync(h.local).filter((name) => /^state\.json\..*tmp$/.test(name));
  assert.equal(stages.length, 1); assert.match(stages[0], /^state\.json\.delete-unsent-[a-f0-9]{32}\.tmp$/);
  const tornBytes = readFileSync(join(h.local, stages[0]));
  assert.equal(tornBytes.length, 80);
  await assert.rejects(preview(), /competing or retained custody/);
  assert.equal(h.deletes, 0); assert.deepEqual(h.saved(), saved);
  assert.ok(readFileSync(join(h.local, stages[0])).equals(tornBytes));
});

function replaceTerminal(local, joint = true) {
  const sidecar = join(local, "monitor-terminal.json"), journal = join(local, "monitor-journal.jsonl");
  const terminal = JSON.parse(readFileSync(sidecar)), frames = readFileSync(journal, "utf8").trimEnd().split("\n");
  const frame = JSON.parse(frames.at(-1));
  assert.equal(frame.kind, "terminal");
  const changed = { campaign: terminal.campaign.slice(0, -16) + "f".repeat(16), sealSha256: digest("changed terminal seal") };
  assert.notEqual(terminal.campaign, changed.campaign);
  writeFileSync(sidecar, JSON.stringify({ ...terminal, ...changed }));
  if (!joint) return;
  frames[frames.length - 1] = JSON.stringify({ ...frame, payload: { ...frame.payload, ...changed } });
  writeFileSync(journal, frames.join("\n") + "\n");
}

test("exit-one approval binds the jointly observed terminal campaign and seal", async (t) => {
  const { f, preview, retire, deps } = await handoffFixture(t, {
    exitOne: true, browserExitOne: true, measuredSource: browserMeasuredSource,
  });
  assert.equal(await retire(await preview()), 1);
  const { h } = f, root = dirname(f.root);
  const admit = (group) => continuationAdmission(root, group, { repo: h.repo, inspect: deps.inspect });
  const approved = await admit("mixed-production");
  const browserApproved = await admit("fullstack-browser");
  approved.recheck();
  browserApproved.recheck();
  replaceTerminal(h.local);
  const report = await verifyFleet({ root: f.root, round: f.measuredRound, commit: f.measured }, deps);
  assert.equal(report.groups[0].error, "group-evidence-invalid", "reporting must bind the archived terminal");
  assert.throws(() => browserApproved.recheck(), /retirement changed/);
  const payloads = [join(h.local, "results.tgz"), join(h.local, h.saved().evidence)];
  for (const path of payloads) renameSync(path, path + ".offline");
  const repeated = await admit("mixed-production");
  assert.notEqual(JSON.stringify(repeated.subject), JSON.stringify(approved.subject), "jointly changed terminal must invalidate approval");
  assert.throws(() => approved.recheck(), /retirement changed/);
});

test("Browser can retry after exit-one retirement with the prior payload offline", async (t) => {
  const { f, preview, retire, deps } = await handoffFixture(t, {
    exitOne: true, browserExitOne: true, measuredSource: browserMeasuredSource,
  });
  assert.equal(await retire(await preview()), 1);
  const { h } = f, root = dirname(f.root);
  const admit = () => continuationAdmission(root, "fullstack-browser", { repo: h.repo, inspect: deps.inspect });
  const approved = await admit();
  for (const path of [join(h.local, "results.tgz"), join(h.local, h.saved().evidence)])
    renameSync(path, path + ".offline");
  const offline = await admit();
  assert.deepEqual(offline.subject, approved.subject);
  offline.recheck();
  const report = await verifyFleet({ root: f.root, round: f.measuredRound, commit: f.measured }, deps);
  assert.equal(report.groups[0].error, "group-evidence-invalid", "strict reporting still requires the archive");
  replaceTerminal(h.local);
  assert.throws(() => offline.recheck(), /retirement changed/);
});

test("the production child refuses changed exit-one custody after the successor fleet intent", async (t) => {
  const r78Cases = ["same-group ordinary payload offline", "same-group ordinary terminal after approval", "same-group ordinary terminal after child intent",
    "same-group ordinary payload offline on another account", "same-group ordinary cross-account terminal after child intent",
    "receipt", "retained lock", "receipt after child intent", "same-group payload offline", "archive after child intent", "extraction after child intent", "missing binding", "none"];
  for (const [browserExitOne, cases] of [[false, r78Cases], [true, ["same-group payload offline", "archive after child intent", "missing binding", "restore unresolved slot after child intent", "none",
    "unrelated payload offline", "unrelated terminal after approval", "unrelated terminal after child intent",
    "unrelated ordinary payload offline", "unrelated ordinary renamed host", "Browser ordinary payload offline on another account",
    "unrelated ordinary payload offline on another account", "unrelated ordinary cross-account terminal after child intent",
    "unrelated ordinary operation lock after child intent", "unrelated ordinary sidecar after child intent",
    "unrelated ordinary terminal after child intent", "unrelated receipt after child intent", "unrelated state stage after child intent"]]])
    for (const changed of cases) await t.test(`${changed.startsWith("same-group ordinary ") ? "r37" : browserExitOne ? "r175" : "r78"}: ${changed}`, async (t) => {
    const ordinary = changed.includes(" ordinary ");
    const ownOrdinary = changed.startsWith("same-group ordinary ");
    const newUserId = /another account|cross-account/.test(changed) ? "synthetic-user-0002" : userId;
    const newAccountId = `user:${newUserId}`;
    const renamed = changed === "unrelated ordinary renamed host";
    const operationLock = changed === "unrelated ordinary operation lock after child intent";
    const { f, preview, retire, deps } = await handoffFixture(t, {
      exitOne: !ordinary, browserExitOne, ...(browserExitOne && !ordinary ? { measuredSource: browserMeasuredSource } : {}),
      ...(ownOrdinary ? { baseSlot: true, indexSha256: digest("[]") } : {}),
    });
    const { h, repairCommit } = f, continuation = dirname(f.root);
    const restoreSlot = changed === "restore unresolved slot after child intent", hidden = join(h.temp, "fixture-hidden-slot");
    if (restoreSlot) renameSync(f.root, hidden);
    else assert.equal(await retire(await preview()), 1);
    if (ownOrdinary) writeFileSync(join(continuation, "index.json"), "[]", { flag: "wx" });
    const unrelated = changed.startsWith("unrelated ");
    const stateStage = changed === "unrelated state stage after child intent";
    const changedTerminal = changed.includes("terminal after") || changed.includes("sidecar after");
    const payloadOffline = ordinary || stateStage || changedTerminal || changed.endsWith(" payload offline");
    const changedHistoricalPayload = /^(archive|extraction) after child intent$/.test(changed);
    const canCreate = changed === "none" || changedHistoricalPayload
      || payloadOffline && !renamed && !operationLock && !stateStage && !changedTerminal;
    if (payloadOffline) {
      const payloads = [join(h.local, "results.tgz"), join(h.local, h.saved().evidence)];
      for (const path of payloads) renameSync(path, path + ".offline");
    }
    const group = unrelated ? "mixed-production" : f.intent.subject.fleet.single.group, round = browserExitOne ? "r176" : "r79";
    const admitted = await continuationAdmission(continuation, group, { repo: h.repo, inspect: deps.inspect });
    const root = join(continuation, `${group}--${round}`);
    mkdirSync(join(root, group), { recursive: true });
    const manifest = fleetPlan({ round, commit: repairCommit, token: "b".repeat(16), sshKey: "42", provider: { accountId: newAccountId, context },
      tokens: { [group]: "2".repeat(16) } }, "2026-11-21T00:00:00.000Z", "sfo3", { stagedPlacement: true,
      single: { group, indexSha256: admitted.indexSha256, checkout: h.repo } });
    writeFileSync(join(root, `fleet-${round}.json`), JSON.stringify(manifest));
    const fleet = readFleet(root, round), options = fleetChildOptions(fleet, group, "detach");
    const integrations = { compiler: () => true, roleCheck: async () => [] };
    const plan = await productionPlan(options, { ...integrations, repo: h.repo, run: async (bin, args) => deps.spawn(bin, args) });
    if (changed === "missing binding") delete admitted.subject.exitOneRetirements;
    const subject = { ...f.intent.subject, controllerCommit: repairCommit, stateRoot: root, requestedRoot: root, round,
      admission: { ...f.intent.subject.admission, firstGroup: group },
      manifestSha256: fleet.manifestSha256, fleet: manifest, continuation: admitted.subject,
      jobs: [{ group, outcome: "planned", missing: [], options, subject: plan.subject, approvalSha256: plan.approvalSha256 }] };
    const approvalSha256 = digest(JSON.stringify(subject));
    writeFileSync(join(root, "launch-intent.json"), JSON.stringify({ ...f.intent, subject, approvalSha256 }));
    writeFileSync(join(root, ".fleet-operation.lock"), JSON.stringify({ pid: process.pid, approvalSha256 }));
    writeFileSync(join(continuation, ".continuation-operation.lock"), JSON.stringify({ pid: process.pid, group }));
    if (changedTerminal && changed.endsWith("after approval")) replaceTerminal(h.local);
    let creates = 0, afterCatalog = 0;
    const statePath = join(options.stateDir, `groups-${round}`, "state.json");
    let changedAfterIntent = false, intentChecks = 0;
    function interrupted() {
      // For the matching terminal rewrite, wait for the transport checkpoint
      // after the controller's synchronous post-intent check.
      if (changed.endsWith("after child intent") && !changedAfterIntent && existsSync(statePath)
          && JSON.parse(readFileSync(statePath)).createIntentAt && ++intentChecks >= (changedTerminal ? 2 : 1)) {
        changedAfterIntent = true;
        if (changedTerminal) replaceTerminal(h.local, !changed.includes("sidecar after"));
        else if (restoreSlot) renameSync(hidden, f.root);
        else if (operationLock) writeFileSync(join(h.local, "operation.lock"), JSON.stringify({ pid: process.pid }));
        else if (stateStage) writeFileSync(join(h.local, "state.json.review-control.tmp"), "", { flag: "wx" });
        else {
          const path = changed.includes("receipt") ? "failed-native-host.json"
            : changed.startsWith("archive") ? "results.tgz" : join(h.saved().evidence, "run.log");
          appendFileSync(join(h.local, path), "\n");
        }
      }
      return false;
    }
    const calls = [];
    const providerFactory = () => Object.assign((argv) => {
      calls.push(argv);
      if (argv[0] === "account") {
        if (afterCatalog && ++afterCatalog === 3) {
          if (changed === "receipt") appendFileSync(join(h.local, "failed-native-host.json"), "\n");
          if (changed === "retained lock") writeFileSync(join(h.local, "audit-delivery.lock"), "retained");
        }
        return { status: 0, stdout: JSON.stringify({ uuid: newUserId, droplet_limit: 20 }) };
      }
      if (argv[2] === "list") return { status: 0, stdout: renamed || newUserId !== userId
        ? JSON.stringify([{ id: Number(h.saved().id), name: "renamed-untagged", tags: [] }]) : "[]" };
      if (argv[1] === "placement") { afterCatalog = 1; return { status: 0, stdout: JSON.stringify(syntheticPlacement()) }; }
      assert.equal(argv[2], "create");
      creates++; throw new Error("synthetic POST reached");
    }, { close: async () => {} });
    await assert.rejects(productionMain([round, "--state-dir", options.stateDir, "--detach", "--commit", repairCommit,
      "--ssh-key", "42", "--account-id", newAccountId, "--context", context, "--group", group, "--fleet", fleet.path,
      "--approve-reviewed-merged-ready", plan.approvalSha256], { ...deps, ...integrations, interrupted, providerFactory }),
    changedTerminal ? (error) => {
      assert.equal(creates, 0, "jointly changed terminal must never reach POST");
      assert.match(error.message, changedAfterIntent ? /local custody or cancellation refused create before dispatch/
        : /(?:exit-one|scoped native) retirement changed/);
      return true;
    } : renamed ? /historical host not proved absent/ : canCreate ? /synthetic POST reached/
      : changed.endsWith("after child intent") ? /local custody or cancellation refused create before dispatch/
      : /exit-one retirement.*(?:changed or holds custody|not bound)/);
    if (!renamed) assert.ok(afterCatalog >= 3, JSON.stringify(calls));
    assert.equal(creates, Number(canCreate));
    assert.equal(changedAfterIntent, changed.endsWith("after child intent"));
    const state = JSON.parse(readFileSync(statePath));
    if (canCreate) assert.ok(state.createIntentAt, "unknown create outcome keeps its intent");
    else assert.equal(state.createIntentAt, undefined);
    assert.equal(state.status, canCreate ? "creating" : "reserved");
  });
});

test("exit-one retirement refuses foreign allocation, remote drift and local replacement", async (t) => {
  for (const [name, flags, error] of [
    ["archive digest", { alterProof: (p) => { p.archiveSha256 = digest("foreign"); } }, /original remote archive differs/],
    ["control root", { alterProof: (p) => { p.roots[2].treeSha256 = digest("foreign"); } }, /live control root differs/],
    ["unpreserved output", { alterProof: (p) => { p.roots[1] = { path: p.roots[1].path, present: false }; } }, /unpreserved live native output/],
    ["fresh fence metadata", { alterProof: (p, probe) => { if (probe === 2) p.metadataSha256 = digest("changed"); } }, /proof changed/],
    ["active unit", { activeProof: true }, /control process failed/],
    ["wrong provider account", { accountId: "different-account" }, /provider account identity changed/],
    ["foreign exact allocation", {}, /owned droplet|ownership tag/],
    ["distinct extraction from the same bound archive", {}, /archive|extraction/],
  ]) await t.test(name, async (t) => {
    const { f, preview, retire } = await handoffFixture(t, { exitOne: true, ...flags });
    const { h } = f, extract = join(h.local, h.saved().evidence);
    if (name === "foreign exact allocation") h.hosts([{ ...h.host(), name: h.saved().name, tags: ["foreign"] }]);
    if (name === "distinct extraction from the same bound archive") {
      const path = join(extract, "run.log"), changed = readFileSync(path);
      changed[0] ^= 1; writeFileSync(path, changed);
      h.change(s => { s.evidenceSha256 = treeHash(extract); });
    }
    await assert.rejects(retire(await preview()), error);
    assert.equal(h.saved().deletionIntentAt, undefined);
    assert.equal(h.deletes, 0); assert.equal(h.creates, 0);
  });
  const { f, preview, retire, knobs, launched } = await handoffFixture(t, { exitOne: true });
  const { h } = f, approved = await preview();
  let held;
  knobs.afterIntent = () => {
    held = readFileSync(join(h.local, "operation.lock"));
    appendFileSync(join(h.local, h.saved().evidence, "run.log"), "late change");
  };
  await assert.rejects(retire(approved), /extraction/);
  assert.ok(h.saved().deletionIntentAt && !h.saved().destroyedAt);
  assert.equal(h.deletes, 0); assert.equal(h.creates, 0);
  assert.deepEqual(readFileSync(join(h.local, "operation.lock")), held);
  const calls = launched.length;
  await assert.rejects(preview(), /competing or retained custody/);
  assert.equal(launched.length, calls);
});

test("approved handoff retirement reuses an exact ordinary capture and reconciles only exact absence", async (t) => {
  const { f, preview, retire, knobs, launched } = await handoffFixture(t, { deleteLost: true });
  const { h } = f, held = ["results.tgz", "failed-native-results.tgz", "failed-native-reservation.json", "failed-native-capture.json"]
    .map(name => [join(h.local, name), readFileSync(join(h.local, name))]);
  assert.equal(f.probes, 1); assert.equal(f.downloads, 1); assert.equal(h.deletes, 0);
  const p = await preview();
  assert.equal(p.controllerCommit, f.repairCommit);
  assert.equal(p.recovery.captureControllerCommit, commit);
  assert.equal(p.recovery.captureSha256, digest(held.at(-1)[1]));
  assert.deepEqual(p.recovery.provider, { accountId, context });
  assert.equal(p.recovery.hostId, h.saved().id);
  assert.deepEqual(launched, []);
  await assert.rejects(retire(p), /acknowledgement lost/);
  const saved = h.saved(), receipt = verifyFailedNativeRetirement(h.local, saved);
  assert.equal(receipt.handoff.controllerCommit, f.repairCommit);
  assert.equal(receipt.handoff.captureSha256, p.recovery.captureSha256);
  assert.equal(receipt.handoff.launchIntentSha256, p.recovery.intent.launch);
  assert.equal(receipt.capture.controllerCommit, commit);
  assert.equal(saved.status, "retired"); assert.equal(saved.destroyedAt, undefined);
  assert.equal(saved.fullGroupQualified, false);
  assert.ok(["validation", "exitCode", "collectedAt", "evidenceOutcome"].every(k => saved[k] === undefined));
  assert.equal(f.probes, 3); assert.equal(f.downloads, 1); assert.equal(h.deletes, 1);
  for (const [path, bytes] of held) assert.deepEqual(readFileSync(path), bytes);
  const calls = launched.length;
  knobs.failExactRead = true;
  await assert.rejects(retire(await preview()), /exact host observation failed/);
  assert.equal(h.saved().destroyedAt, undefined);
  knobs.failExactRead = false;
  assert.equal(await retire(await preview()), 1);
  assert.ok(!existsSync(join(h.local, "operation.lock")));
  const reconciliation = launched.slice(calls);
  assert.ok(reconciliation.some(([, a, b, c, id]) => a === "compute" && b === "droplet" && c === "get" && id === saved.id));
  assert.ok(reconciliation.every(([binary, a, b, c]) => binary === "provider" && (a === "account" && b === "get" || a === "compute" && b === "droplet" && c === "get")));
  assert.ok(h.saved().destroyedAt); assert.equal(h.deletes, 1); assert.equal(f.probes, 3);
  const fleet = await verifyFleet({ root: f.root, round, commit },
    { inspect: () => assert.fail("handoff retirement is not a benchmark result") });
  assert.equal(fleet.error, undefined);
  assert.equal(fleet.groups[0].outcome, "native-failed-retired"); assert.equal(fleet.publishableBaseline, false);
  const receiptPath = join(h.local, "failed-native-host.json"), bytes = readFileSync(receiptPath), finalState = h.saved();
  for (const tamper of [proof => { proof.capture.scriptSha256 = "e".repeat(64); },
    proof => { proof.rehash.scriptSha256 = "e".repeat(64); }, proof => { proof.scriptSha256 = "e".repeat(64); }]) {
    const proof = JSON.parse(bytes); tamper(proof);
    const changed = JSON.stringify(proof);
    writeFileSync(receiptPath, changed);
    assert.throws(() => verifyFailedNativeRetirement(h.local, { ...finalState,
      retirement: { ...finalState.retirement, evidenceSha256: digest(changed) } }), /capture|script/);
  }
  writeFileSync(receiptPath, bytes);
  writeFileSync(f.intentPath, readFileSync(f.intentPath, "utf8") + "\n");
  assert.throws(() => verifyFailedNativeRetirement(h.local, finalState), /handoff launch intent changed/);
});

test("handoff approval refuses missing, mismatched or mutated capture evidence before host access", async (t) => {
  const { f, preview, retire, launched } = await handoffFixture(t);
  const { h } = f, approval = await preview();
  for (const [name, error] of [
    ["failed-native-reservation.json", /failed-native-reservation/],
    ["failed-native-capture.json", /failed-native-capture/],
  ]) {
    const path = join(h.local, name), bytes = readFileSync(path);
    unlinkSync(path);
    await assert.rejects(preview(), error);
    writeFileSync(path, bytes);
  }
  const path = join(h.local, "failed-native-capture.json"), bytes = readFileSync(path);
  for (const [key, value, error] of [
    ["controllerCommit", f.repairCommit, /capture must come from the measured controller/],
    ["scriptSha256", "e".repeat(64), /original handoff capture script changed/],
  ]) {
    writeFileSync(path, JSON.stringify({ ...JSON.parse(bytes), [key]: value }));
    await assert.rejects(preview(), error);
  }
  writeFileSync(path, Buffer.concat([bytes, Buffer.from("\n")]));
  await assert.rejects(retire(approval), /operator-approved exact action/);
  writeFileSync(path, bytes);
  for (const [name, error] of [["results.tgz", /original failed archive changed/],
    ["failed-native-results.tgz", /custody archive changed/]]) {
    const archivePath = join(h.local, name), original = readFileSync(archivePath);
    unlinkSync(archivePath);
    await assert.rejects(retire(approval), { code: "ENOENT" });
    writeFileSync(archivePath, "synthetic tamper");
    await assert.rejects(retire(approval), error);
    writeFileSync(archivePath, original);
  }
  assert.deepEqual(launched, []);
  assert.equal(h.saved().deletionIntentAt, undefined); assert.equal(f.probes, 1); assert.equal(f.downloads, 1);
});

test("handoff refuses retained locks, foreclosure, unmerged source and locked approval drift", async (t) => {
  const { f, knobs, preview, retire, launched } = await handoffFixture(t);
  const { h } = f, approval = await preview();
  for (const path of [join(h.local, "operation.lock"), join(h.local, "stream-recovery.lock"), join(h.local, "audit-delivery.lock"),
    join(h.base, ".groups-launch.lock"), join(f.root, ".fleet-operation.lock"),
    join(dirname(f.root), ".continuation-operation.lock")]) {
    writeFileSync(path, retainedOperation);
    await assert.rejects(retire(approval), /competing or retained custody/);
    assert.equal(readFileSync(path, "utf8"), retainedOperation);
    unlinkSync(path);
  }
  for (const name of ["monitor-invalid.json", "state.json.revoked-dead.tmp", "failed-native-host.json"]) {
    const path = join(h.local, name);
    writeFileSync(path, "{}");
    await assert.rejects(preview(), /foreclosed|unsettled/);
    unlinkSync(path);
  }
  knobs.sourceDrift = true;
  await assert.rejects(retire(approval), /measured group layout or remote job differs/);
  knobs.sourceDrift = false; knobs.unmerged = true;
  await assert.rejects(retire(approval), /control process failed/);
  knobs.unmerged = false; knobs.lockedDrift = true;
  await assert.rejects(retire(approval), /locked action changed after approval/);
  assert.deepEqual(launched, []);
  assert.equal(h.saved().deletionIntentAt, undefined); assert.equal(h.deletes, 0);
});

test("handoff refuses changed remote custody, a busy guest, or an expired final proof without DELETE", async (t) => {
  const changed = await handoffFixture(t, { rehashDrift: true });
  await assert.rejects(changed.retire(await changed.preview()), /predelete custody differs/);
  assert.equal(changed.f.probes, 2); assert.equal(changed.f.h.deletes, 0);
  assert.equal(changed.f.h.saved().deletionIntentAt, undefined);
  const busy = await handoffFixture(t, { busyFence: true });
  await assert.rejects(busy.retire(await busy.preview()), /control process failed/);
  assert.equal(busy.f.probes, 3); assert.equal(busy.f.h.deletes, 0);
  assert.equal(busy.f.h.saved().deletionIntentAt, undefined);
  const expiry = await handoffFixture(t);
  const approved = await expiry.preview(), realNow = Date.now;
  let offset = 0;
  const clock = t.mock.method(Date, "now", () => realNow() + offset);
  expiry.knobs.expire = () => { offset = 60001; };
  try { await assert.rejects(expiry.retire(approved), /current retirement proof expired/); }
  finally { clock.mock.restore(); }
  assert.equal(expiry.f.probes, 3); assert.equal(expiry.f.h.deletes, 0);
  assert.equal(expiry.f.h.saved().deletionIntentAt, undefined);
});

test("handoff refuses a byte-only capture change during the final fence before intent", async (t) => {
  const { f, knobs, preview, retire } = await handoffFixture(t);
  const { h } = f, path = join(h.local, "failed-native-capture.json"), approved = await preview();
  const changed = Buffer.concat([readFileSync(path), Buffer.from("\n")]);
  knobs.finalFence = () => appendFileSync(path, "\n");
  const error = await retire(approved).catch(e => e);
  assert.equal(h.deletes, 0);
  assert.equal(h.saved().deletionIntentAt, undefined);
  assert.ok(!existsSync(join(h.local, "failed-native-host.json")));
  assert.deepEqual(readFileSync(path), changed);
  assert.equal(f.probes, 3);
  assert.match(error?.message ?? "", /approved original handoff capture changed/);
});

test("handoff refuses to overwrite unexpected state at final SSH acknowledgement", async (t) => {
  for (const kind of ["bad-json", "byte-drift", "missing", "unreadable", "same-byte replacement"]) await t.test(kind, async (t) => {
    const { f, knobs, preview, retire } = await handoffFixture(t);
    const { h } = f, path = h.statePath, approved = await preview();
    const moved = join(h.temp, "prior-pending-state");
    let expected, changedInode;
    knobs.finalFence = () => {
      const pending = readFileSync(path);
      assert.equal(JSON.parse(pending).control.ledger.at(-1).localTerminal, false);
      if (kind === "bad-json") writeFileSync(path, expected = Buffer.from("{"));
      else if (kind === "byte-drift") {
        expected = Buffer.concat([pending, Buffer.from("\n")]);
        appendFileSync(path, "\n");
      }
      else {
        renameSync(path, moved);
        if (kind === "unreadable") mkdirSync(path);
        if (kind === "same-byte replacement") {
          writeFileSync(path, expected = pending, { flag: "wx" });
          changedInode = lstatSync(path, { bigint: true }).ino;
          assert.notEqual(changedInode, lstatSync(moved, { bigint: true }).ino);
        }
      }
    };
    const error = await retire(approved).catch(e => e);
    assert.equal(f.probes, 3);
    assert.equal(h.deletes, 0);
    if (kind === "missing") assert.ok(!existsSync(path));
    else if (kind === "unreadable") assert.ok(lstatSync(path).isDirectory());
    else assert.deepEqual(readFileSync(path), expected);
    if (changedInode !== undefined) assert.equal(lstatSync(path, { bigint: true }).ino, changedInode);
    assert.ok(!existsSync(`${path}.tmp`), "must refuse before staging the acknowledgement");
    assert.ok(!existsSync(join(h.local, "failed-native-host.json")));
    assert.ok(existsSync(join(h.local, "operation.lock")), "keep custody of the unacknowledged command");
    assert.match(error?.message ?? "", /handoff reservation changed or unreadable/);
  });
});

test("handoff refuses state drift before writing the final SSH pending row", async (t) => {
  const { f, knobs, preview, retire } = await handoffFixture(t);
  const { h } = f, path = h.statePath, approved = await preview();
  let expected;
  knobs.beforeFinalPending = () => {
    delete knobs.beforeFinalPending;
    const settled = readFileSync(path);
    assert.equal(JSON.parse(settled).control.ledger.at(-1).localTerminal, true);
    expected = Buffer.concat([settled, Buffer.from("\n")]);
    appendFileSync(path, "\n");
  };
  const error = await retire(approved).catch(e => e);
  assert.deepEqual({ probes: f.probes, deletes: h.deletes }, { probes: 2, deletes: 0 });
  assert.deepEqual(readFileSync(path), expected);
  assert.ok(!existsSync(`${path}.tmp`));
  assert.ok(!existsSync(join(h.local, "failed-native-host.json")));
  assert.ok(existsSync(join(h.local, "operation.lock")));
  assert.match(error?.message ?? "", /handoff reservation changed or unreadable/);
});

test("handoff refuses a same-byte state replacement at intent, dispatch or absence settlement", async (t) => {
  for (const phase of ["intent", "dispatch", "acknowledged DELETE", "lost-ack retry"]) await t.test(phase, async (t) => {
    const lost = phase === "lost-ack retry";
    const { f, knobs, preview, retire } = await handoffFixture(t, { deleteLost: lost });
    const { h } = f, path = h.statePath, moved = join(h.temp, "prior-state");
    const beforeIntent = phase === "intent", beforeDispatch = phase === "dispatch";
    if (lost) await assert.rejects(retire(await preview()), /acknowledgement lost/);
    const approved = await preview();
    let expected, inode;
    const hook = beforeIntent ? "beforeIntent" : beforeDispatch ? "dispatchAccount" : "exactRead";
    const replace = () => {
      expected = readFileSync(path);
      renameSync(path, moved);
      writeFileSync(path, expected, { flag: "wx" });
      inode = lstatSync(path, { bigint: true }).ino;
      assert.notEqual(inode, lstatSync(moved, { bigint: true }).ino);
    };
    knobs[hook] = () => {
      delete knobs[hook];
      // Cross the account-return checkpoint and change the file after the
      // preliminary dispatch check, just before production worker dispatch.
      if (beforeDispatch) setImmediate(() => setImmediate(() => setImmediate(replace)));
      else replace();
    };
    const error = await retire(approved).catch(e => e);
    assert.equal(f.probes, 3);
    assert.equal(h.deletes, beforeIntent || beforeDispatch ? 0 : 1);
    assert.equal(h.saved().destroyedAt, undefined);
    assert.equal(!!h.saved().deletionIntentAt, !beforeIntent);
    assert.deepEqual(readFileSync(path), expected);
    assert.equal(lstatSync(path, { bigint: true }).ino, inode);
    assert.ok(!existsSync(`${path}.tmp`));
    assert.ok(existsSync(join(h.local, "operation.lock")));
    assert.match(error?.message ?? "", /handoff reservation changed or unreadable/);
  });
});

test("handoff refuses a same-byte operation lock replacement during the final fence and preserves it", async (t) => {
  const { f, knobs, preview, retire } = await handoffFixture(t);
  const { h } = f, path = join(h.local, "operation.lock"), moved = join(h.temp, "moved-operation-lock"), approved = await preview();
  let replacement;
  knobs.finalFence = () => {
    renameSync(path, moved);
    writeFileSync(path, readFileSync(moved), { flag: "wx" });
    replacement = lstatSync(path, { bigint: true });
    assert.notEqual(replacement.ino, lstatSync(moved, { bigint: true }).ino);
  };
  const error = await retire(approved).catch(e => e);
  assert.deepEqual({ deletes: h.deletes, intent: !!h.saved().deletionIntentAt, replacementKept: existsSync(path) },
    { deletes: 0, intent: false, replacementKept: true });
  assert.ok(!existsSync(join(h.local, "failed-native-host.json")));
  assert.equal(lstatSync(path, { bigint: true }).ino, replacement.ino);
  assert.deepEqual(readFileSync(path), readFileSync(moved));
  assert.equal(f.probes, 3);
  assert.match(error?.message ?? "", /handoff operation lock changed/);
});

test("handoff refuses capture drift across the last production dispatch checkpoint", async (t) => {
  const { f, knobs, preview, retire } = await handoffFixture(t);
  const { h } = f, path = join(h.local, "failed-native-capture.json"), approved = await preview();
  knobs.dispatchAccount = () => {
    delete knobs.dispatchAccount;
    // The account-return checkpoint crosses two turns. Mutate in the next
    // turn, after the controller's local check but before worker dispatch.
    setImmediate(() => setImmediate(() => setImmediate(() => appendFileSync(path, "\n"))));
  };
  await assert.rejects(retire(approved), /approved original handoff capture changed/);
  assert.equal(h.deletes, 0);
  assert.ok(h.saved().deletionIntentAt, "the already written intent is retained");
  assert.equal(h.saved().destroyedAt, undefined);
  assert.equal(f.probes, 3);
});

test("handoff refuses a custody archive append during the final account check", async (t) => {
  const { f, knobs, preview, retire } = await handoffFixture(t);
  const { h } = f, path = join(h.local, "failed-native-results.tgz"), approved = await preview();
  knobs.dispatchAccount = () => {
    delete knobs.dispatchAccount;
    appendFileSync(path, "x");
  };
  const error = await retire(approved).catch(e => e);
  assert.deepEqual({ deletes: h.deletes, destroyed: !!h.saved().destroyedAt }, { deletes: 0, destroyed: false });
  assert.ok(h.saved().deletionIntentAt);
  assert.match(error?.message ?? "", /local handoff custody changed/);
});

test("handoff refuses same-length writes, same-byte replacements and metadata drift in verified local custody", async (t) => {
  const flip = (path) => {
    const bytes = readFileSync(path);
    bytes[0] ^= 1;
    writeFileSync(path, bytes);
    assert.equal(lstatSync(path).size, bytes.length);
  };
  for (const kind of ["custody archive same length", "custody archive replacement", "original archive metadata", "reservation preimage replacement",
    "original extraction same length", "custody extraction same length"]) await t.test(kind, async (t) => {
    const { f, knobs, preview, retire } = await handoffFixture(t);
    const { h } = f, approved = await preview();
    const capture = JSON.parse(readFileSync(join(h.local, "failed-native-capture.json")));
    const change = () => {
      if (kind === "custody archive same length") {
        flip(join(h.local, "failed-native-results.tgz"));
      } else if (kind === "original archive metadata") {
        const path = join(h.local, "results.tgz"), mtime = lstatSync(path).mtimeMs;
        utimesSync(path, new Date(), new Date(mtime - 120000));
      } else if (kind === "original extraction same length") {
        flip(join(h.local, h.saved().evidence, "campaign", campaign, "plan.json"));
      } else if (kind === "custody extraction same length") {
        flip(join(h.local, capture.evidence, "campaign", "root-1", "failure.txt"));
      } else {
        const path = join(h.local, kind === "custody archive replacement" ? "failed-native-results.tgz" : "failed-native-reservation.json");
        const moved = join(h.temp, "replaced-evidence");
        renameSync(path, moved);
        writeFileSync(path, readFileSync(moved), { flag: "wx" });
        assert.notEqual(lstatSync(path, { bigint: true }).ino, lstatSync(moved, { bigint: true }).ino);
      }
    };
    if (kind === "original extraction same length") knobs.finalFence = change;
    else {
      knobs.dispatchAccount = () => {
        delete knobs.dispatchAccount;
        // Change after the controller's preliminary dispatch check.
        setImmediate(() => setImmediate(() => setImmediate(change)));
      };
    }
    await assert.rejects(retire(approved), /local handoff custody changed/);
    assert.equal(h.deletes, 0);
    assert.equal(h.saved().destroyedAt, undefined);
    assert.equal(!!h.saved().deletionIntentAt, kind !== "original extraction same length");
    assert.equal(existsSync(join(h.local, "failed-native-host.json")), kind !== "original extraction same length");
  });
});

test("handoff lost-ack retry refuses a capture append during exact absence", async (t) => {
  const { f, knobs, preview, retire } = await handoffFixture(t, { deleteLost: true });
  const { h } = f, path = join(h.local, "failed-native-capture.json");
  await assert.rejects(retire(await preview()), /acknowledgement lost/);
  const approved = await preview();
  knobs.exactRead = () => {
    delete knobs.exactRead;
    appendFileSync(path, "\n");
  };
  const error = await retire(approved).catch(e => e);
  assert.deepEqual({ deletes: h.deletes, destroyed: !!h.saved().destroyedAt }, { deletes: 1, destroyed: false });
  assert.match(error?.message ?? "", /approved original handoff capture changed/);
});

test("handoff acknowledged DELETE records exact absence only with the receipt and custody intact", async (t) => {
  for (const change of [undefined, "failed-native-host.json", "failed-native-results.tgz"]) await t.test(change ?? "intact", async (t) => {
    const { f, knobs, preview, retire } = await handoffFixture(t);
    const { h } = f, approved = await preview();
    if (change) {
      knobs.exactRead = () => {
        delete knobs.exactRead;
        appendFileSync(join(h.local, change), "\n");
      };
      await assert.rejects(retire(approved), /failed-native retirement receipt changed|local handoff custody changed/);
    } else {
      assert.equal(await retire(approved), 1);
      assert.ok(!existsSync(join(h.local, "operation.lock")));
    }
    assert.equal(!!h.saved().destroyedAt, change === undefined);
    assert.equal(h.deletes, 1);
    assert.equal(f.probes, 3);
    assert.equal(f.downloads, 1);
  });
});

test("handoff teardown preserves a lock replaced during provider settlement", async (t) => {
  const { f, knobs, preview, retire } = await handoffFixture(t, { busyFence: true });
  const { h } = f, path = join(h.local, "operation.lock"), moved = join(h.temp, "settling-operation-lock"), approved = await preview();
  const replacement = "synthetic replacement lock\n";
  knobs.close = () => {
    delete knobs.close;
    renameSync(path, moved);
    writeFileSync(path, replacement, { flag: "wx" });
  };
  await assert.rejects(retire(approved), /handoff operation lock changed/);
  assert.equal(h.deletes, 0);
  assert.equal(h.saved().deletionIntentAt, undefined);
  assert.equal(readFileSync(path, "utf8"), replacement);
  assert.ok(existsSync(moved));
});

test("handoff teardown retains custody when settled state becomes unavailable", async (t) => {
  for (const deleteLost of [false, true]) await t.test(deleteLost ? "absence reconciliation" : "first retirement", async (t) => {
    const { f, knobs, preview, retire } = await handoffFixture(t, { deleteLost });
    const { h } = f, saved = join(h.temp, "settled-state.json");
    if (deleteLost) await assert.rejects(retire(await preview()), /acknowledgement lost/);
    const approved = await preview();
    let settled = false;
    knobs.close = () => {
      delete knobs.close;
      assert.ok(h.saved().destroyedAt);
      settled = true;
      renameSync(h.statePath, saved);
    };
    await assert.rejects(retire(approved), /handoff reservation changed or unreadable; preserve custody/);
    assert.ok(settled);
    assert.ok(existsSync(join(h.local, "operation.lock")));
    assert.ok(!existsSync(h.statePath));
    assert.ok(existsSync(saved));
    assert.equal(h.deletes, 1);
  });
});

test("preplan preview binds preserved wrapper, measured registry and consumed single-child intent", async (t) => {
  const f = await preplanFixture(t);
  await assert.rejects(f.preview());
  await f.preserveWrapper();
  const plan = await f.preview(), { recovery, reservationSha256 } = plan.subject;
  assert.deepEqual(plan.missing, []);
  assert.equal(recovery.policy, "grouped-preplan-failure-custody-only");
  assert.equal(reservationSha256, digest(readFileSync(f.h.statePath)));
  assert.equal(recovery.preservedReservationSha256, reservationSha256);
  assert.equal(recovery.archiveSha256, digest(f.wrapper));
  assert.equal(recovery.intent.launch, digest(readFileSync(f.intentPath)));
  await assert.rejects(f.preview(true), /measured group layout or remote job differs/);
  writeFileSync(f.intentPath, JSON.stringify({ ...f.intent, approvalSha256: "0".repeat(64) }));
  await assert.rejects(f.preview(), /fleet-intent-changed/);
  writeFileSync(f.intentPath, JSON.stringify(f.intent) + "\n");
  await assert.rejects(f.retire(plan), /locked action changed after approval/);
  assert.deepEqual(f.h.calls, []);
});

test("explicit preplan retirement preserves the preimage and reconciles a lost delete acknowledgement by exact GET only", async (t) => {
  const f = await preplanFixture(t, { deleteLost: true });
  await f.preserveWrapper();
  const plan = await f.preview(), preimage = readFileSync(f.h.statePath);
  await assert.rejects(f.retire(plan, { bootId: "foreign-boot" }), /locked recovery approval changed/);
  const preserved = join(f.h.local, "failed-native-reservation.json");
  const unbound = Buffer.concat([preimage, Buffer.from("\n")]);
  writeFileSync(preserved, unbound, { flag: "wx" });
  await assert.rejects(f.retire(plan), /locked action changed after approval/);
  await assert.rejects(f.retire(await f.preview()), /settled first custody probe refusal/);
  assert.deepEqual(readFileSync(preserved), unbound);
  unlinkSync(preserved);
  assert.deepEqual(f.h.calls, []);
  await assert.rejects(f.retire(plan), /acknowledgement lost/);
  const s = f.h.saved(), proof = verifyFailedNativeRetirement(f.h.local, s);
  assert.equal(proof.capture.scope, "grouped-preplan");
  assert.equal(proof.capture.controllerCommit, plan.subject.controllerCommit);
  assert.equal(proof.capture.reservationSha256, digest(preimage));
  assert.deepEqual(readFileSync(preserved), preimage);
  assert.deepEqual(readFileSync(join(f.h.local, "results.tgz")), f.wrapper);
  assert.deepEqual(readFileSync(join(f.h.local, "failed-native-results.tgz")), f.custody);
  assert.equal(s.status, "retired"); assert.equal(s.destroyedAt, undefined);
  assert.equal(s.fullGroupQualified, false);
  assert.equal(f.probes, 3); assert.equal(f.downloads, 1); assert.equal(f.h.deletes, 1);
  const calls = f.h.calls.length;
  assert.equal(await f.retire(await f.preview()), 1);
  const getOnly = f.h.calls.slice(calls);
  assert.ok(getOnly.some(([binary, area, name, action, id]) => binary === "doctl" && area === "compute" && name === "droplet" && action === "get" && id === s.id));
  assert.ok(getOnly.every(([binary, area, name, action]) => binary === "doctl" && (area === "account" && name === "get" || area === "compute" && name === "droplet" && action === "get")));
  assert.ok(f.h.saved().destroyedAt); assert.equal(f.h.deletes, 1);
  assert.equal(readFileSync(join(f.h.local, "operation.lock"), "utf8"), retainedOperation);
  assert.equal(readFileSync(join(f.h.base, ".groups-launch.lock"), "utf8"), retainedLaunch);
  assert.ok(!existsSync(join(f.h.local, "stream-recovery.lock")));
});

test("explicit preplan recovery preserves a live original owner or an uncertain provider lock", async (t) => {
  const f = await preplanFixture(t, { deleteLost: true, uncertainDelete: true });
  await f.preserveWrapper();
  const operation = join(f.h.local, "operation.lock"), launch = join(f.h.base, ".groups-launch.lock");
  writeFileSync(operation, JSON.stringify({ ...JSON.parse(retainedOperation), pid: process.pid }));
  writeFileSync(launch, JSON.stringify({ pid: process.pid, round }));
  await assert.rejects(f.preview(), /original monitor owner is still live or uncertain/);
  assert.deepEqual(f.h.calls, []);
  writeFileSync(operation, retainedOperation); writeFileSync(launch, retainedLaunch);
  await assert.rejects(f.retire(await f.preview()), { controlUncertain: true });
  assert.equal(f.h.saved().status, "retired");
  assert.equal(f.h.saved().destroyedAt, undefined);
  const lock = join(f.h.local, "stream-recovery.lock"), lockBytes = readFileSync(lock), calls = f.h.calls.length;
  await assert.rejects(f.retire(await f.preview()), { code: "EEXIST" });
  assert.equal(f.h.calls.length, calls);
  assert.equal(f.h.deletes, 1);
  assert.deepEqual(readFileSync(lock), lockBytes);
});

test("preplan retirement can reapprove a settled first-probe refusal without adopting partial custody", async (t) => {
  const f = await preplanFixture(t, { refuseFirstProbe: true });
  await f.preserveWrapper();
  const prior = readFileSync(f.h.statePath), initial = await f.preview();
  const original = join(f.h.local, "failed-native-reservation.json"), capture = join(f.h.local, "failed-native-capture.json");
  await assert.rejects(f.retire(initial), /preplan custody probe refused/);
  const refused = readFileSync(f.h.statePath), last = f.h.saved().control.ledger.at(-1);
  assert.equal(last.localTerminal, true); assert.equal(last.code, 1);
  assert.deepEqual(readFileSync(original), prior);
  assert.ok(!existsSync(capture));
  assert.equal(f.probes, 1); assert.equal(f.downloads, 0); assert.equal(f.h.deletes, 0);
  await assert.rejects(f.retire(initial), /locked action changed after approval/);
  const retry = await f.preview();
  assert.notEqual(retry.approvalSha256, initial.approvalSha256);
  assert.equal(retry.subject.reservationSha256, digest(refused));
  assert.equal(retry.subject.recovery.preservedReservationSha256, digest(prior));

  f.h.change(s => {
    const start = s.control.ledger[0].request.invocation;
    start.deadlineMs++;
    s.control.ledger[1].request.seal[0].sha256 = digest(JSON.stringify(start));
  });
  await assert.rejects(f.retire(await f.preview()), /original measured reservation changed/);
  for (const alter of [row => { row.request.invocation.requestSha256 = "e".repeat(64); }, row => { row.code = 0; }]) {
    writeFileSync(f.h.statePath, refused);
    f.h.change(s => alter(s.control.ledger.at(-1)));
    await assert.rejects(f.retire(await f.preview()), /settled first custody probe refusal/);
  }
  writeFileSync(f.h.statePath, refused);
  const partial = join(f.h.local, "failed-native-results.tgz.synced");
  writeFileSync(partial, "unexplained partial capture", { flag: "wx" });
  await assert.rejects(f.retire(retry), /unrecorded custody retained/);
  assert.equal(readFileSync(partial, "utf8"), "unexplained partial capture");
  unlinkSync(partial);
  assert.equal(f.probes, 1); assert.equal(f.downloads, 0); assert.equal(f.h.deletes, 0);
  assert.equal(await f.retire(retry), 1);
  assert.deepEqual(readFileSync(original), prior);
  assert.equal(JSON.parse(readFileSync(capture)).launchIntentSha256, retry.subject.recovery.intent.launch);
  assert.equal(f.probes, 4); assert.equal(f.downloads, 1); assert.equal(f.h.deletes, 1);
});

for (const group of ["fullstack-browser", "json-api"]) {
  test(`ordinary collection retires ${group} only after wrapper and complete failed native custody`, async (t) => {
    const f = fixture(t, group);
    const abandoned = join(f.h.local, "state.json.tmp");
    if (group === "fullstack-browser") writeFileSync(abandoned, "abandoned pre-revocation state", { flag: "wx" });
    assert.equal(await f.task().collect(), 1);
    const s = f.h.saved();
    assert.equal(s.status, "retired"); assert.equal(s.retirement.kind, "native-failed"); assert.ok(s.destroyedAt);
    assert.equal(s.fullGroupQualified, false);
    for (const key of ["validation", "exitCode", "collectedAt", "evidenceOutcome"]) assert.equal(s[key], undefined);
    assert.deepEqual(readFileSync(join(f.h.local, "results.tgz")), f.wrapper);
    assert.deepEqual(readFileSync(join(f.h.local, "failed-native-results.tgz")), f.custody);
    const proof = verifyFailedNativeRetirement(f.h.local, s);
    assert.deepEqual(proof.capture.observation.roots, f.roots);
    assert.ok(f.deleteExpiry > Date.now());
    assert.equal(f.probes, 3); assert.equal(f.downloads, 1); assert.equal(f.h.deletes, 1);
    assert.equal(await f.task().collect(), 1);
    assert.equal(f.probes, 3); assert.equal(f.h.deletes, 1);
    assert.equal(readFileSync(f.sibling, "utf8"), "sibling stays locked");
    if (group === "fullstack-browser") {
      assert.equal(readFileSync(abandoned, "utf8"), "abandoned pre-revocation state");
      assert.equal(readFileSync(join(f.h.local, "operation.lock"), "utf8"), retainedOperation);
      assert.equal(readFileSync(join(f.h.base, ".groups-launch.lock"), "utf8"), retainedLaunch);
    }
  });
}

test("live unit, foreign native output, corrupt custody and failed final fence refuse deletion", async (t) => {
  const active = fixture(t, "fullstack-browser", { active: true });
  assert.equal(await active.task().collect(), 3);
  assert.ok(!existsSync(join(active.h.local, "results.tgz"))); assert.equal(active.probes, 0);
  const foreign = fixture(t, "fullstack-browser", { foreignLock: true });
  await assert.rejects(foreign.task().collect(), /retained launch lock differs/);
  assert.deepEqual(foreign.h.calls, []);
  for (const [flags, probes, error] of [[{ foreignPath: "bench/json-api/results/j12" }, 0, /unaccounted pending native output/],
    [{ corruptCustody: true }, 1, /digest|hash/], [{ busyFence: true }, 3, /control process failed; host preserved/]]) {
    const f = fixture(t, "fullstack-browser", flags);
    await assert.rejects(f.task().collect(), error);
    assert.equal(f.probes, probes);
    assert.equal(f.h.deletes, 0); assert.equal(f.h.saved().deletionIntentAt, undefined);
    assert.ok(existsSync(join(f.h.local, "results.tgz")));
  }
});

test("uncertain delete reconciles by exact ID without another delete or SSH", async (t) => {
  const f = fixture(t, "json-api", { deleteLost: true, deleteUnconfirmed: true });
  await assert.rejects(f.task().collect(), /acknowledgement lost/);
  assert.equal(f.h.saved().retirement.kind, "native-failed"); assert.equal(f.h.saved().destroyedAt, undefined);
  const start = f.h.calls.length;
  await assert.rejects(f.task().collect(), /deletion not confirmed/);
  assert.equal(f.h.saved().destroyedAt, undefined); assert.equal(f.h.deletes, 1);
  f.h.hosts([]); // An exact authenticated 404, not a second DELETE, settles this fixture.
  assert.equal(await f.task().collect(), 1);
  assert.equal(f.h.deletes, 1); assert.equal(f.probes, 3);
  const calls = f.h.calls.slice(start);
  assert.ok(calls.some(([bin, a, b, c, id]) => bin === "doctl" && a === "compute" && b === "droplet" && c === "get" && id === "123"));
  assert.ok(calls.every(([bin]) => bin === "doctl"));
});

test("an old or replaced key or a foreign registration cannot authorize failed custody or DELETE", async (t) => {
  for (const [flags, reason] of [[{ replaceKey: true }, /saved host key differs from launch/],
    [{ legacyKey: true }, /no launch-established host key/], [{ foreignHostname: true }, /registered host differs/]]) {
    const f = fixture(t, "fullstack-browser", flags), state = readFileSync(f.h.statePath);
    await assert.rejects(f.task().collect(), reason);
    assert.deepEqual(readFileSync(f.h.statePath), state);
    assert.deepEqual(f.h.calls, []);
    assert.equal(f.probes, 0); assert.equal(f.h.deletes, 0);
  }
});

test("a late stream-seal failure retains native-validated data as custody only", async (t) => {
  const f = fixture(t, "fullstack-browser", { lateSealFailure: true });
  assert.equal(await f.task().collect(), 3);
  assert.equal(await f.task().collect(), 3);
  assert.deepEqual(readFileSync(join(f.h.local, "results.tgz")), f.wrapper);
  assert.deepEqual(readFileSync(join(f.h.local, "failed-native-results.tgz")), f.custody);
  assert.ok(existsSync(join(f.h.local, "failed-native-capture.json")));
  assert.ok(!existsSync(join(f.h.local, "failed-native-host.json")));
  assert.equal(f.probes, 1); assert.equal(f.downloads, 1); assert.equal(f.h.deletes, 0);
  const s = f.h.saved();
  assert.equal(s.status, "running"); assert.equal(s.fullGroupQualified, false);
  for (const key of ["retirement", "deletionIntentAt", "validation", "exitCode", "collectedAt", "evidenceOutcome"])
    assert.equal(s[key], undefined);
});

test("an indexed sealed retry checks the exact dead batch lock with payloads offline", async (t) => {
  const group = "json-api", f = fixture(t, group, { fleetLayout: true });
  assert.equal(await f.task().collect(), 1);
  const s = f.h.saved(), local = f.h.local, receipt = verifyFailedNativeRetirement(local, s);
  const continuation = join(f.h.temp, "next-group"), lock = join(f.root, ".fleet-operation.lock");
  mkdirSync(continuation);
  writeFileSync(join(continuation, "index.json"), JSON.stringify([{ root: f.root, checkout: f.h.repo, round, commit, archives: {} }]));
  for (const name of ["results.tgz", s.evidence, "failed-native-results.tgz", receipt.capture.evidence])
    renameSync(join(local, name), join(local, name + ".offline"));
  const dead = JSON.stringify({ pid: retiredPid, approvalSha256: "5".repeat(64) });
  writeFileSync(lock, dead, { flag: "wx" });
  const admit = () => continuationAdmission(continuation, group, { repo: f.h.repo });
  const admission = await admit(), binding = admission.subject.ordinaryScopedRetirements[0];
  assert.match(binding.terminalSha256, /^[a-f0-9]{64}$/);
  admission.recheck();
  recheckOrdinaryScopedRetirement(continuation, binding, admission.subject.indexedCustody);
  const assertLockChanged = () => assert.throws(
    () => recheckOrdinaryScopedRetirement(continuation, binding, admission.subject.indexedCustody), /retirement changed or holds custody/);
  writeFileSync(lock, JSON.stringify({ pid: process.pid, approvalSha256: "5".repeat(64) }));
  assertLockChanged();
  await assert.rejects(admit(), /active batch/);
  unlinkSync(lock);
  assertLockChanged();
  writeFileSync(lock, dead);
  replaceTerminal(local);
  assert.throws(() => admission.recheck(), /terminal observation differs/);
});

test("fleet verification reads retired custody behind settled root and child locks, not live owners or collectors", async (t) => {
  const group = "fullstack-browser", f = fixture(t, group, { fleetLayout: true, deleteLost: true });
  const batchLock = join(f.root, ".fleet-operation.lock");
  const batchOwner = (pid) => `${JSON.stringify({ pid, approvalSha256: "5".repeat(64) }, null, 2)}\n`;
  writeFileSync(batchLock, batchOwner(retiredPid));
  const verify = async () => {
    const before = treeHash(f.root);
    const report = await verifyFleet({ root: f.root, round, commit }, { inspect: () => assert.fail("retirement must not replay native data") });
    assert.equal(treeHash(f.root), before);
    assert.equal(report.publishableBaseline, false); assert.equal(report.status, "incomplete");
    assert.equal(report.error, undefined);
    assert.equal(report.fleetLock, "retained");
    assert.equal(readGroup(readFleet(f.root, round), group).outcome, "busy", "mutating fleet paths still see retained locks");
    return report.groups.find(row => row.group === group).outcome;
  };
  await assert.rejects(f.task().collect(), /acknowledgement lost/);
  assert.equal(await verify(), "cleanup-pending");
  const recovery = join(f.h.local, "stream-recovery.lock");
  writeFileSync(recovery, JSON.stringify({ pid: process.pid }));
  assert.equal(await verify(), "busy");
  unlinkSync(recovery);
  assert.equal(await f.task().collect(), 1);
  assert.equal(await verify(), "native-failed-retired");
  const continuation = join(f.h.temp, "next-group");
  mkdirSync(continuation);
  writeFileSync(join(continuation, "index.json"), JSON.stringify([{ root: f.root, checkout: f.h.repo, round, commit, archives: {} }]));
  const admit = () => continuationAdmission(continuation, group, { repo: f.h.repo });
  const final = f.h.saved(), receipt = join(f.h.local, "failed-native-host.json");
  const capture = JSON.parse(readFileSync(receipt)).capture;
  const payloads = ["results.tgz", final.evidence, "failed-native-results.tgz", capture.evidence].map(name => join(f.h.local, name));
  for (const path of payloads) renameSync(path, path + ".offline");
  try {
    const admission = await admit();
    assert.deepEqual(admission.rows.find(row => row.group === group).attempts.map(row => row.outcome), ["native-failed-retired"]);
    admission.recheck();
    assert.equal(await verify(), "error", "strict report still requires the archive");
    const original = readFileSync(receipt);
    appendFileSync(receipt, "\n");
    try {
      await assert.rejects(admit(), /retirement is not verified/);
      assert.throws(() => admission.recheck(), /retirement changed/);
    } finally { writeFileSync(receipt, original); }
    const incomplete = JSON.parse(original);
    delete incomplete.capture.evidenceSha256;
    const rebound = JSON.stringify(incomplete), savedBytes = readFileSync(f.h.statePath);
    writeFileSync(receipt, rebound);
    f.h.change(s => { s.retirement.evidenceSha256 = digest(rebound); });
    try { await assert.rejects(admit(), /retirement is not verified/); }
    finally { writeFileSync(receipt, original); writeFileSync(f.h.statePath, savedBytes); }
  } finally {
    for (const path of payloads) renameSync(path + ".offline", path);
  }
  const op = join(f.h.local, "operation.lock"), launch = join(f.h.base, ".groups-launch.lock");
  assert.equal(readFileSync(op, "utf8"), retainedOperation);
  assert.equal(readFileSync(launch, "utf8"), retainedLaunch);
  const owner = JSON.stringify({ ...JSON.parse(retainedOperation), pid: process.pid });
  writeFileSync(op, owner);
  writeFileSync(launch, JSON.stringify({ pid: process.pid, round }));
  assert.equal(await verify(), "busy");
  assert.equal(readFileSync(op, "utf8"), owner);
  writeFileSync(op, retainedOperation);
  writeFileSync(launch, retainedLaunch);

  writeFileSync(batchLock, batchOwner(process.pid));
  const live = await verifyFleet({ root: f.root, round, commit }, { inspect: () => assert.fail("live fleet must not replay") });
  assert.equal(live.fleetLock, "busy"); assert.equal(live.error, "fleet-operation-busy");
  assert.deepEqual(live.groups, []);
  assert.equal(readFileSync(batchLock, "utf8"), batchOwner(process.pid));

  writeFileSync(batchLock, batchOwner(retiredPid));
  writeFileSync(join(f.h.local, "failed-native-results.tgz"), "changed custody");
  assert.equal(await verify(), "error", "a retained root lock cannot vouch for changed custody");
  assert.equal(readFileSync(batchLock, "utf8"), batchOwner(retiredPid));
  assert.equal(f.h.deletes, 1);
});

test("fleet readback revisits failed retirement after replaying a later sibling", async (t) => {
  const group = "fullstack-browser", sibling = "client-heavy", f = fixture(t, group, { fleetLayout: true, deleteLost: true });
  const batchLock = join(f.root, ".fleet-operation.lock");
  const batchOwner = JSON.stringify({ pid: retiredPid, approvalSha256: "5".repeat(64) });
  writeFileSync(batchLock, batchOwner);
  const { manifest: fleet } = readFleet(f.root, round), { token } = fleet.jobs.find((job) => job.group === sibling);
  assert.ok(fleet.jobs.findIndex((job) => job.group === group) < fleet.jobs.findIndex((job) => job.group === sibling));
  const at = "2026-11-21T00:00:00.000Z", local = join(f.root, sibling, `groups-${round}`), evidence = "evidence-Synthetic";
  const state = reservation({ round, commit, token, group: sibling, fleet }, at);
  const report = syntheticInspection("verified");
  Object.assign(report, { schema: "benchmark-isolated-group-campaign-inspection/v1", round,
    campaign: `${round}-${token}`, selection: state.selection, groups: report.groups.filter((row) => row.group === sibling) });
  const extracted = join(local, evidence), folder = join(extracted, "campaign");
  mkdirSync(join(folder, report.campaign), { recursive: true });
  const attempt = JSON.stringify({ id: report.campaign, commit, campaignSha256: report.campaignSha256 });
  report.reservationSha256 = digest(attempt);
  writeFileSync(join(folder, ".host-attempt.json"), attempt);
  writeFileSync(join(folder, report.campaign, "plan.json"), JSON.stringify({ round, commit,
    campaignSha256: report.campaignSha256, sourceSha256: report.sourceSha256 }));
  writeFileSync(join(extracted, "exit-code"), "0\n");
  writeFileSync(join(extracted, "host.txt"), "synthetic sibling");
  const raw = archive([{ name: "campaign/" }]); writeFileSync(join(local, "results.tgz"), raw);
  writeFileSync(join(local, "state.json"), JSON.stringify({ ...state, provider: fleet.provider, fullGroupQualified: false, status: "collected",
    id: "800", ip: "192.0.2.80", createIntentAt: at, collectedAt: at, destroyedAt: at, deletionIntentAt: at,
    exitCode: 0, evidence, extractionAttempts: [evidence], archiveSha256: digest(raw), evidenceSha256: treeHash(extracted),
    evidenceOutcome: "validated", validation: { status: "verified", campaign: report.campaign, collectionIntegrity: "manifest-verified" } }));

  const verify = async (change) => {
    let replays = 0;
    const result = await verifyFleet({ root: f.root, round, commit }, { inspect: async (input) => {
      assert.equal(input.folder, folder); replays++; change(); return report;
    } });
    assert.equal(replays, 1);
    assert.equal(result.groups.find((row) => row.group === sibling)?.outcome, "verified");
    assert.equal(result.status, "incomplete"); assert.equal(result.fleetLock, "retained"); assert.equal(result.error, undefined);
    assert.equal(readFileSync(batchLock, "utf8"), batchOwner);
    assert.equal(readFileSync(join(f.h.local, "operation.lock"), "utf8"), retainedOperation);
    assert.equal(readFileSync(join(f.h.base, ".groups-launch.lock"), "utf8"), retainedLaunch);
    return result.groups.find((row) => row.group === group);
  };
  await assert.rejects(f.task().collect(), /acknowledgement lost/);
  const receipt = join(f.h.local, "failed-native-host.json"), bytes = readFileSync(receipt);
  assert.deepEqual(await verify(() => writeFileSync(receipt, "changed receipt")),
    { group, outcome: "uncertain", error: "group-retirement-changed" });
  assert.equal(readFileSync(receipt, "utf8"), "changed receipt");
  writeFileSync(receipt, bytes);
  assert.equal(await f.task().collect(), 1);
  const recovery = join(f.h.local, "stream-recovery.lock"), owner = JSON.stringify({ pid: process.pid });
  assert.deepEqual(await verify(() => writeFileSync(recovery, owner, { flag: "wx" })), { group, outcome: "busy" });
  assert.equal(readFileSync(recovery, "utf8"), owner);
  assert.equal(f.h.deletes, 1);
});
