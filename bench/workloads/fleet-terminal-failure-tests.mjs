// Registered with the captured production worker fixtures.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import * as fs from "node:fs";
import * as path from "node:path";
import test from "node:test";
import { inspect } from "node:util";
import { archive } from "./cloud-fixtures.mjs";
import { savedLoadLayout } from "./cloud-contract.mjs";
import { digest, extractArchive } from "./cloud-local.mjs";
import { guardianSource } from "./cloud-control-runtime.mjs";
import { productionPlan } from "./cloud-production.mjs";
import { deploymentSha256 } from "./deployments.mjs";
import { fleetMain } from "./fleet.mjs";
import { publishTerminalFailureReceipt, readExternalFailedHost, readFleet, terminalFailureBinding } from "./fleet-verify.mjs";
import { jsonPhase } from "./isolated/campaign-contract.mjs";
import { cpuSettings, descriptor, identity, parseArgs as parseJsonOptions, payloads, receiptSchema } from "../json-api/contract.mjs";
import { campaignRounds, jsonPreparationInvocation, jsonPreparationRound, jsonTimingInvocation, nativeArtifactRoot } from "./registry.mjs";

const privateEntrypoint = "synthetic-private-entrypoint-canary", privateCommand = "synthetic-private-command-canary";
const privateAuditFinding = "synthetic-private-audit-finding-canary";
export function registerTerminalFailureTests({ fixture, externalFailureFixture, futureCatalogController }) {
  const readOnlyChecks = ["private image config", "private audit findings", "malformed private audit JSON", "historical timing defaults"];
  for (const check of ["index.json", "transport index.json", "state.json", "operation.lock", "reserved state.json",
    ...readOnlyChecks])
  test(readOnlyChecks.includes(check) ? `sealed terminal failure verification: ${check}`
    : `a sealed failed attempt can retry only after reviewed custody and provider absence (${check})`, { timeout: 60000 }, async (t) => {
    const changed = readOnlyChecks.includes(check) ? "index.json" : check;
    const group = "json-api", round = "r20", next = "r21", source = "b".repeat(40);
    const beforeIntent = changed.startsWith("reserved "), duringTransport = changed.startsWith("transport ");
    const mutated = changed.replace(/^(?:reserved|transport) /, "");
    const successor = [`${group}--r22`, group, "groups-r22"];
    const mutationPath = mutated === "index.json" ? [mutated] : [...successor, mutated];
    const p = fixture(t, "terminal-failure", group, { path: mutationPath, changeArchive: mutated === "state.json" ? "\n\t " : true,
      beforeIntent, transportChange: duringTransport, group, round: "r22" });
    p.deps.plan = (options, deps) => productionPlan(options, { ...deps, roleCheck: () => [] });
    fs.writeFileSync(path.join(p.h.base, "index.json"), "[]");
    const { prepare, approve, seed } = externalFailureFixture(p);
    const { old, local, state, receiptFile } = await seed(group, round, false, false, undefined, { collectedPreplan: true, source });
    const fleet = readFleet(old, round), stateFile = path.join(local, "state.json");
    const closeFile = path.join(local, "monitor-local-closed.json"), terminalFile = path.join(local, "monitor-terminal.json");
    const close = JSON.parse(fs.readFileSync(closeFile));
    const campaign = `${round}-0123456789abcdef`;
    const registration = JSON.parse(fs.readFileSync(path.join(local, "monitor-registration.json"))), { host, listener, id } = registration;
    const controlFixture = spawnSync(process.platform === "win32" ? "python" : "python3",
      ["-I", "bench/workloads/test-fixtures/control-session-kernel.py"], {
        input: JSON.stringify({ source: guardianSource, mode: "normal", reservation: { ...registration.binding, host } }),
        encoding: "utf8", timeout: 30000, maxBuffer: 512 * 1024,
      });
    assert.equal(controlFixture.status, 0, controlFixture.error?.message || controlFixture.stderr);
    const { admission: bootstrapAdmission } = JSON.parse(controlFixture.stdout);
    const registrationSha256 = digest(JSON.stringify(registration));
    const seal = JSON.stringify({ schema: "benchmark-control-stream-seal/v1", registration, sealedMonoNs: "2000000",
      lease: { id, host, expiresMonoNs: "1000000000" }, observations: [{ sequence: 1, monoNs: "2000000", registrationSha256 }] });
    const drain = JSON.stringify({ schema: "benchmark-control-stream-drain/v1", id, registrationSha256, host, listener,
      monoNs: "3000000", identitiesAbsent: true,
      scopes: [{ path: "/user.slice/session-1.scope", exists: false, events: null, members: [] }] });
    const sealSha256 = digest(seal), journalPath = path.join(local, "monitor-journal.jsonl");
    const frame = (sequence, kind, payload) => JSON.stringify({ schema: "benchmark-control-frame/v1", id, kind, sequence, payload }) + "\n";
    fs.writeFileSync(journalPath, frame(1, "registered", registration)
      + frame(2, "terminal", { id, campaign, sealSha256, nativeTerminal: true }));
    fs.writeFileSync(closeFile, JSON.stringify({ ...close, code: 0 }));
    fs.writeFileSync(terminalFile, JSON.stringify({ id: close.id, binding: close.binding, campaign, sealSha256,
      nativeTerminal: true, localClosed: true, remoteDrained: false }));
    for (const file of [receiptFile, path.join(local, "monitor-invalid.json"), path.join(local, "operation.lock"),
      path.join(path.dirname(local), ".groups-launch.lock"), path.join(old, ".fleet-operation.lock")]) fs.unlinkSync(file);
    state.control.monitor.phase = "closed";
    fs.writeFileSync(stateFile, JSON.stringify(state));

    await assert.rejects(prepare(next, group), /uncollected|unresolved custody/);
    const archivePath = path.join(local, "results.tgz"), expected = archivePath + ".expected.sha256", nativeRound = campaignRounds(round)[group];
    const auditDir = path.join(local, "monitor-audit-json-api");
    if (!fs.existsSync(auditDir)) fs.mkdirSync(auditDir);
    const sealArchive = async ({ outcome = "failed", commandCode = 1, archivedSeal = seal, wrongRecipe = false,
      omitManifest = false, omitStart = false, omitAudit = false, wrongPhase = false, wrongLifetime = false,
      wrongBoot = false, wrongInbox = false, wrongBundle = false, missingLeader = false, changedPreparation, changedAudit, changedMonitor,
      changedTiming, malformedAudit } = {}) => {
      const receiptPath = `/bench/campaign/${campaign}/json-native-audits.json`;
      const invocation = jsonTimingInvocation(nativeRound, receiptPath);
      const apps = state.selection.groups[0].apps, jsonGroup = descriptor(state.selection.groups[0].contractSha256), { cases } = jsonGroup;
      const auditedSource = (app, payload) => app === "corten" ? `bench/${payloads[payload].path}/corten/fixture.mjs` : `bench/fullstack/apps/${app}/fixture.mjs`;
      const sourceBody = "synthetic audited source\n";
      const sourceFiles = [...new Set(apps.flatMap(app => cases.map(({ payload }) => auditedSource(app, payload))))].sort()
        .map(path => ({ path, sha256: digest(sourceBody) }));
      const nativeDefaults = parseJsonOptions([nativeRound, "--group", group]);
      const effectiveOptions = { ...nativeDefaults, build: true };
      const plannedInvocation = { executable: "node", argv: ["bench/json-api/run.mjs", nativeRound, "--group", group, "--build"],
        cwd: "repository-root", shell: false };
      const load = savedLoadLayout(state), expectedCpus = cpuSettings({}), planBody = { schema: "benchmark-isolated-group-campaign/v1", commit: source, round, order: [group],
        sourceSha256: digest(sourceBody),
        bindings: [{ request: { group, commit: source, round: nativeRound }, campaignMode: load ?? "dedicated",
          selection: { ...state.selection.groups[0], registry: state.selection.schema },
          resources: { expectedCpus, requestedCpuEnv: wrongRecipe ? { JSON_API_LOAD_LAYOUT: "wrong" } : load ? { JSON_API_LOAD_LAYOUT: load } : {} },
          preparation: { fixtures: [] }, sources: { files: sourceFiles },
          execution: { invocation: plannedInvocation, nativeDefaults, effectiveOptions }, validation: { artifactRoot: nativeArtifactRoot(group, nativeRound) } }] };
      const binding = jsonPhase(planBody, "timing", receiptPath);
      const execution = planBody.bindings[0].execution;
      if (changedTiming === "unbound duration") {
        execution.nativeDefaults = { ...nativeDefaults, duration: nativeDefaults.duration + 1 };
        execution.effectiveOptions = { ...effectiveOptions, duration: effectiveOptions.duration + 1 };
      } else if (changedTiming === "missing recipe") delete execution.nativeDefaults;
      const campaignSha256 = deploymentSha256(planBody);
      const status = { schema: "benchmark-isolated-campaign-status/v1", executionVersion: 5, campaign, round, campaignSha256,
        state: "finished", nextGroup: null, outcomes: [{ group, outcome }], uncollectedNativeRoots: [],
        controllerReady: false, isolation: "unverified" };
      const terminal = { status, deletionAuthorized: false, wholeHostTerminal: "parent-must-observe" };
      const files = { "plan.json": JSON.stringify({ ...planBody, campaignSha256 }), "campaign-result.json": JSON.stringify(terminal),
        "control-stream-seal.json": archivedSeal, "control-stream-drain.json": drain };
      const rows = (prefix = "") => {
        const base = prefix ? prefix + "/" : "", keys = Object.keys(files).filter(name => name.startsWith(base));
        const assemble = (directory) => {
          const relative = directory.slice(base.length);
          if (Object.hasOwn(files, directory)) return [{ path: relative, type: "file", bytes: Buffer.byteLength(files[directory]), sha256: digest(files[directory]) }];
          const under = directory ? directory + "/" : "";
          const names = [...new Set(keys.filter(name => name.startsWith(under)).map(name => name.slice(under.length).split("/")[0]))].sort();
          return [{ path: relative, type: "directory" }, ...names.flatMap(name => assemble(under + name))];
        };
        return assemble(prefix);
      };
      const timing = "00-json-api-timing", host = `${timing}/command-1-host`;
      const bootId = wrongBoot ? "0".repeat(36) : registration.host.bootId;
      const parent = `/system.slice/${changedPreparation === "wrong unit" ? `corten-bench-groups-${round}-1111111111111111.service` : state.unit}`;
      const cgroup = `${parent}/native-1-0123456789abcdef`;
      const groupAt = (path, pid) => ({ path, files: { "cgroup.procs": pid ? `${pid}\n` : "", "cgroup.events": `populated ${Number(!!pid)}\n`,
        "cpu.stat": "usage_usec 10\n", "cpu.max": "max 100000\n", "cpuset.cpus.effective": "0-1\n", "memory.current": "10\n",
        "memory.peak": "20\n", "memory.max": "max\n", "memory.events": "oom 0\noom_kill 0\n" } });
      const ancestors = [parent, "/system.slice", "/"].map(name => groupAt(name));
      const leader = { stat: `101 (node) S ${[1, ...Array(17).fill(0), 1010, 0].join(" ")}`,
        cgroup: `0::${cgroup}\n`, executableSha256: "1".repeat(64) };
      const samples = [0, 1, 2].map(at => ({ at, groups: [groupAt(cgroup, at === 1 && !missingLeader ? 101 : undefined)],
        processes: at === 1 && !missingLeader ? [leader] : [] }));
      const exit = { terminal: true, success: commandCode === 0, code: commandCode, signal: null, error: null, cancelled: false, forced: false };
      files[`${host}/binding.json`] = JSON.stringify({ schema: "benchmark-isolated-host-lifetime/v1", campaign, group, round: nativeRound,
         commit: source, command: 1, leaderPid: wrongLifetime ? 102 : 101, invocation, bootId, parent, path: cgroup, ancestors,
        bindingSha256: deploymentSha256(binding) });
      files[`${host}/terminal.json`] = JSON.stringify({ terminal: true, attached: true, empty: true, observerError: null, command: exit, bootId,
        ancestors, samples: samples.length });
      files[`${host}/samples.jsonl`] = samples.map(sample => JSON.stringify(sample) + "\n").join("");
      files[`${timing}/native/summary.json`] = "{}";
      const nativeEntries = rows(`${timing}/native`), nativeManifestSha256 = deploymentSha256(nativeEntries), phase = "timing";
      files[`${timing}/native-manifest.json`] = JSON.stringify({ entries: nativeEntries, sha256: nativeManifestSha256 });
      const phaseManifestSha256 = deploymentSha256(rows(timing)), hostManifestSha256 = deploymentSha256(rows(host));
      const artifactRoot = nativeArtifactRoot(group, nativeRound);
      const prepare = "00-json-api-prepare", prepareRound = jsonPreparationRound(round);
      const prepareRoot = nativeArtifactRoot(group, prepareRound);
      const images = apps.flatMap(app => [...new Set(cases.map(row => row.payload))]
        .map(payload => ({ app, payload, imageId: `sha256:${digest(`${app}/${payload}`)}` })));
      files[`${prepare}/images.json`] = JSON.stringify(images);
      if (changedPreparation === "private image config") images[0].config = { entrypoint: [privateEntrypoint], cmd: [privateCommand] };
      const nativeSummary = { round: prepareRound, commit: source, group: jsonGroup, measurement: { cpus: expectedCpus },
        apps: Object.fromEntries(apps.map(app => [app, { images: Object.fromEntries(images.filter(image => image.app === app)
          .map(({ payload, imageId }) => [payload, { imageId }])) }])) };
      files[`${prepare}/native/summary.json`] = JSON.stringify(nativeSummary);
      const prepareEntries = rows(`${prepare}/native`), prepareManifest = { entries: prepareEntries, sha256: deploymentSha256(prepareEntries) };
      files[`${prepare}/native-manifest.json`] = JSON.stringify(prepareManifest);
      const storedAs = `blobs/${digest(sourceBody)}`;
      files[`audit-sources/${storedAs}`] = sourceBody;
      const sourceEntries = rows("audit-sources"), snapshot = { entries: sourceEntries, sha256: deploymentSha256(sourceEntries) };
      const sources = { files: sourceFiles.map(file => ({ ...file, bytes: Buffer.byteLength(sourceBody), storedAs })), snapshot };
      const identities = apps.flatMap(app => cases.map(row => identity(nativeSummary, app, row)));
      if (changedPreparation === "missing identity binding") for (const row of identities) {
        delete row.contractSha256;
        delete row.cpus;
        delete row.nativeProfile;
      }
      const subject = { schema: "benchmark-json-audit-subject/v1", commit: source, campaignSha256, round: prepareRound,
        sourceSha256: planBody.sourceSha256, nativeManifest: prepareManifest, images, qualified: false,
        sourcesManifest: { ...sources, sha256: deploymentSha256(sources) },
        identities: changedPreparation === "partial roster" ? identities.slice(0, 1) : identities };
      const subjectSha256 = deploymentSha256(subject);
      Object.assign(status.outcomes[0], { nativeManifestSha256 });
      status.auditSubjectSha256 = subjectSha256;
      files["campaign-result.json"] = JSON.stringify(terminal);
      files["json-audit-subject.json"] = JSON.stringify({ ...subject, subjectSha256 });
      const review = { subjectSha256: changedAudit === "review subject" ? "e".repeat(64) : subjectSha256, decision: "approved",
        findings: changedAudit === "review findings" ? [privateAuditFinding] : [], reviewer: "synthetic reviewer", reviewedAt: "2026-11-17T12:00:00.000Z" };
      const firstIdentity = { ...subject.identities[0], ...(changedAudit === "member" ? { app: "fastapi" } : {}),
        ...(changedAudit === "member provenance" ? { commit: "c".repeat(40) } : {}) };
      const receipts = [firstIdentity, ...subject.identities.slice(1)].map((identity, i) =>
        changedAudit === "identity only" && i === 0 ? { identity } : {
          schema: receiptSchema, identity, auditor: "synthetic reviewer", auditedAt: review.reviewedAt, findings: [],
          verified: { typedCompleteRecord: true, nativeSerialization: true, noOutputCache: true, noJsonPassthrough: true,
            fixtureParsedAtStartup: true, requestTimeFetchParse: true, upstreamErrors: true },
          sourceFiles: [{ path: auditedSource(identity.app, identity.payload), sha256: digest(sourceBody) }],
        });
      const bundle = { schema: "json-api-native-audits/v2", receipts };
      const delivery = { schema: "benchmark-json-audit-delivery/v1", subjectSha256, review, bundle };
      files["json-audit-delivery-retained.json"] = JSON.stringify(delivery) + "\n";
      files["json-audit-delivery.json"] = JSON.stringify(wrongInbox ? { ...delivery, subjectSha256: "b".repeat(64) } : delivery, null, 2);
      files["json-native-audits.json"] = JSON.stringify(wrongBundle ? { ...bundle, receipts: [] } : bundle);
      if (malformedAudit) files[malformedAudit] = privateAuditFinding;
      fs.writeFileSync(path.join(auditDir, "json-audit-subject.json"),
        files["json-audit-subject.json"] + (changedMonitor === "subject export" ? " " : ""));
      const ready = { campaign, group, subjectSha256 };
      fs.writeFileSync(path.join(local, "monitor-audit-json-api-ready.json"), JSON.stringify(
        changedMonitor === "ready subject" ? { ...ready, subjectSha256: "f".repeat(64) } : ready));
      const sealedDelivery = files[changedMonitor === "reserialized seal" ? "json-audit-delivery-retained.json" : "json-audit-delivery.json"];
      const auditSeal = { ...ready, bytes: Buffer.byteLength(sealedDelivery),
        sha256: changedMonitor === "seal digest" ? "f".repeat(64) : digest(sealedDelivery) };
      fs.writeFileSync(journalPath, frame(1, "registered", registration)
        + (changedMonitor === "missing seal" ? "" : frame(2, "delivery-sealed", auditSeal))
        + (changedMonitor === "duplicate seal" ? frame(3, "delivery-sealed", auditSeal) : "")
        + frame(4, "terminal", { id, campaign, sealSha256, nativeTerminal: true }));
      const localDelivery = path.join(local, "monitor-delivery-json-api.json");
      if (changedMonitor === "original delivery") fs.writeFileSync(localDelivery, files["json-audit-delivery.json"]);
      else if (changedMonitor === "retained delivery") fs.writeFileSync(localDelivery, files["json-audit-delivery-retained.json"]);
      else if (fs.existsSync(localDelivery)) fs.unlinkSync(localDelivery);
      const admissionPath = "control-audit-json-api.json";
      const bootstrapPath = "control-bootstrap.json";
      const bootstrap = JSON.stringify({ ...(changedPreparation === "incomplete bootstrap" ? {} : bootstrapAdmission),
        apparatus: changedPreparation === "wrong bootstrap" ? { ...registration, id: "f".repeat(32) } : registration,
        apparatusSample: { host: registration.host, monoNs: registration.createdMonoNs, members: registration.members, listener } });
      if (changedPreparation !== "missing bootstrap") files[bootstrapPath] = bootstrap;
      files[admissionPath] = JSON.stringify({ binding: registration.binding, id, registrationSha256, renewal: 1, monoNs: "1500000",
        intent: { ...ready, bytes: Buffer.byteLength(files["json-audit-delivery.json"]),
          sha256: changedPreparation === "wrong control bytes" ? "f".repeat(64) : digest(files["json-audit-delivery.json"]) } });
      const events = [{ kind: "authorized" },
        { kind: "control-admitted", epoch: "bootstrap", path: bootstrapPath, sha256: digest(bootstrap), binding: registration.binding },
        { kind: "started" },
        { kind: "native-output-reserved", group, phase: "prepare", artifactRoot: prepareRoot },
        { kind: "command-intent", group, invocation: jsonPreparationInvocation(round) },
        { kind: "command-started", pid: 100 },
        { kind: "command-exited", ...exit, success: false, code: 1 },
        ...(changedPreparation === "missing seal" ? [] : [{ kind: "phase-sealed", group, phase: "prepare", artifactRoot: prepareRoot,
          nativeManifestSha256: prepareManifest.sha256,
          phaseManifestSha256: deploymentSha256(rows(prepare).filter(({ path }) => path !== "images.json")) }]),
        ...(changedPreparation === "missing review" ? [] : [{ kind: "review-needed", subjectSha256, nativeExit: 1, qualification: "blocked" }]),
        ...(changedPreparation === "missing control" ? [] : [{ kind: "control-admitted", epoch: "audit-json-api", channel: "stream",
          path: admissionPath, sha256: digest(files[admissionPath]), binding: registration.binding }]),
        ...(omitAudit ? [] : [{ kind: "audit-staged", subject: { action: "stage-json-audit",
        campaignSha256, auditSubjectSha256: subjectSha256, deliverySha256: digest(files["json-audit-delivery-retained.json"]), review } }]),
        { kind: "native-output-reserved", group, phase, artifactRoot },
        { kind: "command-intent", group, invocation: changedTiming === "wrong argv"
          ? { ...invocation, argv: [...invocation.argv, "--duration", "60"] } : invocation },
        ...(omitStart ? [] : [{ kind: "command-started", pid: 101 }]),
        { kind: "command-exited", ...exit, hostManifestSha256 },
        { kind: "phase-sealed", group, phase, artifactRoot, nativeManifestSha256, phaseManifestSha256: wrongPhase ? "f".repeat(64) : phaseManifestSha256 },
        { kind: "group-finished", group, outcome, nativeManifestSha256 },
        { kind: "stream-sealed", path: "control-stream-seal.json", sha256: sealSha256, binding: registration.binding },
        { kind: "finished", status }];
      for (const [sequence, event] of events.entries()) files[`${String(sequence).padStart(5, "0")}-${event.kind}.json`] = JSON.stringify({
        schema: "benchmark-isolated-campaign-event/v1", sequence, campaign, round, campaignSha256, ...event });
      if (malformedAudit === "audit-staged") {
        const path = Object.keys(files).find(name => name.endsWith("-audit-staged.json"));
        files[path] = privateAuditFinding;
      }
      const entries = rows();
      files["collection-manifest.json"] = JSON.stringify({ ...terminal, ...(omitManifest ? {} : { manifest: { entries, sha256: deploymentSha256(entries) } }) });
      const wrapper = archive([{ name: "exit-code", body: "2\n" }, { name: "run.log", body: "fixture\n" },
        { name: "host.txt", body: "fixture\n" }, { name: "campaign/.host-attempt.json", body: JSON.stringify({
          schema: "benchmark-isolated-campaign-reservation/v1", id: campaign, commit: source, campaignSha256 }) },
        ...Object.entries(files).map(([name, body]) => name === `audit-sources/${storedAs}`
          ? { name: digest(sourceBody), prefix: `campaign/${campaign}/audit-sources/blobs`, body }
          : { name: `campaign/${campaign}/${name}`, body })]);
      fs.writeFileSync(archivePath, wrapper);
      const extracted = fs.mkdtempSync(path.join(local, "evidence-"));
      const evidence = path.basename(extracted), archiveSha256 = digest(wrapper);
      const evidenceSha256 = await extractArchive(archivePath, extracted, archiveSha256);
      Object.assign(state, { evidence, extractionAttempts: [evidence], archiveSha256, evidenceSha256 });
      fs.writeFileSync(stateFile, JSON.stringify(state));
      fs.writeFileSync(expected, `${archiveSha256}  results.tgz\n`);
    };
    if (check === "private image config") {
      await sealArchive({ changedPreparation: check });
      await assert.rejects(terminalFailureBinding(fleet), error => {
        assert.equal(error.message, "external terminal preparation differs");
        const output = inspect(error, { depth: null, showHidden: true });
        for (const canary of [privateEntrypoint, privateCommand])
          assert.equal(output.includes(canary), false, "inspected refusal exposed a private image argument");
        assert.equal(error.cause, undefined);
        return true;
      });
      return;
    }
    if (check === "private audit findings") {
      await sealArchive({ changedAudit: "review findings" });
      await assert.rejects(publishTerminalFailureReceipt(fleet, "c".repeat(64)), error => {
        assert.equal(error.message, "external terminal audit delivery differs");
        assert.equal(error.cause, undefined);
        assert.equal(inspect(error, { depth: null, showHidden: true }).includes(privateAuditFinding), false,
          "inspected refusal exposed a private audit finding");
        return true;
      });
      assert.equal(readExternalFailedHost(fleet), undefined, "refused publication leaves no receipt");
      return;
    }
    if (check === "malformed private audit JSON") {
      for (const malformedAudit of ["json-audit-subject.json", "json-audit-delivery-retained.json",
        "json-audit-delivery.json", "json-native-audits.json", "audit-staged", "plan.json"]) {
        await sealArchive({ malformedAudit });
        const refusal = error => {
          assert.equal(inspect(error, { depth: null, showHidden: true }).includes(privateAuditFinding), false,
            `inspected refusal exposed malformed ${malformedAudit}`);
          assert.equal(error.message, ["audit-staged", "plan.json"].includes(malformedAudit)
            ? "external terminal failure evidence unreadable or differs" : "external terminal audit delivery differs");
          return true;
        };
        await assert.rejects(terminalFailureBinding(fleet), refusal);
        await assert.rejects(publishTerminalFailureReceipt(fleet, "c".repeat(64)), refusal);
        assert.equal(readExternalFailedHost(fleet), undefined, "refused publication leaves no receipt");
      }
      return;
    }
    if (check === "historical timing defaults") {
      await sealArchive();
      const prior = await terminalFailureBinding(fleet);
      for (const change of ["roster", "duration"]) {
        const future = await futureCatalogController(group, change);
        try {
          if (change === "roster") assert.throws(() => future.verify.readFleet(old, round), /selection|contract/);
          const historical = future.verify.readFleet(old, round, { priorSelection: change === "roster" });
          assert.deepEqual(await future.verify.terminalFailureBinding(historical), prior);
          if (change === "roster") continue;
          await sealArchive({ changedTiming: "unbound duration" });
          await assert.rejects(future.verify.terminalFailureBinding(historical), /external terminal command lifetime differs/);
          await sealArchive({ changedTiming: "missing recipe" });
          await assert.rejects(future.verify.terminalFailureBinding(historical),
            /external terminal command lifetime differs/);
          await sealArchive({ changedTiming: "wrong argv" });
          await assert.rejects(future.verify.terminalFailureBinding(historical), /recorded unsuccessful command and sealed failed outcome/);
        } finally { future.close(); }
      }
      return;
    }
    await sealArchive({ outcome: "native-validated" });
    await assert.rejects(terminalFailureBinding(fleet), /recorded unsuccessful command and sealed failed outcome/);
    await sealArchive({ commandCode: 0 });
    await assert.rejects(terminalFailureBinding(fleet), /recorded unsuccessful command and sealed failed outcome/);
    await sealArchive({ archivedSeal: "different seal" });
    await assert.rejects(terminalFailureBinding(fleet), /saved stream seal differs/);
    await sealArchive({ wrongRecipe: true });
    await assert.rejects(terminalFailureBinding(fleet), /campaign recipe differs/);
    await sealArchive({ omitManifest: true });
    await assert.rejects(terminalFailureBinding(fleet), /collection manifest differs/);
    await sealArchive({ omitStart: true });
    await assert.rejects(terminalFailureBinding(fleet), /recorded unsuccessful command and sealed failed outcome/);
    await sealArchive({ omitAudit: true });
    await assert.rejects(terminalFailureBinding(fleet), /requires an accepted audit/);
    await sealArchive({ wrongInbox: true });
    await assert.rejects(terminalFailureBinding(fleet), /audit delivery differs/);
    await sealArchive({ wrongBundle: true });
    await assert.rejects(terminalFailureBinding(fleet), /audit delivery differs/);
    if (changed === "index.json") for (const changedAudit of ["review subject", "review findings", "member", "member provenance"]) {
      await sealArchive({ changedAudit });
      await assert.rejects(terminalFailureBinding(fleet), /audit delivery differs/);
    }
    if (changed === "transport index.json") for (const changedMonitor of ["seal digest", "reserialized seal", "missing seal", "duplicate seal", "subject export", "ready subject", "retained delivery"]) {
      await sealArchive({ changedMonitor });
      await assert.rejects(terminalFailureBinding(fleet), /monitor audit differs/);
    }
    await sealArchive({ wrongPhase: true });
    await assert.rejects(terminalFailureBinding(fleet), /timing phase seal differs/);
    await sealArchive({ wrongLifetime: true });
    await assert.rejects(terminalFailureBinding(fleet), /command lifetime differs/);
    await sealArchive({ wrongBoot: true });
    await assert.rejects(terminalFailureBinding(fleet), /command lifetime differs/);
    await sealArchive({ missingLeader: true });
    await assert.rejects(terminalFailureBinding(fleet), /command lifetime differs/);
    if (changed === "index.json") {
      await sealArchive({ changedPreparation: "wrong unit" });
      await assert.rejects(terminalFailureBinding(fleet), /command lifetime differs/);
      await sealArchive({ changedAudit: "identity only" });
      await assert.rejects(terminalFailureBinding(fleet), /audit delivery differs/);
      for (const changedPreparation of ["wrong bootstrap", "missing bootstrap", "incomplete bootstrap"]) {
        await sealArchive({ changedPreparation });
        await assert.rejects(terminalFailureBinding(fleet), /external terminal preparation differs/);
      }
    }
    if (changed === "state.json") for (const changedPreparation of ["missing seal", "missing review", "missing control", "wrong control bytes", "partial roster", "missing identity binding"]) {
      await sealArchive({ changedPreparation });
      await assert.rejects(terminalFailureBinding(fleet), /external terminal preparation differs/);
    }
    if (changed === "index.json") {
      await sealArchive({ changedMonitor: "original delivery" });
      await terminalFailureBinding(fleet);
    }
    await sealArchive();
    const expectedBytes = fs.readFileSync(expected);
    fs.writeFileSync(expected, `${"f".repeat(64)}  results.tgz\n`);
    await assert.rejects(terminalFailureBinding(fleet), /original archive hash differs/);
    fs.writeFileSync(expected, expectedBytes);
    await terminalFailureBinding(fleet);
    assert.equal(readExternalFailedHost(fleet), undefined, "issuance is read-only");
    const stateBytes = fs.readFileSync(stateFile);
    await publishTerminalFailureReceipt(fleet, "c".repeat(64));
    assert.equal(readExternalFailedHost(fleet).group, group);
    if (changed === "index.json") {
      const stage = receiptFile + ".stage";
      fs.linkSync(receiptFile, stage);
      assert.throws(() => readExternalFailedHost(fleet));
      await assert.rejects(publishTerminalFailureReceipt(fleet, "d".repeat(64)), /interrupted publication digest differs/);
      assert.ok(fs.existsSync(stage));
      await publishTerminalFailureReceipt(fleet, "c".repeat(64));
      assert.equal(fs.existsSync(stage), false);
      assert.equal(readExternalFailedHost(fleet).group, group);
    }
    fs.renameSync(expected, expected + ".held");
    assert.throws(() => readExternalFailedHost(fleet), /ENOENT/);
    fs.renameSync(expected + ".held", expected);
    fs.renameSync(journalPath, journalPath + ".held");
    assert.throws(() => readExternalFailedHost(fleet), /ENOENT/);
    fs.renameSync(journalPath + ".held", journalPath);
    fs.writeFileSync(path.join(local, "operation.lock"), "fixture custody");
    assert.throws(() => readExternalFailedHost(fleet), /competing or retained custody/);
    fs.unlinkSync(path.join(local, "operation.lock"));
    fs.appendFileSync(archivePath, "changed");
    assert.throws(() => readExternalFailedHost(fleet), /external failure binding differs/);
    // Only fixture bytes are replaced; mint a fresh binding after restoring them.
    fs.truncateSync(archivePath, fs.statSync(archivePath).size - "changed".length);
    fs.unlinkSync(receiptFile);
    await publishTerminalFailureReceipt(fleet, "c".repeat(64));

    p.deps.inspect = () => assert.fail("retry admission must not perform native replay");
    fs.renameSync(path.join(local, state.evidence), path.join(local, "offline-extraction"));
    assert.equal(await prepare(next, group), 3);
    const approved = await approve(next, group);
    fs.writeFileSync(p.hosts, JSON.stringify([{ id: Number(state.id), name: "renamed-old", tags: [] }]));
    assert.equal(await fleetMain(approved, p.deps), 2);
    assert.ok(p.events().some(({ method, path }) => method === "GET" && path === `/v2/droplets/${state.id}`),
      JSON.stringify(p.refusals()));
    assert.deepEqual(p.events().filter(({ method }) => method === "POST" || method === "DELETE"), []);
    fs.writeFileSync(p.hosts, "[]");
    const index = path.join(p.h.base, "index.json"), reviewedBytes = fs.readFileSync(index);
    assert.equal(await prepare("r22", group), 3);
    assert.equal(await fleetMain(await approve("r22", group), p.deps), 2);
    assert.deepEqual(p.events().filter(({ method }) => method === "POST" || method === "DELETE").map(({ method }) => method), []);
    if (mutated !== "index.json") {
      const edited = fs.readFileSync(path.join(p.h.base, ...mutationPath), "utf8");
      assert.ok(edited.endsWith(mutated === "state.json" ? "\n\t " : "changed"));
      const withheld = JSON.parse(fs.readFileSync(path.join(p.h.base, ...successor, "state.json"), "utf8"));
      assert.equal(withheld.status, beforeIntent ? "reserved" : "creating", "do not rewrite state after loss of exact custody");
      assert.equal(Boolean(withheld.createIntentAt), !beforeIntent);
      assert.deepEqual(fs.readFileSync(stateFile), stateBytes);
      return;
    }
    assert.notDeepEqual(fs.readFileSync(index), reviewedBytes, "injected at the final dispatch checkpoint");
    const withheld = JSON.parse(fs.readFileSync(path.join(p.h.base, ...successor, "state.json")));
    assert.equal(withheld.status, "reserved");
    assert.equal(withheld.createIntentAt, undefined);
    fs.writeFileSync(index, reviewedBytes);
    assert.equal(await prepare("r23", group), 3);
    assert.equal(await fleetMain(await approve("r23", group), p.deps), 3);
    assert.equal(p.events().filter(({ method }) => method === "POST").length, 1);
    assert.equal(p.events().filter(({ method }) => method === "DELETE").length, 0);
    assert.deepEqual(fs.readFileSync(stateFile), stateBytes);
  });
}
