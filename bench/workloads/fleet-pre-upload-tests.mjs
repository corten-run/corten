// Registered by the fleet production suite with its captured worker fixtures.
import assert from "node:assert/strict";
import * as fs from "node:fs";
import * as path from "node:path";
import test from "node:test";
import { commit } from "./cloud-fixtures.mjs";
import { bootstrapWorkspaceScript, reservation } from "./cloud-contract.mjs";
import { guardianSha256 } from "./cloud-control-runtime.mjs";
import { digest, fileHash, treeHash } from "./cloud-local.mjs";
import { productionPlan } from "./cloud-production.mjs";
import { remoteFiles } from "./cloud-remote.mjs";
import { fleetMain } from "./fleet.mjs";
import { externalFailedHostBinding, readExternalFailedHost, readFleet } from "./fleet-verify.mjs";
import { continuationAdmission, continuationLock } from "./group-continuation.mjs";

export function registerPreUploadTests({ fixture, externalFailureFixture, addPreplanControl }) {
  async function preUploadFailureFixture(p, { group = "json-api", round = "r20" } = {}) {
    const root = p.h.base, old = path.join(root, group), child = path.join(old, group);
    const local = path.join(child, `groups-${round}`);
    fs.writeFileSync(path.join(root, "index.json"), "[]");
    const { prepare, approve } = externalFailureFixture(p);
    assert.equal(await prepare(round, group), 3);
    const launch = await approve(round, group);
    let state;
    assert.equal(await fleetMain(launch, { ...p.deps, main: async () => {
      fs.mkdirSync(local, { recursive: true });
      const { manifest: fleet } = readFleet(old, round), [{ token }] = fleet.jobs;
      const at = "2026-11-23T00:00:00.000Z", key = "synthetic launch key";
      state = { ...reservation({ round, commit, group, token, fleet }, at), createIntentAt: at,
        provider: fleet.provider, status: "preparing", id: "701", ip: "192.0.2.1", fullGroupQualified: false,
        quietBootstrap: "prelogin", launchHostKeySha256: digest(key),
        control: { schema: "benchmark-control-ledger/v1", helperSha256: guardianSha256, ledger: [], sealed: [],
          monitor: { schema: "benchmark-supervised-control/v1", id: "a".repeat(32), phase: "pending" } } };
      addPreplanControl(state, "ssh", ["true"], 30000, "bootstrap");
      addPreplanControl(state, "ssh", [bootstrapWorkspaceScript(state, { launch: true })], 60000, "bootstrap");
      fs.writeFileSync(path.join(local, "state.json"), JSON.stringify(state));
      fs.writeFileSync(path.join(local, "known_hosts"), key);
      fs.writeFileSync(path.join(local, "job.sh"), remoteFiles(state)["job.sh"]);
      throw Object.assign(new Error("account read refused before upload"), { controllerStage: "controller-launch",
        providerDiagnostic: { code: "account-request", detail: "request-error" } });
    } }), 2);
    const fleet = readFleet(old, round), receipts = path.join(old, "receipts");
    const receipt = path.join(receipts, "external-failed-host.json");
    return { root, old, child, local, round, group, state, fleet, receipts, receipt, prepare, approve };
  }

  test("externally removed pre-upload host enters continuation census without being qualified", async (t) => {
    const p = fixture(t, "ssh-late", "hardening");
    p.deps.plan = (options, deps) => productionPlan(options, { ...deps, roleCheck: () => [] });
    const { fleet, state, receipt, root, old, group, round, prepare, approve } = await preUploadFailureFixture(p);
    const binding = externalFailedHostBinding(fleet);
    fs.writeFileSync(receipt, JSON.stringify({ schema: "benchmark-external-failed-host/v1", binding, operatorProofSha256: "c".repeat(64) }));
    const original = treeHash(old), savedReceipt = fileHash(receipt);
    const row = readExternalFailedHost(fleet);
    assert.equal(row.id, state.id);
    assert.equal(row.preUpload, true);
    assert.equal(row.externalFailureSha256, savedReceipt);
    const admission = await continuationAdmission(root, "hardening", { repo: p.h.repo });
    assert.deepEqual(admission.subject.unconfirmed, [row]);
    const prior = admission.rows.find((item) => item.group === group);
    assert.equal(prior.outcome, "external-failed-needs-census");
    assert.ok(!prior.knownResult);
    assert.equal(prior.attempts[0].round, round);
    admission.recheck();
    assert.equal(await prepare("r21", "hardening"), 3);
    await approve("r21", "hardening");
    assert.deepEqual(p.output.at(-1).subject.continuation.unconfirmed, [row]);
    assert.equal(p.output.at(-1).fullGroupQualified, false);
    assert.equal(treeHash(old), original);
    assert.ok(p.events().every(({ boundary, method }) => boundary !== "provider" || method === "GET"));
  });

  test("external pre-upload custody change after create intent withdraws the unsent successor", { timeout: 60000 }, async (t) => {
    const group = "hardening", round = "r21";
    const p = fixture(t, "ssh-late", group, {
      path: ["json-api", "json-api", "groups-r20", "job.sh"], changeArchive: true, group, round,
    });
    p.deps.plan = (options, deps) => productionPlan(options, { ...deps, roleCheck: () => [] });
    const { fleet, receipt, local, root, old, prepare, approve } = await preUploadFailureFixture(p);
    fs.writeFileSync(receipt, JSON.stringify({ schema: "benchmark-external-failed-host/v1",
      binding: externalFailedHostBinding(fleet), operatorProofSha256: "c".repeat(64) }));
    const original = treeHash(old), job = path.join(local, "job.sh"), jobBytes = fs.readFileSync(job);
    const writes = () => p.events().filter(({ boundary, method }) => boundary === "provider" && method !== "GET");
    assert.equal(await prepare(round, group), 3);
    const approved = await approve(round, group);
    try {
      assert.equal(await fleetMain(approved, p.deps), 2);
      assert.notDeepEqual(fs.readFileSync(job), jobBytes, "fixture changed the staged job only after create intent");
      assert.deepEqual(writes(), []);
      const saved = JSON.parse(fs.readFileSync(path.join(root, group, group, `groups-${round}`, "state.json")));
      assert.equal(saved.status, "reserved");
      assert.equal(saved.createIntentAt, undefined);
      assert.ok(p.refusals().flat().some((message) => /local custody or cancellation refused create before dispatch/.test(message)));
    } finally {
      fs.writeFileSync(job, jobBytes);
    }
    assert.equal(treeHash(old), original);
    const retry = "r22";
    assert.equal(await prepare(retry, group), 3);
    assert.equal(await fleetMain(await approve(retry, group), p.deps), 3, JSON.stringify(p.refusals()));
    assert.deepEqual(writes().map(({ method, group }) => [method, group]), [["POST", group]]);
    assert.equal(treeHash(old), original);
  });

  test("external pre-upload custody refuses a consistently rebound unknown guardian", async (t) => {
    const p = fixture(t, "ssh-late", "hardening");
    p.deps.plan = (options, deps) => productionPlan(options, { ...deps, roleCheck: () => [] });
    const { fleet, local, receipt } = await preUploadFailureFixture(p);
    const statePath = path.join(local, "state.json"), original = fs.readFileSync(statePath);
    const binding = externalFailedHostBinding(fleet), state = JSON.parse(original);
    state.control.helperSha256 = digest("unknown guardian source");
    for (const { request } of state.control.ledger) request.helperSha256 = state.control.helperSha256;
    const changed = JSON.stringify(state);
    try {
      fs.writeFileSync(statePath, changed);
      fs.writeFileSync(receipt, JSON.stringify({ schema: "benchmark-external-failed-host/v1",
        binding: { ...binding, stateSha256: digest(changed) }, operatorProofSha256: "c".repeat(64) }));
      await t.test("issuance", () => assert.throws(() => externalFailedHostBinding(fleet), /unknown saved control source/));
      await t.test("replay", () => assert.throws(() => readExternalFailedHost(fleet), /unknown saved control source/));
    } finally {
      fs.writeFileSync(statePath, original);
    }
  });

  test("external pre-upload receipt refuses other operations, live custody and changed bound files", async (t) => {
    const p = fixture(t, "ssh-late", "hardening");
    p.deps.plan = (options, deps) => productionPlan(options, { ...deps, roleCheck: () => [] });
    const { fleet, child, local, old, root, receipts, receipt, group, state } = await preUploadFailureFixture(p);
    const issue = () => externalFailedHostBinding(fleet), replay = () => readExternalFailedHost(fleet);
    const binding = issue();
    fs.writeFileSync(receipt, JSON.stringify({ schema: "benchmark-external-failed-host/v1", binding, operatorProofSha256: "c".repeat(64) }));
    const detach = path.join(receipts, fs.readdirSync(receipts).find((name) => name.startsWith("detach-")));
    const statePath = path.join(local, "state.json"), launch = path.join(old, "launch-intent.json");
    const replace = (file, mutate, check, refusal) => {
      const bytes = fs.readFileSync(file);
      try { fs.writeFileSync(file, mutate(bytes)); assert.throws(check, refusal); }
      finally { fs.writeFileSync(file, bytes); }
    };
    const editState = (mutate, refusal) => replace(statePath, (bytes) => {
      const saved = JSON.parse(bytes); mutate(saved); return JSON.stringify(saved);
    }, issue, refusal);
    const workspace = (s) => s.control.ledger[1];
    const prefixRefusal = /requires exactly the acknowledged no-op and workspace setup/;
    editState((s) => { s.control.ledger[0].request.invocation.requestSha256 = digest("another command"); }, prefixRefusal);
    editState((s) => { workspace(s).request.invocation.requestSha256 = digest("another workspace setup"); }, prefixRefusal);
    editState((s) => { workspace(s).request.invocation.deadlineMs--; }, prefixRefusal);
    editState((s) => { workspace(s).localTerminal = false; delete workspace(s).code; }, prefixRefusal);
    editState((s) => { workspace(s).code = 1; }, prefixRefusal);
    editState((s) => { s.control.ledger.pop(); }, prefixRefusal);
    editState((s) => addPreplanControl(s, "scp", [path.join(local, "job.sh"), `root@${state.ip}:/bench/job.sh`], 15 * 60000, "bootstrap"), prefixRefusal);
    editState((s) => addPreplanControl(s, "ssh", [`systemctl start ${s.unit}`], 60000, "bootstrap"), prefixRefusal);
    editState((s) => { s.bootstrapReady = { observedAt: s.createdAt, sha256: "d".repeat(64) }; }, /cannot claim other custody|bootstrap/);
    replace(detach, (bytes) => JSON.stringify({ ...JSON.parse(bytes), providerDiagnostic: { code: "account-request" } }), issue, /original stopped launch/);
    replace(detach, (bytes) => JSON.stringify({ ...JSON.parse(bytes), uncertain: true }), issue, /original stopped launch/);
    replace(detach, (bytes) => JSON.stringify({ ...JSON.parse(bytes), id: "702" }), issue, /original stopped launch/);
    replace(path.join(local, "known_hosts"), () => "different key", issue, /saved launch key/);
    replace(path.join(local, "job.sh"), () => "different staged job", replay, /external failure binding differs/);
    const append = (bytes) => Buffer.concat([bytes, Buffer.from("\n")]);
    for (const file of [statePath, launch, detach]) replace(file, append, replay, /external failure binding differs/);
    replace(fleet.path, append, () => readExternalFailedHost(readFleet(old, state.round)), /Expected values to be strictly equal/);

    for (const file of [path.join(old, ".fleet-operation.lock"), path.join(child, ".groups-launch.lock"), path.join(local, "operation.lock"),
      path.join(local, "stream-recovery.lock"), path.join(local, "monitor-registration.json"), path.join(local, "results.tgz"),
      path.join(local, "state.json.tmp"), path.join(receipts, `collect-${"0".repeat(16)}-${group}.json`)]) {
      try {
        fs.writeFileSync(file, JSON.stringify({ pid: process.pid }), { flag: "wx" });
        assert.throws(issue, /pre-upload failure/);
        assert.throws(replay, /pre-upload failure/);
      } finally { fs.unlinkSync(file); }
    }
    const shared = path.join(root, continuationLock);
    try {
      fs.writeFileSync(shared, JSON.stringify({ pid: process.pid, group: "hardening" }), { flag: "wx" });
      assert.throws(issue, /active custody/);
      assert.equal(replay().id, state.id, "a successor holds the shared lock during replay");
    } finally { fs.unlinkSync(shared); }
    assert.equal(replay().id, state.id);
  });
}
