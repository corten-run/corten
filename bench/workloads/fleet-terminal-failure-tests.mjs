// Registered with the captured production worker fixtures.
import assert from "node:assert/strict";
import * as fs from "node:fs";
import * as path from "node:path";
import test from "node:test";
import { archive } from "./cloud-fixtures.mjs";
import { savedLoadLayout } from "./cloud-contract.mjs";
import { digest, extractArchive } from "./cloud-local.mjs";
import { productionPlan } from "./cloud-production.mjs";
import { deploymentSha256 } from "./deployments.mjs";
import { fleetMain } from "./fleet.mjs";
import { readExternalFailedHost, readFleet, terminalFailureBinding } from "./fleet-verify.mjs";
import { campaignRounds, nativeArtifactRoot } from "./registry.mjs";

export function registerTerminalFailureTests({ fixture, externalFailureFixture }) {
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
}
