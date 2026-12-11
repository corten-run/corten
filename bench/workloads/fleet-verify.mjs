// Read-only fleet inventory. Receipts are diagnostics, never evidence authority.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { lstatSync, mkdirSync, readdirSync, realpathSync } from "node:fs";
import { dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { pathToFileURL } from "node:url";
import { isDeepStrictEqual } from "node:util";
import { bootstrapWorkspaceScript, fleetCreateMode, retainedDownloadReplacement, roundName, selection, stagedFleet, validateFleet } from "./cloud-contract.mjs";
import { knownGuardianSource } from "./cloud-control-runtime.mjs";
import { campaignOutcome, controllerState, full, providerDiagnostic } from "./cloud-options.mjs";
import { livePeerLease, requireOrphanedAuditMonitor, requirePreplanJournal, requireStoppedJsonAuditWait, requireUnfinishedJournal, retainedTerminalDownload, sealedMonitor, settledMonitor, streamRecoveryReady } from "./cloud-control-stream.mjs";
import { streamLimits } from "./isolated/control-stream.mjs";
import { digest, durable, durableNew, evidenceFileIdentity, fileHash, finishLinkedPublication, physical, pinEvidenceTree, publicationStage, regular, resolveStateRoot, treeHash, verifyArchiveTree } from "./cloud-local.mjs";
import { inspectCampaign } from "./cloud-validation.mjs";
import { localCompiler, localCompilerMissing } from "./cloud-validation-snapshot.mjs";
import { absentLaunchLocks, createContradiction, createErroredCustody, failedSetupRetirementFile, readRetainedInvalidLocks, retainedInvalidOwner, verifyCreateErrored, verifyFailedNativeRetirement, verifyFailedSetupRetirement,
  exitOneReadLocks, exitOneTerminalSha256, failedExitOneCandidate, failedExitOneScope, handoffLocks, verifyExternalTerminalFailure, verifyFailedExitOneRetirement, verifyGroupedPreplanSourceArchive, verifyHistoricalFailedNativeRetirement,
  verifyPreplanCollection, verifySealedRetirementJournal, verifySettledNativeRetirement, verifyUnusedEvidence } from "./cloud-retirement.mjs";

export const outside = (root, path) => { const r = relative(root, path); return isAbsolute(r) || r === ".." || r.startsWith(`..${sep}`); };
export function fleetRoot(path, repo) {
  assert.ok(typeof path === "string" && isAbsolute(path) && !/^[\\/]{2}/.test(path) && !/["$%\r\n\0]/.test(path), "fleet-path");
  const root = resolveStateRoot(path);
  assert.ok(!/["$%\r\n\0]/.test(root), "fleet-path");
  if (repo) {
    repo = realpathSync(repo);
    assert.ok(outside(repo, root) && outside(root, repo), "fleet-path");
  }
  return root;
}
export function present(path) { return lstatSync(path, { throwIfNoEntry: false }) !== undefined; }
export function fleetBatchLock(root) {
  const path = join(root, ".fleet-operation.lock");
  return present(path) ? regular(path, 1024) : null;
}
function batchLock(bytes) {
  const { pid, approvalSha256, ...rest } = JSON.parse(bytes);
  assert.deepEqual(rest, {});
  assert.ok(Number.isSafeInteger(pid) && pid > 0);
  full(approvalSha256, /[a-f0-9]{64}/, "fleet lock approval");
  return { pid, approvalSha256 };
}
// For inspection only. A dead original batch owner does not unlock the fleet.
export function fleetLockSnapshot(root) {
  try {
    const bytes = fleetBatchLock(root);
    if (!bytes) return null;
    const { pid } = batchLock(bytes);
    try { process.kill(pid, 0); }
    catch (error) { if (error.code === "ESRCH") return digest(bytes); }
  } catch { /* Unreadable, foreign and prepare locks are not settled batch locks. */ }
  return "busy";
}

export function windowsProcessStart(pid) {
  const root = process.env.SystemRoot;
  if (process.platform !== "win32" || !root || !/^[a-z]:[\\/]/i.test(root)
      || !Number.isSafeInteger(pid) || pid <= 0 || pid > 0x7fffffff) return;
  const result = spawnSync(join(root, "System32", "WindowsPowerShell", "v1.0", "powershell.exe"),
    ["-NoProfile", "-NonInteractive", "-Command",
      `$ErrorActionPreference = 'Stop'; ([DateTimeOffset]([Diagnostics.Process]::GetProcessById(${pid}).StartTime)).ToUnixTimeMilliseconds()`],
    { windowsHide: true, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"], timeout: 5000, maxBuffer: 4096 });
  if (!result.error && result.status === 0 && !result.stderr && /^[1-9]\d{0,14}$/.test(result.stdout.trim())) return Number(result.stdout.trim());
}

// The ordinary process handle may be denied for a protected service.
function windowsProtectedProcessStart(pid) {
  const root = process.env.SystemRoot;
  if (process.platform !== "win32" || !root || !/^[a-z]:[\\/]/i.test(root)
      || !Number.isSafeInteger(pid) || pid <= 0 || pid > 0x7fffffff) return;
  const script = String.raw`
$ErrorActionPreference = 'Stop'
Import-Module ([IO.Path]::Combine($PSHOME, 'Modules', 'CimCmdlets', 'CimCmdlets.psd1'))
$rows = @(CimCmdlets\Get-CimInstance -Namespace root/cimv2 -ClassName Win32_Process -Filter 'ProcessId = ${pid}' -Property ProcessId,CreationDate)
if ($rows.Count -ne 1 -or $rows[0].ProcessId -ne ${pid}) { exit 1 }
$time = $rows[0].CreationDate
if ($time -isnot [DateTime] -or $time.Kind -eq [DateTimeKind]::Unspecified) { exit 1 }
if ($time.Kind -eq [DateTimeKind]::Local) {
  $wall = [DateTime]::SpecifyKind($time, [DateTimeKind]::Unspecified)
  if ([TimeZoneInfo]::Local.IsAmbiguousTime($wall) -or [TimeZoneInfo]::Local.IsInvalidTime($wall)) { exit 1 }
}
[string]::Format([Globalization.CultureInfo]::InvariantCulture, '{0} {1}', $rows[0].ProcessId, ([DateTimeOffset]$time).ToUnixTimeMilliseconds())
`;
  const result = spawnSync(join(root, "System32", "WindowsPowerShell", "v1.0", "powershell.exe"),
    ["-NoProfile", "-NonInteractive", "-Command", script],
    { windowsHide: true, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"], timeout: 5000, maxBuffer: 4096 });
  if (result.error || result.status !== 0 || result.stderr !== "" || typeof result.stdout !== "string") return;
  const row = /^([1-9]\d{0,9}) ([1-9]\d{0,14})(?:\r?\n)?$/.exec(result.stdout);
  if (row?.[1] === String(pid)) return Number(row[2]);
}

function lockEvidence(path, limit = 1024) {
  const meta = () => lstatSync(path, { bigint: true });
  const identity = (s) => [s.dev, s.ino, s.nlink, s.size, s.birthtimeNs, s.mtimeNs, s.ctimeNs];
  const before = meta(), bytes = regular(path, limit), stamp = identity(before);
  assert.deepEqual(identity(meta()), stamp, "lock changed during read");
  return { bytes, stamp, sha256: digest(bytes), at: Math.max(...[before.birthtimeMs, before.mtimeMs, before.ctimeMs].map(Number)),
    dated: before.birthtimeMs > 0n && before.mtimeMs > 0n && before.ctimeMs > 0n };
}

function stillSame(first, last) {
  return first.sha256 === last.sha256 && first.stamp.every((v, i) => v === last.stamp[i]);
}

// Read historical evidence only. Never acquire or release this owner's custody.
function reportOwner(pid, locks, processStart, recordedAt = 0, protectedLookupAfter) {
  try { process.kill(pid, 0); }
  catch (error) {
    if (error.code === "ESRCH") return "absent";
    if (error.code !== "EPERM" || process.platform !== "win32" || !Number.isFinite(protectedLookupAfter)) return "busy";
    if (locks.some((lock) => lock.at > protectedLookupAfter)) return "busy";
    recordedAt = Math.max(recordedAt, protectedLookupAfter);
    processStart = windowsProtectedProcessStart;
  }
  if (!locks.every((lock) => lock.dated)) return "busy";
  const started = processStart(pid);
  return Number.isSafeInteger(started) && started <= Date.now()
    && started > Math.max(recordedAt, ...locks.map((lock) => lock.at)) ? "reused" : "busy";
}

export function reportBatch(fleet, processStart = windowsProcessStart) {
  const path = join(fleet.root, ".fleet-operation.lock");
  try {
    if (!present(path)) return null;
    const lock = lockEvidence(path), { pid, approvalSha256 } = batchLock(lock.bytes);
    const owner = reportOwner(pid, [lock], processStart);
    if (owner === "busy") return "busy";
    // A reused PID does not make a foreign approval a historical launch.
    if (owner === "reused") {
      const launch = readLaunchIntent(fleet);
      // The legacy reader binds a specific sibling; the batch hash covers the entire intent.
      if (launch.approvalSha256 !== approvalSha256)
        assert.equal(readRemainingIntent(fleet, fleet.manifest.jobs[1]?.group).approvalSha256, approvalSha256, "foreign fleet lock approval");
    }
    return stillSame(lock, lockEvidence(path)) ? lock : "busy";
  } catch { return "busy"; }
}

export function sameReportBatch(first, last) {
  if (first === null || first === "busy" || last === null || last === "busy") return first === last;
  return stillSame(first, last);
}

function reportChild(local, state, processStart) {
  const locks = [];
  const { pid, at } = readRetainedInvalidLocks(local, state, (path) => {
    const lock = lockEvidence(path);
    locks.push({ ...lock, path });
    return lock.bytes;
  });
  const owner = reportOwner(pid, locks, processStart, Date.parse(at), Date.parse(state.destroyedAt));
  if (owner === "busy" || owner === "reused" && !locks.every((lock) => lock.at <= Date.parse(state.destroyedAt))) return;
  return locks;
}

function sameChildLocks(local, locks) {
  try {
    return !present(join(local, "stream-recovery.lock")) && locks.every((lock) => stillSame(lock, lockEvidence(lock.path)));
  } catch { return false; }
}

// A report or a distinct new attempt can read a destroyed allocation. Neither
// may take over its locks. Return a check to repeat before using that evidence.
export function historicalChildLocks(job, processStart = windowsProcessStart) {
  const { local, state } = job;
  if (job.outcome !== "busy" || state?.status !== "retired" || !state.destroyedAt ||
      state.retirement?.kind !== "native-failed" || state.control?.monitor?.phase !== "invalid" ||
      !state.launchHostKeySha256 || present(join(local, "stream-recovery.lock"))) return;
  const locks = reportChild(local, state, processStart);
  if (locks) return () => sameChildLocks(local, locks);
}

export function readFleet(root, round, { priorSelection = false } = {}) {
  roundName(round); physical(root);
  const path = join(root, `fleet-${round}.json`), bytes = regular(path, 1024 * 1024), manifest = validateFleet(JSON.parse(bytes), { priorSelection });
  assert.equal(manifest.round, round);
  if (manifest.single) {
    assert.ok([manifest.single.group, `${manifest.single.group}--${round}`].some((name) => root === join(dirname(root), name)),
      "continuation group slot differs");
    assert.ok(!present(join(root, "remaining-intent.json")), "independent group has no remaining admission");
  }
  const allowed = new Set([`fleet-${round}.json`, ".fleet-operation.lock", "launch-intent.json", "remaining-intent.json", "receipts", ...manifest.jobs.map((j) => j.group)]);
  assert.ok(readdirSync(root).every((name) => allowed.has(name)), "fleet-root-members");
  return { root, path, bytes, manifest, manifestSha256: digest(bytes), priorSelection };
}
export const manifestOnly = (fleet, entries = readdirSync(fleet.root)) =>
  entries.length === 1 && entries[0] === `fleet-${fleet.manifest.round}.json`;
export const continuationIndex = (root) => regular(join(root, "index.json"), 64 * 1024);
export const continuationIndexSha256 = (root) => digest(continuationIndex(root));
export function fleetChildOptions(fleet, group, mode) {
  const f = fleet.manifest;
  return { round: f.round, stateDir: join(fleet.root, group), [mode]: true,
    ...(mode === "detach" ? { commit: f.commit, sshKey: f.sshKey, accountId: f.provider.accountId,
      context: f.provider.context, group, fleet: fleet.path } : {}) };
}
function readIntent(fleet, file, schema, action) {
  const bytes = regular(join(fleet.root, file), 1024 * 1024), intent = JSON.parse(bytes);
  assert.deepEqual(Object.keys(intent).sort(), ["approvalSha256", "schema", "subject"]);
  assert.equal(intent.schema, schema, "fleet-legacy-launch-cannot-admit");
  const s = intent.subject;
  assert.equal(intent.approvalSha256, digest(JSON.stringify(s)), "fleet-intent-changed");
  assert.equal(s.schema, "benchmark-group-fleet-staged-approval/v1");
  assert.equal(s.action, action); assert.equal(s.controllerCommit, fleet.manifest.commit);
  assert.equal(s.stateRoot, fleet.root);
  // A requested junction must still resolve to the approved physical root.
  assert.equal(fleetRoot(s.requestedRoot), fleet.root, "fleet-requested-root-changed");
  assert.equal(s.round, fleet.manifest.round);
  assert.equal(s.manifestSha256, fleet.manifestSha256); assert.deepEqual(s.fleet, fleet.manifest);
  assert.deepEqual(s.jobs.map(({ group }) => group), fleet.manifest.jobs.map(({ group }) => group));
  return { subject: s, approvalSha256: intent.approvalSha256, sha256: digest(bytes) };
}
function validateIntentJob(fleet, job, remainingPlacement) {
  assert.equal(job.outcome, "planned"); assert.deepEqual(job.missing, []);
  assert.deepEqual(job.options, fleetChildOptions(fleet, job.group, "detach"));
  assert.deepEqual(job.subject.options, job.options); assert.equal(job.subject.controllerCommit, fleet.manifest.commit);
  assert.equal(job.approvalSha256, digest(JSON.stringify(job.subject)));
  if (stagedFleet(fleet.manifest)) {
    assert.equal(job.subject.action, "detach"); assert.equal(job.subject.stateRoot, job.options.stateDir);
    assert.equal(job.subject.fleetSha256, fleet.manifestSha256);
    assert.deepEqual(job.subject.remainingPlacement, remainingPlacement);
  }
}
export function readLaunchIntent(fleet) {
  const result = readIntent(fleet, "launch-intent.json", "benchmark-group-fleet-staged-launch-intent/v1", "detach");
  const s = result.subject, first = fleet.manifest.jobs[0].group;
  assert.deepEqual(s.records, {});
  assert.deepEqual(s.admission, { mode: "first-group-only", firstGroup: first, gate: "collected-verified-deleted", nativeReadiness: false });
  assert.equal(s.remainingRegion, undefined);
  validateIntentJob(fleet, s.jobs[0]);
  for (const job of s.jobs.slice(1)) assert.deepEqual(job, { group: job.group, outcome: "deferred" });
  return result;
}
export function readRemainingIntent(fleet, legacyGroup) {
  const launch = readLaunchIntent(fleet).sha256;
  const result = readIntent(fleet, "remaining-intent.json", "benchmark-group-fleet-remaining-intent/v1", "admit-remaining");
  const s = result.subject, first = fleet.manifest.jobs[0].group;
  assert.equal(s.records["launch-intent.json"], launch);
  assert.deepEqual(s.admission, { mode: "remaining-once", firstGroup: first, gate: "collected-verified-deleted", nativeReadiness: false });
  assert.equal(s.firstGroup.evidenceMode, "native-replay"); assert.equal(s.firstGroup.row.outcome, "verified");
  assert.equal(s.firstGroup.row.group, first);
  let placement;
  if (stagedFleet(fleet.manifest)) {
    fleetCreateMode(fleet.manifest.jobs[1].group, fleet.manifest, s.remainingRegion); // Closed region list.
    assert.deepEqual(s.firstGroup.row.host, fleet.manifest.jobs[0].host);
    const snapshot = s.firstGroup.snapshot;
    assert.deepEqual(Object.keys(snapshot).sort(), ["archiveSha256", "evidenceSha256", "group", "stateSha256"]);
    assert.equal(snapshot.group, first);
    for (const key of ["archiveSha256", "evidenceSha256", "stateSha256"]) {
      full(snapshot[key], /[a-f0-9]{64}/, key);
      assert.equal(s.firstGroup.row[key], snapshot[key]);
    }
    assert.deepEqual(s.jobs[0], { group: first, outcome: "verified", snapshot });
    placement = { region: s.remainingRegion, firstGroup: snapshot };
    for (const job of s.jobs.slice(1)) validateIntentJob(fleet, job, placement);
  } else {
    assert.equal(s.remainingRegion, undefined);
    validateIntentJob(fleet, s.jobs.find((j) => j.group === legacyGroup));
  }
  return { ...result, launch, placement };
}
export function readGroup(fleet, group) {
  assert.ok(fleet.manifest.jobs.some((j) => j.group === group));
  physical(fleet.root);
  const stateRoot = join(fleet.root, group), local = join(stateRoot, `groups-${fleet.manifest.round}`);
  if (!present(stateRoot)) return { group, outcome: "missing" };
  physical(stateRoot);
  if (!present(local)) return { group, outcome: "ambiguous" };
  physical(local);
  const bytes = regular(join(local, "state.json"), 1024 * 1024), state = controllerState(JSON.parse(bytes), fleet.manifest.round,
    { priorSelection: fleet.priorSelection });
  assert.equal(state.schema, "benchmark-dedicated-group-host/v1");
  assert.equal(state.group, group); assert.deepEqual(state.fleet, fleet.manifest);
  assert.deepEqual(state.provider, fleet.manifest.provider);
  if (stagedFleet(fleet.manifest) && group !== fleet.manifest.jobs[0].group) {
    const intent = readRemainingIntent(fleet);
    assert.deepEqual(state.remainingPlacement, { region: intent.placement.region, intentSha256: intent.sha256 },
      "group-state-remaining-placement-differs");
  }
  return { group, stateRoot, local, state, stateSha256: digest(bytes), outcome: present(join(local, "operation.lock")) ? "busy"
    : ["creating", "preparing", "starting", "running", "collected", "retired"].includes(state.status) ? "available" : "ambiguous" };
}

export function notCreated(fleet, saved, lock) {
  if (!fleet.manifest.single || lock !== null || !present(join(fleet.root, "launch-intent.json"))) return false;
  if (saved.outcome !== "missing" && (saved.state?.status !== "reserved" || saved.outcome !== "ambiguous"
      || present(join(saved.stateRoot, ".groups-launch.lock")) || present(join(saved.local, "stream-recovery.lock")))) return false;
  readLaunchIntent(fleet);
  // Create requires a durable binding before any provider dispatch. A settled
  // launch with no child directory, or a reservation still before that binding,
  // cannot have sent create. Never accept "creating" or missing state in a child.
  return true;
}

const createQuarantineFile = "create-quarantine.json";
const quarantineWitnessFile = "create-quarantine-witness.json";
const externalFailedHostFile = "external-failed-host.json";
const quarantineWitnessed = "quarantined create witnessed in provider inventory; reconcile before allocating";
const quarantineJson = (bytes) => {
  try { return JSON.parse(bytes); } catch { throw new Error("invalid create quarantine evidence"); }
};

// Read-only candidate for an operator who has accounted for the entire local
// controller tree. Dead lock owners alone do not prove that tree has settled.
export function unacknowledgedCreateBinding(fleet) {
  return unboundCreateBinding(fleet);
}

function unboundCreateBinding(fleet, { report = false, removed = false } = {}) {
  const { root, manifest, manifestSha256 } = fleet, { round, single } = manifest;
  assert.ok(single, "create quarantine requires an independent attempt");
  const { group } = single, { state, stateRoot, local, stateSha256 } = readGroup(fleet, group);
  assert.ok(state?.status === "creating" && !state.id && !state.createErrored && !state.createContradicted
    && (removed ? state.createPending : !state.createPending),
  removed ? "external failure requires an unbound posted create" : "create quarantine requires an unbound create without a posted ID");
  if (removed) {
    assert.ok(Object.keys(state).every((k) => [
      "schema", "round", "commit", "token", "name", "tag", "unit", "host", "selection", "group", "fleet", "createdAt",
      "status", "provider", "fullGroupQualified", "benchPackage", "gitSource", "trixieUpstream", "skipHostChromium", "quietBootstrap",
      "rootSessionDiagnostic", "boundedBootstrapApt", "suspendBootstrapNeedrestart", "nobleSecurityMirror", "sshKeepalive",
      "control", "createIntentAt", "createPending",
    ].includes(k)), "external posted create cannot claim setup or collection");
  }
  assert.ok(!state.control || state.control.ledger.length === 0 && state.control.sealed.length === 0
    && (!state.control.monitor || state.control.monitor.phase === "pending" && !state.control.monitor.registrationSha256),
    "create quarantine cannot hide guest control");
  assert.ok(isDeepStrictEqual(readdirSync(stateRoot).sort(), [".groups-launch.lock", `groups-${round}`])
    && isDeepStrictEqual(readdirSync(local).sort(), ["operation.lock", "state.json"]), "create quarantine child files differ");
  const intent = readLaunchIntent(fleet), batch = reportBatch(fleet);
  assert.ok(batch && batch !== "busy", "create quarantine requires the original dead batch owner");
  const { pid, approvalSha256 } = batchLock(batch.bytes);
  assert.equal(approvalSha256, intent.approvalSha256, "create quarantine requires the original batch approval");
  const launchPath = join(stateRoot, ".groups-launch.lock"), operationPath = join(local, "operation.lock");
  const launch = lockEvidence(launchPath), operation = lockEvidence(operationPath);
  assert.ok(isDeepStrictEqual(quarantineJson(launch.bytes), { pid, round }), "create quarantine launch lock differs");
  const owner = quarantineJson(operation.bytes);
  assert.ok(isDeepStrictEqual(owner, { pid, at: owner?.at }), "create quarantine operation lock differs");
  assert.ok(Number.isFinite(Date.parse(owner.at)) && new Date(owner.at).toISOString() === owner.at
    && Date.parse(owner.at) <= Date.parse(state.createIntentAt), "create quarantine requires original operation custody");
  const dir = join(root, "receipts"); physical(dir);
  if (!report) assert.ok(!present(join(dir, quarantineWitnessFile)), quarantineWitnessed);
  const entries = readdirSync(dir).filter((file) => removed ? file !== externalFailedHostFile
    : file !== createQuarantineFile && !(report && file === quarantineWitnessFile));
  assert.equal(entries.length, 1, "create quarantine requires exactly one original detach outcome");
  assert.ok(new RegExp(`^detach-[a-f0-9]{16}-${group}\\.json$`).test(entries[0]), "create quarantine detach outcome name differs");
  const failureBytes = regular(join(dir, entries[0]), 4096), failure = quarantineJson(failureBytes);
  const diagnostic = providerDiagnostic(failure?.providerDiagnostic);
  assert.equal(diagnostic?.code, removed ? "create-action-request" : "create-request",
    removed ? "external failure requires a lost create-action read" : "create quarantine requires an unacknowledged POST diagnostic");
  assert.ok(isDeepStrictEqual(failure, { group, outcome: "error", error: "group-operation-failed", uncertain: true,
    providerDiagnostic: diagnostic, controllerStage: "provider-settlement" }), "create quarantine detach outcome differs");
  assert.ok(sameReportBatch(batch, reportBatch(fleet)) && sameChildLocks(local,
    [{ ...launch, path: launchPath }, { ...operation, path: operationPath }]),
    "create quarantine custody changed");
  assert.equal(readGroup(fleet, group).stateSha256, stateSha256, "create quarantine state changed");
  return { round, group, accountId: manifest.provider.accountId, manifestSha256, stateSha256, launchSha256: intent.sha256,
    failureSha256: digest(failureBytes), batchLockSha256: batch.sha256, launchLockSha256: launch.sha256, operationLockSha256: operation.sha256 };
}

export function readCreateQuarantine(fleet, { report = false } = {}) {
  const dir = join(fleet.root, "receipts");
  if (!fleet.manifest.single || !present(dir)) return;
  physical(dir);
  const path = join(dir, createQuarantineFile), witness = join(dir, quarantineWitnessFile);
  if (!present(path)) {
    assert.ok(!present(witness), "create quarantine witness has no quarantine record");
    return;
  }
  const bytes = regular(path, 8192), record = quarantineJson(bytes), binding = unboundCreateBinding(fleet, { report });
  assert.ok(typeof record?.localCustodyProofSha256 === "string" && /^[a-f0-9]{64}$/.test(record.localCustodyProofSha256),
    "operator tree-custody proof digest required");
  assert.ok(isDeepStrictEqual(record, { schema: "benchmark-create-quarantine/v1", binding, localCustodyProofSha256: record.localCustodyProofSha256 }),
    "create quarantine binding differs");
  const { state } = readGroup(fleet, binding.group);
  assert.equal(digest(regular(join(fleet.root, binding.group, `groups-${binding.round}`, "state.json"), 1024 * 1024)), binding.stateSha256,
    "create quarantine state changed");
  const sha256 = digest(bytes);
  let witnessSha256;
  if (present(witness)) {
    assert.ok(report, quarantineWitnessed);
    const bytes = regular(witness, 4096), row = quarantineJson(bytes), id = row?.dropletId;
    assert.ok(typeof id === "string" && /^[1-9]\d{0,15}$/.test(id) && Number.isSafeInteger(Number(id))
      && isDeepStrictEqual(row, { schema: "benchmark-create-quarantine-witness/v1", quarantineSha256: sha256, dropletId: id }),
    "create quarantine witness differs");
    witnessSha256 = digest(bytes);
  }
  return { round: binding.round, group: binding.group, root: fleet.root, accountId: binding.accountId,
    sha256, nameSha256: digest(state.name), tagSha256: digest(state.tag), ...(witnessSha256 ? { witnessSha256 } : {}) };
}

export function replacementQuarantine(rows, group, sha256) {
  if (sha256 === undefined) return undefined;
  const same = rows.filter((row) => row.group === group);
  assert.ok(same.length === 1 && same[0].sha256 === sha256, "replacement requires exactly one matching create quarantine");
  return same[0];
}

export function recheckCreateQuarantine(root, row, selection) {
  const replacement = row.sha256 === selection.single.replacesQuarantineSha256
    && Number(row.round.slice(1)) < Number(selection.round.slice(1));
  assert.ok(dirname(row.root) === root && (row.group !== selection.single.group || replacement)
    && row.accountId === selection.provider.accountId, "create quarantine permits only other groups or its exact replacement in the saved account");
  assert.ok(isDeepStrictEqual(readCreateQuarantine(readFleet(row.root, row.round, { priorSelection: true })), row), "create quarantine changed");
}

// The worker projects trusted sightings even from a response that cannot prove absence.
export function checkQuarantineCensus(root, quarantined, selection, rows) {
  const text = (value) => typeof value === "string" && value.length > 0;
  assert.ok(rows.every((d) => Number.isSafeInteger(d?.id) && d.id > 0 && (d.name === undefined || text(d.name))
    && (d.tags === undefined || Array.isArray(d.tags) && d.tags.every(text))), "invalid create quarantine census rows");
  for (const { id, name, tags } of rows) {
    const nameSha256 = name === undefined ? undefined : digest(name), tagSha256s = new Set(tags?.map(digest));
    const match = quarantined.find((row) => row.nameSha256 === nameSha256 || tagSha256s.has(row.tagSha256));
    if (!match) continue;
    try {
      recheckCreateQuarantine(root, match, selection);
      durable(join(match.root, "receipts", quarantineWitnessFile), `${JSON.stringify({
        schema: "benchmark-create-quarantine-witness/v1", quarantineSha256: match.sha256, dropletId: String(id),
      })}\n`);
    } catch (cause) {
      throw Object.assign(new Error("quarantined create witness not published; retain operation custody", { cause }), { controlUncertain: true });
    }
    throw new Error(quarantineWitnessed);
  }
}

// A running status without sealed bootstrap and monitor custody proves nothing.
export function supervisedHost(saved, phase, { pid = process.pid, peer = false } = {}) {
  const s = saved?.state, monitor = s?.control?.monitor;
  if (s?.status !== "running" || s.deletionIntentAt || s.destroyedAt || monitor?.phase !== phase
    || !s.control.sealed.includes("bootstrap") || s.control.ledger.filter((r) => r.request.epoch === "bootstrap").at(-1)?.code !== 0) return;
  const at = (name) => join(saved.local, name);
  if (present(at("monitor-invalid.json"))) return;
  if (phase === "live") {
    if (saved.outcome !== "busy" || present(at("monitor-terminal.json")) || present(at("monitor-local-closed.json"))) return;
    for (const lock of [at("operation.lock"), join(saved.stateRoot, ".groups-launch.lock")])
      if (JSON.parse(regular(lock, 1024)).pid !== pid) return;
    if (peer && (!s.bootstrapReady || !s.launchHostKeySha256 || present(at("stream-recovery.lock")) || !livePeerLease(saved.local, s))) return;
  } else {
    if (saved.outcome !== "available" || present(join(saved.stateRoot, ".groups-launch.lock"))
      || !present(at("monitor-terminal.json")) || !present(at("monitor-local-closed.json"))) return;
    streamRecoveryReady(saved.local, monitor); // Collection itself enforces elapsed lease.
  }
  const reg = JSON.parse(regular(at("monitor-registration.json"), 131072));
  if (reg.id !== monitor.id || digest(JSON.stringify(reg)) !== monitor.registrationSha256
    || reg.binding?.round !== s.round || reg.binding.commit !== s.commit || reg.binding.token !== s.token || reg.binding.helperSha256 !== s.control.helperSha256) return;
  return { id: s.id, ip: s.ip, registration: monitor.registrationSha256 };
}

export function continuationPeer(fleet) {
  const { root, manifest, manifestSha256 } = fleet, { single, round } = manifest;
  assert.ok(single, "only an independent group can be a continuation peer");
  const intent = readLaunchIntent(fleet), batch = join(root, ".fleet-operation.lock");
  const bytes = regular(batch, 1024), { pid, approvalSha256, ...rest } = JSON.parse(bytes);
  assert.deepEqual(rest, {});
  assert.ok(Number.isSafeInteger(pid) && pid > 0);
  assert.equal(approvalSha256, intent.approvalSha256, "peer batch does not own its launch intent");
  assert.equal(intent.subject.continuation?.indexSha256, single.indexSha256);
  process.kill(pid, 0); // The stream lease alone does not prove the controller still exists.
  const saved = readGroup(fleet, single.group), host = supervisedHost(saved, "live", { pid, peer: true });
  assert.ok(host, "peer supervision not confirmed");
  assert.ok(regular(batch, 1024).equals(bytes), "peer batch lock changed");
  return { proof: { root, round, manifestSha256, intentSha256: intent.sha256, ...host }, state: saved.state };
}

const retainedDownloadFile = "retained-download.json";
const retainedAbandonmentFile = "retained-download-abandonment.json";
const retiredDownloadFile = "retained-download-retired.json";
const archiveObservation = "results.tgz.expected.sha256";
const retainedPin = ({ sha256, stamp }) => digest(JSON.stringify([sha256, stamp.map(String)]));

function retainedDownloadConflict(name) {
  if (name === "operation.lock" || name === "results.tgz.download" || name === archiveObservation) return false;
  const key = name.toLowerCase().replace(/[. ]+$/, "");
  return key === "monitor-invalid.json" || key.endsWith(".lock") || key.startsWith("state.json.")
    || key === "results.tgz" || key.startsWith("results.tgz.");
}

// This binds local records only. The successor must independently see the
// exact owned allocation in its complete provider census.
export function retainedDownloadBinding(fleet) {
  const { root, manifest, manifestSha256 } = fleet, { single, round } = manifest;
  assert.ok(single && !single.offlineHandoff, "retained download requires a monitored independent group");
  const { local, stateRoot, state, stateSha256, outcome } = readGroup(fleet, single.group);
  assert.ok(outcome === "busy" && state?.status === "running" && state.id && state.ip && state.createIntentAt
    && state.bootstrapReady && state.launchHostKeySha256 && !state.archiveSha256 && !state.evidence
    && !state.validation && !state.collectedAt && !state.deletionIntentAt && !state.destroyedAt,
  "retained download requires an uncollected bound group");
  const noConflicts = () => {
    const names = readdirSync(local);
    assert.ok(!present(join(root, ".fleet-operation.lock")) && !present(join(stateRoot, ".groups-launch.lock"))
      && ![externalFailedHostFile, createQuarantineFile, quarantineWitnessFile].some((name) => present(join(root, "receipts", name)))
      && !names.some(retainedDownloadConflict),
    "retained download has conflicting launch, recovery or collection custody");
    return names.includes(archiveObservation);
  };
  const hasObservation = noConflicts();
  const snapshot = () => {
    const operations = lockEvidence(join(local, "operation.lock"));
    const { pid, at, ...extra } = JSON.parse(operations.bytes);
    assert.deepEqual(extra, {}, "retained download operation lock differs");
    assert.ok(Number.isSafeInteger(pid) && pid > 0 && Number.isFinite(Date.parse(at))
      && new Date(at).toISOString() === at, "retained download operation owner required");
    assert.throws(() => process.kill(pid, 0), { code: "ESRCH" }, "retained download collector PID is not absent");
    const files = Object.fromEntries(["monitor-registration.json", "monitor-terminal.json", "monitor-local-closed.json",
      "results.tgz.download", "known_hosts"].map((name) => [name, lockEvidence(join(local, name), 131072)]));
    if (hasObservation) {
      const observation = lockEvidence(join(local, archiveObservation), 128);
      full(observation.bytes.toString("latin1"), /[a-f0-9]{64}  results\.tgz\n/, "retained download archive hash observation invalid");
      files[archiveObservation] = observation;
    }
    const closed = JSON.parse(files["monitor-local-closed.json"].bytes);
    assert.ok(Date.parse(at) >= closed.closedAtMs && Date.parse(at) >= Date.parse(state.createIntentAt),
      "retained lock must belong to the later collection");
    assert.equal(files.known_hosts.sha256, state.launchHostKeySha256, "retained download host key differs");
    return { operations, files, journal: fileHash(join(local, "monitor-journal.jsonl"), streamLimits.journalBytes) };
  };
  const first = snapshot(), { registration } = retainedTerminalDownload(local, state), last = snapshot();
  assert.equal(readGroup(fleet, single.group).stateSha256, stateSha256, "retained download state changed");
  assert.ok(stillSame(first.operations, last.operations) && first.journal === last.journal
    && Object.keys(first.files).every((name) => stillSame(first.files[name], last.files[name])),
  "retained download records changed");
  const intentSha256 = readLaunchIntent(fleet).sha256;
  assert.equal(noConflicts(), hasObservation, "retained download archive hash observation changed");
  return { group: single.group, round, manifestSha256, stateSha256, intentSha256,
    id: state.id, ip: state.ip, registration: digest(JSON.stringify(registration)), operation: retainedPin(first.operations),
    files: Object.fromEntries(Object.entries(first.files).map(([name, value]) => [name, retainedPin(value)])), journal: first.journal };
}

export function retainedDownloadPeer(fleet) {
  const path = join(fleet.root, "receipts", retainedDownloadFile);
  const abandonedPath = join(fleet.root, "receipts", retainedAbandonmentFile);
  if (!present(path)) {
    assert.ok(!present(abandonedPath), "retained download abandonment requires its original receipt");
    return;
  }
  const receipt = lockEvidence(path, 8192), record = JSON.parse(receipt.bytes);
  full(record?.operatorProofSha256, /[a-f0-9]{64}/, "retained download operator proof");
  const abandonment = present(abandonedPath) ? lockEvidence(abandonedPath, 8192) : undefined;
  let replacement;
  if (abandonment) {
    const abandoned = JSON.parse(abandonment.bytes), { successorRound, operatorProofSha256 } = abandoned;
    assert.deepEqual(abandoned, { schema: "benchmark-retained-download-abandonment/v1", retainedReceiptSha256: receipt.sha256,
      successorRound: roundName(successorRound), operatorProofSha256: full(operatorProofSha256, /[a-f0-9]{64}/, "abandonment operator proof") },
    "retained download abandonment binding differs");
    assert.ok(Number(successorRound.slice(1)) > Number(fleet.manifest.round.slice(1))
      && operatorProofSha256 !== record.operatorProofSha256, "retained download abandonment requires a separately reviewed higher round");
    replacement = { round: successorRound, receipt: abandonment.sha256 };
  }
  const binding = retainedDownloadBinding(fleet);
  assert.deepEqual(record, { schema: "benchmark-retained-download/v1", binding, operatorProofSha256: record.operatorProofSha256 },
    "retained download binding differs");
  const { state, stateSha256 } = readGroup(fleet, binding.group);
  assert.equal(stateSha256, binding.stateSha256, "retained download state changed");
  assert.ok(stillSame(receipt, lockEvidence(path, 8192)), "retained download receipt changed");
  assert.ok(abandonment ? stillSame(abandonment, lockEvidence(abandonedPath, 8192)) : !present(abandonedPath),
    "retained download abandonment changed");
  return { proof: { kind: "retained-download", root: fleet.root, ...binding, receipt: receipt.sha256,
    ...(replacement ? { replacement } : {}) }, state };
}

export function retainedReplacementIntent(fleet, peer, provider) {
  const { single } = fleet.manifest;
  assert.ok(single?.group === peer.group && !single.offlineHandoff && fleet.manifest.provider.accountId === provider.accountId,
    "retained download replacement must be monitored in the original account");
  const intent = readLaunchIntent(fleet), approved = intent.subject.continuation;
  assert.equal(approved?.indexSha256, single.indexSha256, "retained download replacement continuation changed");
  assert.deepEqual(approved?.peers?.filter(({ root }) => root === peer.root), [peer],
    "named replacement launch did not approve this retained receipt");
  return intent;
}

// This binds operator evidence about an already removed host, not a native
// result. Creation still requires a fresh complete same-account census.
export function readRetiredDownload(fleet, retained) {
  const dir = join(fleet.root, "receipts"), path = join(dir, retiredDownloadFile);
  if (!present(path)) return;
  physical(dir);
  const receipt = lockEvidence(path, 8192), record = quarantineJson(receipt.bytes);
  const { proof, state } = retained ?? retainedDownloadPeer(fleet) ?? {};
  assert.ok(proof?.replacement, "retained download retirement requires an abandoned download");
  const replacement = readFleet(join(dirname(fleet.root), `${proof.group}--${proof.replacement.round}`),
    proof.replacement.round, { priorSelection: true });
  const { state: successor } = readGroup(replacement, proof.group);
  assert.ok(successor?.id && successor.id !== proof.id && successor.createIntentAt
    && replacement.manifest.single?.indexSha256 === fleet.manifest.single.indexSha256,
  "retained download retirement requires the bound replacement");
  const replacementLaunch = retainedReplacementIntent(replacement, proof, fleet.manifest.provider);
  const archiveSha256 = full(record?.archiveSha256, /[a-f0-9]{64}/, "retained download retirement archive hash");
  const operatorProofSha256 = full(record?.operatorProofSha256, /[a-f0-9]{64}/, "retained download retirement operator proof");
  for (const [name, sha256] of [[retainedDownloadFile, proof.receipt], [retainedAbandonmentFile, proof.replacement.receipt]]) {
    const earlier = lockEvidence(join(dir, name), 8192);
    assert.equal(earlier.sha256, sha256, "retained download retirement source receipt changed");
    assert.notEqual(operatorProofSha256, JSON.parse(earlier.bytes).operatorProofSha256,
      "retained download retirement requires a new operator proof");
  }
  if (Object.hasOwn(proof.files, archiveObservation)) {
    const { local } = readGroup(fleet, proof.group);
    const observation = lockEvidence(join(local, archiveObservation), 128);
    assert.equal(retainedPin(observation), proof.files[archiveObservation], "retained download archive hash observation changed");
    assert.equal(observation.bytes.toString("latin1"), `${archiveSha256}  results.tgz\n`, "retired download differs from its saved archive hash");
  }
  assert.deepEqual(record, {
    schema: "benchmark-retained-download-retired/v1", retainedReceiptSha256: proof.receipt,
    abandonmentSha256: proof.replacement.receipt, replacementLaunchSha256: replacementLaunch.sha256,
    archiveSha256, operatorProofSha256,
  }, "retained download retirement binding differs");
  assert.ok(stillSame(receipt, lockEvidence(path, 8192)), "retained download retirement receipt changed");
  const { round, group, id, manifestSha256, stateSha256, intentSha256: launch } = proof;
  return { round, group, id, manifestSha256, stateSha256, launch, root: fleet.root, accountId: state.provider.accountId,
    nameSha256: digest(state.name), tagSha256: digest(state.tag), externalFailureSha256: receipt.sha256, retiredDownload: true };
}

export function settledRetainedReplacement(root, indexSha256, provider, peer, { recordsOnly = false } = {}) {
  const round = peer.replacement?.round, group = peer.group;
  assert.ok(round && dirname(peer.root) === root, "retained download requires its exact named replacement");
  const slot = join(root, `${group}--${round}`);
  const read = () => {
    const fleet = readFleet(slot, round, { priorSelection: true }), saved = readGroup(fleet, group);
    const { state, local, stateSha256 } = saved;
    assert.ok(fleet.manifest.single?.indexSha256 === indexSha256 && saved.outcome === "available"
      && state.status === "retired" && state.retirement.kind === "native-failed" && state.control?.monitor?.phase === "closed"
      && state.id && state.id !== peer.id && state.createIntentAt && state.deletionIntentAt && state.destroyedAt
      && Date.parse(state.createIntentAt) <= Date.parse(state.deletionIntentAt)
      && Date.parse(state.deletionIntentAt) <= Date.parse(state.destroyedAt),
    "named replacement has no settled monitored native-failure retirement");
    handoffLocks(local, false, true);
    const intent = retainedReplacementIntent(fleet, peer, provider);
    return { saved, snapshot: { round, group, manifestSha256: fleet.manifestSha256, stateSha256, launch: intent.sha256,
      accountId: provider.accountId, id: state.id, nameSha256: digest(state.name), tagSha256: digest(state.tag) } };
  };
  const { saved, snapshot } = read();
  const { record: receipt, terminalSha256 } = recordsOnly ? verifySettledNativeRetirement(saved.local, saved.state)
    : { record: verifyFailedNativeRetirement(saved.local, saved.state) };
  // An ordinary monitored receipt must replay the grouped evidence, not use the
  // historical ungrouped path. The other receipt versions verify their own scope.
  if (receipt.schema === "benchmark-failed-native-retirement/v1")
    assert.equal(receipt.capture.controllerCommit, saved.state.commit, "named replacement retirement is not native grouped evidence");
  const deletionAt = Date.parse(saved.state.deletionIntentAt), final = receipt.fence ?? receipt;
  assert.ok(final.finishedAtMs <= deletionAt && deletionAt < final.startedAtMs + 60000, "named replacement deletion proof window differs");
  assert.deepEqual(read().snapshot, snapshot, "named replacement retirement changed");
  return { snapshot, ...(terminalSha256 && receipt.schema !== "benchmark-failed-native-retirement/v3"
    ? { ordinaryTerminal: { ...snapshot, root: slot, receiptSha256: saved.state.retirement.evidenceSha256, terminalSha256 } } : {}) };
}

const higherThan = (round, earlier) => Number(round?.slice(1)) > Number(earlier.slice(1));

export function assertContinuationPeerGroups(peers, selected, settled = new Map()) {
  const groups = new Map(selected ? [[selected.group, selected.round]] : []), abandonedGroups = new Map();
  for (const { group, proof } of peers) {
    if (proof.replacement) {
      assert.ok(!abandonedGroups.has(group), "duplicate retained download abandonment");
      abandonedGroups.set(group, proof.replacement.round);
    } else {
      assert.ok(!groups.has(group), "duplicate continuation group");
      groups.set(group, proof.round);
    }
  }
  for (const [group, successor] of abandonedGroups)
    assert.ok(!groups.has(group) || groups.get(group) === successor
      || settled.get(group)?.round === successor && higherThan(groups.get(group), successor),
    "retained download permits only its named replacement round until verified retirement");
}

export function recheckContinuationPeers(root, indexSha256, provider, group, peers = [], round, replacement) {
  // The selected group cannot have an ordinary peer, but each group can
  // contribute one abandoned allocation in addition to its ordinary host.
  assert.ok(Array.isArray(peers) && peers.length < 2 * selection().groups.length, "too many continuation peers");
  const bound = [], ids = new Set(), ips = new Set(), settled = new Map();
  const current = peers.map((proof) => {
    assert.equal(dirname(proof.root), root, "peer belongs to another continuation");
    const fleet = readFleet(proof.root, proof.round, { priorSelection: true });
    const { single } = fleet.manifest;
    assert.equal(single?.indexSha256, indexSha256, "peer continuation index changed");
    assert.equal(fleet.manifest.provider.accountId, provider.accountId, "peer belongs to another provider account");
    if (proof.kind === "retained-download")
      assert.ok(!present(join(fleet.root, "receipts", retiredDownloadFile)), "retained download is retired");
    const peer = proof.kind === "retained-download" ? retainedDownloadPeer(fleet) : continuationPeer(fleet);
    assert.deepEqual(peer?.proof, proof, "approved peer changed");
    bound.push({ group: single.group, proof });
    assert.ok(!ids.has(proof.id) && !ips.has(proof.ip), "duplicate continuation peer host");
    ids.add(proof.id); ips.add(proof.ip);
    return { fleet, ...peer };
  });
  for (const { fleet, proof } of current) {
    if (!proof.replacement) continue;
    const selected = proof.group === group;
    const live = current.find(({ proof: p, fleet: f }) => f.manifest.single.group === proof.group && !p.replacement);
    if (!higherThan(selected ? round : live?.proof.round, proof.replacement.round)) continue;
    const approved = selected ? replacement
      : readLaunchIntent(live.fleet).subject.continuation?.settledRetainedReplacement;
    if (!approved) continue; // An older approval cannot acquire the new authority.
    const { snapshot } = settledRetainedReplacement(root, indexSha256, provider, proof, { recordsOnly: !selected });
    assert.deepEqual(approved, snapshot, "approved retained replacement retirement changed");
    assert.deepEqual(retainedDownloadPeer(readFleet(fleet.root, proof.round, { priorSelection: true }))?.proof, proof,
      "approved peer changed while checking named replacement retirement");
    settled.set(proof.group, snapshot);
  }
  if (replacement !== undefined) assert.ok(settled.has(group), "settled replacement approval requires the original retained peer");
  assertContinuationPeerGroups(bound, { group, round }, settled);
  return current.map(({ proof, state }) => proof.group === group && proof.replacement
    ? { ...state, [retainedDownloadReplacement]: settled.has(group) ? round : proof.replacement.round } : state);
}

// A new higher attempt cannot use an approval beside a newly appeared slot,
// or beside an intervening attempt whose approved state or launch has changed.
export function recheckRetainedRetryHistory(root, indexSha256, manifest, replacement, { priorAttempts, indexedCustody }, preparing = false) {
  const { group } = manifest.single;
  assert.ok(!manifest.single.offlineHandoff && replacement.group === group);
  // Indexed custody is checked separately. An indexed and a local attempt
  // can share a round, but their exact fleet manifests cannot be the same.
  const indexedManifests = new Set(indexedCustody.map(({ manifestSha256 }) => manifestSha256));
  const approved = priorAttempts.filter(({ round, manifestSha256 }) => !indexedManifests.has(manifestSha256)
    && higherThan(round, replacement.round) && higherThan(manifest.round, round));
  const remaining = new Map(approved.map((row) => [row.round, row]));
  assert.equal(remaining.size, approved.length, "duplicate approved retained retry history");
  const selected = `${group}--${manifest.round}`;
  if (preparing) {
    physical(join(root, selected));
    assert.deepEqual(readdirSync(join(root, selected)), [".fleet-operation.lock"], "proposed retained retry slot is not empty");
  }
  for (const name of readdirSync(root)) {
    const [g, round, ...rest] = name.split("--");
    if (g !== group || !round || name === selected || !higherThan(round, replacement.round)) continue;
    assert.ok(!rest.length && higherThan(manifest.round, round), "unexpected higher retained retry slot");
    const slot = join(root, name);
    physical(slot);
    const prior = remaining.get(round);
    if (!prior && !readdirSync(slot).length) continue; // No reservation was saved after placement refusal.
    const fleet = readFleet(slot, round, { priorSelection: true });
    assert.ok(prior && fleet.manifest.single?.group === group && fleet.manifest.single.indexSha256 === indexSha256
      && fleet.manifest.provider.accountId === replacement.accountId && fleet.manifest.commit === prior.commit
      && fleet.manifestSha256 === prior.manifestSha256, "prior higher retained retry changed");
    if (prior.launch === undefined) {
      // A consumed no-create attempt may have no state, but always has an intent.
      assert.ok(prior.stateSha256 === undefined && manifestOnly(fleet), "prior higher retained retry is no longer manifest-only");
    } else {
      const saved = readGroup(fleet, group);
      assert.ok(readLaunchIntent(fleet).sha256 === prior.launch && saved.stateSha256 === prior.stateSha256,
        "prior higher retained retry changed");
      if (!saved.state || saved.state.status === "reserved")
        assert.ok(notCreated(fleet, saved, fleetBatchLock(fleet.root)), "prior higher retained retry no-create custody changed");
    }
    remaining.delete(round);
  }
  assert.equal(remaining.size, 0, "approved higher retained retry slot is missing");
  const index = continuationIndex(root);
  assert.equal(digest(index), indexSha256, "continuation index changed");
  for (const { root: saved, round, archives } of JSON.parse(index)) {
    const fleet = readFleet(saved, round, { priorSelection: true });
    if (!fleet.manifest.jobs.some((job) => job.group === group)) continue;
    const state = readGroup(fleet, group).state;
    assert.ok(!Object.hasOwn(archives, group) && state?.validation?.status !== "verified", "group already verified or pinned; never allocate again");
  }
}

function evidenceSnapshot(job, retainPins) {
  physical(job.local);
  const s = job.state, extracted = join(job.local, s.evidence), archive = join(job.local, "results.tgz");
  const archiveIdentity = retainPins && evidenceFileIdentity(archive);
  assert.equal(fileHash(archive), s.archiveSha256);
  if (retainPins) {
    const archiveUnchanged = () => assert.ok(evidenceFileIdentity(archive) === archiveIdentity, "historical Catalog archive changed");
    archiveUnchanged();
    const treeUnchanged = pinEvidenceTree(extracted, s.evidenceSha256, "historical Catalog extraction changed");
    retainPins({ archiveUnchanged, treeUnchanged });
  } else assert.equal(treeHash(extracted), s.evidenceSha256);
  assert.equal(digest(regular(join(job.local, "state.json"), 1024 * 1024)), job.stateSha256);
  return { stateSha256: job.stateSha256, archiveSha256: s.archiveSha256, evidenceSha256: s.evidenceSha256 };
}

function setupRetryIdle({ local, stateRoot, outcome }) {
  assert.ok(!present(join(local, "stream-recovery.lock")), "group recovery remains active");
  assert.ok(outcome === "available" && !present(join(local, "operation.lock"))
    && !present(join(stateRoot, ".groups-launch.lock")), "unresolved custody for the selected group");
}

function checkSetupRetryRecords({ local, state, stateSha256 }) {
  physical(local);
  assert.equal(digest(regular(join(local, "state.json"), 1024 * 1024)), stateSha256, "setup retirement state changed during replay");
  assert.equal(digest(regular(join(local, failedSetupRetirementFile), state.control ? 8 * 1024 * 1024 : 4096)),
    state.retirement.evidenceSha256, "setup retirement receipt changed during replay");
}

export function verifySetupRetry(saved) {
  setupRetryIdle(saved);
  const record = verifyFailedSetupRetirement(saved.local, saved.state);
  if (record) {
    absentLaunchLocks(saved.local, false, true);
    const fleet = readFleet(dirname(saved.stateRoot), saved.state.round, { priorSelection: true });
    assert.equal(readLaunchIntent(fleet).sha256, record.launch, "absent launch intent differs");
  }
  checkSetupRetryRecords(saved);
  setupRetryIdle(saved);
}

export function recheckSetupRetirement(root, row, indexedCustody, { evidence = true } = {}) {
  const fleet = readFleet(row.root, row.round, { priorSelection: true });
  assert.equal(fleet.manifestSha256, row.manifestSha256, "prior setup retirement manifest changed");
  if (fleet.manifest.single) {
    assert.equal(dirname(fleet.root), root, "setup retirement belongs to another continuation");
    assert.equal(fleet.manifest.single.group, row.group);
  } else assert.ok(indexedCustody.some(({ root, manifestSha256 }) => root === fleet.root && manifestSha256 === row.manifestSha256),
    "setup retirement is not in the approved index");
  assert.equal((fleet.manifest.single || stagedFleet(fleet.manifest)) && present(join(fleet.root, "launch-intent.json"))
    ? readLaunchIntent(fleet).sha256 : undefined, row.launch,
    "prior setup retirement launch changed");
  const saved = readGroup(fleet, row.group);
  assert.ok(saved.stateSha256 === row.stateSha256 && saved.state?.status === "retired" && saved.state.destroyedAt
    && saved.state.retirement?.kind === "setup-failed",
    "prior setup retirement reservation changed");
  if (evidence) verifySetupRetry(saved);
  const checkBatch = () => {
    const batch = fleetBatchLock(fleet.root);
    assert.equal(batch && digest(batch), row.batchSha256, "prior setup retirement fleet lock changed");
  };
  const check = () => {
    if (!saved.state.deletionIntentAt) {
      if (evidence) verifySetupRetry(saved);
      else absentLaunchLocks(saved.local, false, true);
    }
    checkSetupRetryRecords(saved);
    checkBatch();
    setupRetryIdle(saved);
  };
  if (evidence) checkBatch();
  else check();
  return check;
}

// Absence of an old ID in the provider account is necessary but not sufficient:
// the terminal attempt named in the approval must still be idle and unchanged.
export function recheckSetupAttempt(root, row, successor, { selectedGroup = successor?.single?.group, recordsOnly = false } = {}) {
  assert.equal(dirname(row.root), root, "setup attempt belongs to another continuation");
  const idleAttempt = () => {
    const fleet = readFleet(row.root, row.round, { priorSelection: true });
    assert.equal(fleet.manifest.single?.group, row.group);
    if (successor?.single?.group === row.group) {
      assert.ok(Number(successor.round.slice(1)) > Number(row.round.slice(1)), "failed setup requires a higher round");
      assert.notEqual(successor.commit, fleet.manifest.commit, "retry after failed setup requires a different measured commit");
    }
    assert.equal(fleet.manifest.provider.accountId, row.accountId);
    assert.equal(fleet.manifestSha256, row.manifestSha256);
    assert.equal(readLaunchIntent(fleet).sha256, row.launch);
    const saved = readGroup(fleet, row.group);
    assert.equal(saved.stateSha256, row.stateSha256, "setup attempt reservation changed");
    assert.ok(saved.state?.preBootstrapTerminal && saved.state.status === "starting" && saved.state.id === row.id);
    assert.ok(saved.outcome === "available" && !present(join(fleet.root, ".fleet-operation.lock"))
      && !present(join(saved.stateRoot, ".groups-launch.lock")) && !present(join(saved.local, "stream-recovery.lock")),
    "setup attempt recovery started");
    return saved;
  };
  const saved = idleAttempt();
  // A sibling only needs to know the old host is not active. Its create
  // still requires account absence; only retrying this group uses its archive.
  if (recordsOnly || selectedGroup && selectedGroup !== row.group) return idleAttempt;
  evidenceSnapshot(saved);
  const extracted = join(saved.local, saved.state.evidence), campaign = join(extracted, "campaign");
  const marker = full(regular(join(extracted, "exit-code"), 16).toString("utf8"), /[1-9]\d{0,2}\n/, "nonzero setup exit");
  assert.ok(Number(marker.trim()) <= 255, "invalid setup exit");
  if (present(campaign)) { physical(campaign); assert.deepEqual(readdirSync(campaign), [], "setup attempt entered the campaign"); }
  idleAttempt(); // Hashing the archive/tree may overlap the start of collection.
  return idleAttempt;
}

// An operator-reviewed external cleanup never changes the old launch's state
// or grants result or deletion authority. The next create must prove absence.
export function externalFailedHostBinding(fleet, { orphaned = false, stoppedAuditWait = false } = {}) {
  assert.ok(!(orphaned && stoppedAuditWait), "choose one external failure scope");
  return externalFailureBinding(fleet, { orphaned, stoppedAuditWait }).binding;
}

export async function collectedPreplanFailureBinding(fleet, { processStart } = {}) {
  const scope = { collectedPreplan: true };
  const check = () => externalFailureBinding(fleet, scope, undefined, processStart);
  const before = check();
  const { binding } = before;
  const { local, state, stateSha256 } = readGroup(fleet, binding.group);
  assert.ok(stateSha256 === binding.stateSha256, "external pre-campaign state changed during source binding");
  const unchanged = () => assert.ok(isDeepStrictEqual(check(), before), "external pre-campaign custody changed during source binding");
  await verifyGroupedPreplanSourceArchive(local, state, unchanged);
  // Only receipt issuance opens the archive. Replay and dispatch pin metadata.
  unchanged();
  return binding;
}

function terminalFailureSnapshot(fleet, issuance) {
  const { root, path, manifestSha256, manifest: { round, provider, single } } = fleet;
  assert.ok(single?.group === "json-api" && !single.offlineHandoff, "external terminal failure requires a monitored independent JSON API attempt");
  const { group, local, state, stateSha256 } = readGroup(fleet, single.group);
  handoffLocks(local, false, !issuance);
  assert.ok(state?.id && state.ip && state.status === "running" && state.control?.monitor?.phase === "closed"
    && state.launchHostKeySha256 && state.fullGroupQualified === false
    && state.archiveSha256 && state.evidence && state.evidenceSha256
    && isDeepStrictEqual(state.extractionAttempts, [state.evidence])
    && ["validation", "evidenceOutcome", "exitCode", "collectedAt", "retirement", "pendingRetirement", "deletionIntentAt",
      "destroyedAt", "createPending", "createErrored", "createContradicted"].every((key) => state[key] === undefined),
  "external terminal failure requires one uncollected archive and no settlement");
  assert.ok(!present(join(root, "receipts", createQuarantineFile)) && !present(join(root, "receipts", quarantineWitnessFile)),
    "external terminal failure has competing create custody");
  assert.equal(fileHash(path, 1024 * 1024), manifestSha256);
  assert.equal(fileHash(join(local, "known_hosts"), 1024 * 1024), state.launchHostKeySha256, "external terminal launch key differs");
  const monitorFiles = ["monitor-registration.json", "monitor-terminal.json", "monitor-local-closed.json"];
  const monitorSha256 = () => monitorFiles.map((name) => fileHash(join(local, name), 1024 * 1024));
  const monitor = monitorSha256(), { registration, terminal } = sealedMonitor(local, state);
  assert.ok(registration.host.hostname === state.name && new RegExp(`^${round}-[a-f0-9]{16}$`).test(terminal.campaign),
    "external terminal failure has a different host or campaign");
  assert.deepEqual(monitorSha256(), monitor, "external terminal monitor changed during read");
  const launch = readLaunchIntent(fleet).sha256, archive = join(local, "results.tgz");
  const expected = join(local, "results.tgz.expected.sha256"), hashRecord = Buffer.from(`${state.archiveSha256}  results.tgz\n`);
  const observed = lockEvidence(expected, hashRecord.length);
  assert.ok(observed.bytes.equals(hashRecord), "external terminal original archive hash differs");
  const journal = join(local, "monitor-journal.jsonl"), journalIdentity = evidenceFileIdentity(journal);
  verifySealedRetirementJournal(journal, state, terminal);
  assert.equal(evidenceFileIdentity(journal), journalIdentity, "external terminal monitor journal changed");
  const binding = { round, group, accountId: provider.accountId, id: state.id, manifestSha256, stateSha256, launch,
    nameSha256: digest(state.name), tagSha256: digest(state.tag), monitor, journalIdentity,
    remoteHashSha256: observed.sha256, archiveIdentity: evidenceFileIdentity(archive) };
  assert.equal(readGroup(fleet, group).stateSha256, stateSha256, "external terminal reservation changed during read");
  handoffLocks(local, false, !issuance);
  return { binding, state, local };
}

async function verifyTerminalFailureBinding(fleet, allowPublicationRecovery = false) {
  const { binding, state, local } = terminalFailureSnapshot(fleet, true);
  const receipt = join(fleet.root, "receipts", externalFailedHostFile);
  const stage = publicationStage(receipt);
  const recover = allowPublicationRecovery && present(receipt) && present(stage);
  let checkAudit;
  const unchanged = () => {
    if (recover) assert.ok(present(receipt) && present(stage), "interrupted external terminal publication changed");
    else assert.ok(!present(receipt), "external terminal failure already has a receipt");
    assert.deepEqual(terminalFailureSnapshot(fleet, true).binding, binding, "external terminal failure custody changed");
    checkAudit?.();
  };
  unchanged();
  checkAudit = await verifyExternalTerminalFailure(local, state);
  unchanged();
  return { binding, receipt, unchanged, recover };
}

// Both operator-facing receipt entry points can encounter raw JSON exceptions,
// assertion diffs and nested filesystem errors. Only expose fixed stage text.
const terminalFailureMessages = new Set([
  "external terminal failure requires a monitored independent JSON API attempt",
  "external terminal failure requires one uncollected archive and no settlement",
  "external terminal failure has competing create custody",
  "external terminal original archive hash differs",
  "original failed extraction changed",
  "saved stream seal differs",
  "external terminal failure campaign recipe differs",
  "external terminal failure collection manifest differs",
  "external terminal failure registration differs",
  "external terminal failure drain predates seal",
  "external terminal campaign journal differs",
  "external terminal failure requires a recorded unsuccessful command and sealed failed outcome",
  "external terminal timing requires an accepted audit and reserved output",
  "external terminal audit delivery differs",
  "external terminal monitor audit differs",
  "external terminal timing phase seal differs",
  "external terminal command lifetime differs",
  "external terminal preparation differs",
  "external terminal failure already has a receipt",
  "external terminal failure custody changed",
  "external failure operator proof required",
  "interrupted publication digest differs",
  "interrupted external terminal publication changed",
]);
function terminalFailureRefusal(error) {
  const message = typeof error?.message === "string" ? error.message.split("\n", 1)[0] : "";
  return new Error(terminalFailureMessages.has(message) ? message : "external terminal failure evidence unreadable or differs");
}

export async function terminalFailureBinding(fleet) {
  try { return (await verifyTerminalFailureBinding(fleet)).binding; }
  catch (error) { throw terminalFailureRefusal(error); }
}

// The operator reviews the stopped owner and authenticated absence independently.
// Publish only after the controller verifies the actual failed archive under custody.
export async function publishTerminalFailureReceipt(fleet, operatorProofSha256) {
  try {
    full(operatorProofSha256, /[a-f0-9]{64}/, "external failure operator proof required");
    const { binding, receipt, unchanged, recover } = await verifyTerminalFailureBinding(fleet, true);
    if (!present(dirname(receipt))) mkdirSync(dirname(receipt), { mode: 0o700 });
    const bytes = `${JSON.stringify({ schema: "benchmark-external-failed-host/v5", binding, operatorProofSha256 }, null, 2)}\n`;
    const sha256 = digest(bytes);
    if (recover) {
      finishLinkedPublication(receipt, sha256, 8192, unchanged);
      assert.equal(fileHash(receipt, 8192), sha256, "interrupted external terminal publication changed");
    } else durableNew(receipt, bytes, unchanged);
    return sha256;
  } catch (error) { throw terminalFailureRefusal(error); }
}

function requireAuditWaitCollectionQuery(state) {
  const { ledger, sealed } = state.control;
  const prefix = ledger.slice(0, -1), seal = prefix.at(-1), last = ledger.at(-1);
  const commandDigest = (command) => digest(`set -euo pipefail\n${command}\n`);
  // readGroup already checks the union of invocation identities and the exact
  // ordered invocation digests in every epoch seal against the saved ledger.
  assert.ok(sealed.length === 1 && sealed[0] === "bootstrap"
    && prefix.every((row, i) => row.localTerminal && row.request.epoch === "bootstrap"
      && (i === prefix.length - 1) === (row.request.seal !== undefined))
    && seal?.code === 0 && seal.request.invocation.requestSha256 === commandDigest(":")
    && prefix.some(({ code, request }) => code === 0 && request.invocation.channel === "ssh"
      && request.invocation.requestSha256 === commandDigest(`systemctl start ${state.unit}`)),
  "external audit wait requires acknowledged start and sealed bootstrap");
  // This is the original collection query, not whatever a future collector runs.
  const query = `systemctl show ${state.unit} --property=Id --property=LoadState --property=FragmentPath`
    + " --property=ActiveState --property=Restart --property=MainPID --property=ExecMainCode --property=ExecMainStartTimestamp"
    + " --all --property=Job --property=SubState --property=ControlPID";
  assert.ok(last?.localTerminal === false && last.request.epoch === "collection"
    && last.request.invocation.channel === "ssh" && last.request.invocation.deadlineMs === 60000
    && last.request.invocation.requestSha256 === commandDigest(query),
  "external audit wait requires the one unacknowledged read-only unit query");
}

function externalPreUploadBinding(fleet, { group, stateRoot, local, state, stateSha256, outcome }, historical) {
  const { root, manifest, manifestSha256 } = fleet, { round, provider } = manifest;
  const { monitor, ledger, sealed } = state.control ?? {};
  assert.ok(stagedFleet(manifest) && outcome === "available" && state.id && state.ip && state.launchHostKeySha256
    && monitor?.phase === "pending" && monitor.registrationSha256 === undefined && sealed.length === 0,
    "external pre-upload failure requires a bound, unlocked, unregistered attempt");
  assert.ok(knownGuardianSource(state.control.helperSha256), "external pre-upload failure has an unknown saved control source");
  assert.ok(Object.keys(state).every((key) => [
    "schema", "round", "commit", "token", "name", "tag", "unit", "host", "selection", "group", "fleet", "createdAt",
    "status", "provider", "fullGroupQualified", "benchPackage", "gitSource", "trixieUpstream", "skipHostChromium", "quietBootstrap",
    "rootSessionDiagnostic", "boundedBootstrapApt", "suspendBootstrapNeedrestart", "nobleSecurityMirror", "sshKeepalive",
    "control", "createIntentAt", "id", "ip", "launchHostKeySha256",
  ].includes(key)), "external pre-upload failure cannot claim other custody or evidence");
  const commands = [["true", 30000], [bootstrapWorkspaceScript(state, { launch: true }), 60000]];
  assert.ok(ledger.length === commands.length && ledger.every(({ request, localTerminal, code }, i) => {
    const [command, deadlineMs] = commands[i], { invocation } = request;
    return localTerminal === true && code === 0 && request.epoch === "bootstrap" && request.sequence === i && !request.seal
      && invocation.channel === "ssh" && invocation.deadlineMs === deadlineMs
      && invocation.requestSha256 === digest(`set -euo pipefail\n${command}\n`);
  }), "external pre-upload failure requires exactly the acknowledged no-op and workspace setup");

  const receipts = join(root, "receipts");
  const custody = () => {
    for (const dir of [root, stateRoot, local, receipts]) physical(dir);
    // A different attempt can hold the shared lock during admission. Issuance
    // is an operator step with dispatch stopped, not part of that admission.
    assert.ok((historical || !present(join(dirname(root), ".continuation-operation.lock")))
      && isDeepStrictEqual(readdirSync(root).sort(), [`fleet-${round}.json`, group, "launch-intent.json", "receipts"].sort())
      && isDeepStrictEqual(readdirSync(stateRoot), [`groups-${round}`])
      && isDeepStrictEqual(readdirSync(local).sort(), ["job.sh", "known_hosts", "state.json"]),
    "external pre-upload failure has unknown files or active custody");
    const entries = readdirSync(receipts).filter((name) => name !== externalFailedHostFile);
    assert.ok(entries.length === 1 && new RegExp(`^detach-[a-f0-9]{16}-${group}\\.json$`).test(entries[0]),
      "external pre-upload failure requires exactly one original detach receipt");
    return entries[0];
  };
  const detach = custody(), intent = readLaunchIntent(fleet);
  const files = [[join(receipts, detach), 4096], [join(local, "known_hosts"), 1024 * 1024], [join(local, "job.sh"), 1024 * 1024]];
  const snapshots = files.map(([path, limit]) => lockEvidence(path, limit));
  const [failure, key, job] = snapshots;
  assert.ok(isDeepStrictEqual(quarantineJson(failure.bytes), { group, id: state.id, outcome: "error", error: "group-operation-failed",
    uncertain: false, controllerStage: "controller-launch", providerDiagnostic: { code: "account-request", detail: "request-error" } }),
  "external pre-upload failure requires the original stopped launch's account read refusal");
  assert.ok(key.bytes.length && key.sha256 === state.launchHostKeySha256 && job.bytes.length,
    "external pre-upload failure requires the saved launch key and staged job");
  assert.ok(readGroup(fleet, group).stateSha256 === stateSha256 && readLaunchIntent(fleet).sha256 === intent.sha256
    && fileHash(fleet.path, 1024 * 1024) === manifestSha256
    && files.every(([path, limit], i) => stillSame(snapshots[i], lockEvidence(path, limit))) && custody() === detach,
  "external pre-upload failure custody changed");
  return { round, group, accountId: provider.accountId, id: state.id, manifestSha256, stateSha256, launch: intent.sha256,
    failureSha256: failure.sha256, knownHostsSha256: key.sha256, stagedJobSha256: job.sha256,
    nameSha256: digest(state.name), tagSha256: digest(state.tag) };
}

function externalFailureBinding(fleet, { orphaned, stoppedAuditWait, collectedPreplan }, historical,
  preplanProcessStart = windowsProcessStart) {
  const { root, manifest, manifestSha256 } = fleet, { round, provider, single } = manifest;
  assert.ok(single && !single.offlineHandoff, "external failure requires a monitored independent attempt");
  const saved = readGroup(fleet, single.group), { group, local, state, stateSha256, outcome } = saved;
  if (!orphaned && !stoppedAuditWait && !collectedPreplan && state?.status === "preparing")
    return { binding: externalPreUploadBinding(fleet, saved, historical), preUpload: true };
  if (!orphaned && !stoppedAuditWait && !collectedPreplan && state?.status === "creating" && state.createPending) {
    const monitor = state.control?.monitor;
    assert.ok(monitor?.phase === "pending" && monitor.registrationSha256 === undefined,
      "external posted create requires a pending unregistered monitor");
    const { launchSha256: launch, ...proof } = unboundCreateBinding(fleet, { removed: true });
    assert.equal(proof.stateSha256, stateSha256, "external failure state changed");
    const { dropletId: id, actionId } = state.createPending;
    return { binding: { ...proof, launch, id, actionId, nameSha256: digest(state.name), tagSha256: digest(state.tag) } };
  }
  assert.ok(outcome === "busy" && state?.status === "running" && state.control?.monitor?.phase === (orphaned ? "live" : "invalid")
    && (collectedPreplan || !state.archiveSha256 && !state.evidence)
    && !state.validation && !state.collectedAt && !state.deletionIntentAt && !state.destroyedAt,
    collectedPreplan ? "external pre-campaign failure requires a running invalid reservation"
      : orphaned ? "external failure requires an uncollected live attempt" : "external failure requires an uncollected invalid attempt");
  if (collectedPreplan) {
    assert.ok(state.id && state.launchHostKeySha256 && state.fullGroupQualified === false
      && state.archiveSha256 && state.evidenceSha256 && state.evidence
      && isDeepStrictEqual(state.extractionAttempts, [state.evidence])
      && ["auditIntent", "auditIntents", "evidenceOutcome", "exitCode", "retirement", "pendingRetirement",
        "createPending", "createErrored", "createContradicted"].every((key) => state[key] === undefined),
    "external pre-campaign failure requires a single unvalidated archive");
  }
  if (stoppedAuditWait) {
    assert.ok(group === "json-api" && state.id && state.bootstrapReady && state.launchHostKeySha256,
      "external audit wait requires a bound monitored JSON API attempt");
    assert.ok(["auditIntent", "auditIntents", "archiveSha256", "evidence", "evidenceSha256", "extractionAttempts",
      "validation", "evidenceOutcome", "exitCode", "collectedAt", "retirement", "pendingRetirement", "deletionIntentAt",
      "destroyedAt", "createPending", "createErrored", "createContradicted"].every((key) => state[key] === undefined),
    "external audit wait cannot supersede a delivery, collection or other custody");
    requireAuditWaitCollectionQuery(state);
  }
  const batchPath = join(root, ".fleet-operation.lock"), closePath = join(local, "monitor-local-closed.json");
  const readBatch = () => {
    if (!historical && !collectedPreplan) return reportBatch(fleet, () => undefined);
    return present(batchPath) ? lockEvidence(batchPath) : null;
  };
  const readOwnerLocks = () => {
    const batch = readBatch();
    assert.ok(batch && batch !== "busy", "external failure requires the original stopped batch owner");
    const { pid, approvalSha256 } = batchLock(batch.bytes);
    const locks = [];
    const owner = readRetainedInvalidLocks(local, state, (path) => {
      const lock = lockEvidence(path);
      locks.push({ ...lock, path });
      return lock.bytes;
    });
    return { batch, pid, approvalSha256, locks, owner };
  };
  const preplanClose = collectedPreplan ? lockEvidence(closePath, 8192) : undefined;
  const preplanLocks = collectedPreplan ? readOwnerLocks() : undefined;
  const auditDir = `monitor-audit-${group}`, ready = `${auditDir}-ready.json`, delivery = `monitor-delivery-${group}.json`;
  const conflicts = ["monitor-terminal.json", "audit-delivery.lock", "state.json.tmp"];
  if (!collectedPreplan) conflicts.push("results.tgz");
  if (orphaned) {
    assert.ok(["json-api", "mixed-production"].includes(group) && state.id, "orphaned failure requires a bound audit group");
    conflicts.push("monitor-invalid.json", "monitor-local-closed.json", "stream-recovery.lock");
  }
  const interruptedFiles = ["failed-native-reservation.json", "failed-native-results.tgz.download"];
  const interrupted = () => {
    if (!collectedPreplan) return;
    const [snapshotPath, downloadPath] = interruptedFiles.map(name => join(local, name));
    if (!present(snapshotPath) && !present(downloadPath)) return;
    assert.ok(present(snapshotPath) && present(downloadPath), "interrupted custody requires both retained files");
    const snapshot = regular(snapshotPath, 1024 * 1024), download = regular(downloadPath, 1);
    assert.equal(download.length, 0, "interrupted custody download must be empty");
    return { snapshot, download };
  };
  const interruptedBytes = interrupted();
  const interruptedCustody = interruptedBytes && { reservationSha256: digest(interruptedBytes.snapshot),
    downloadSha256: digest(interruptedBytes.download) };
  const allowedPayload = (name) => collectedPreplan && (name === state.evidence || name === "results.tgz.download"
    || interruptedCustody && interruptedFiles.includes(name));
  const hasConflict = () => conflicts.some((name) => present(join(local, name)))
    || readdirSync(local).some((name) => /^(?:failed-native-|failed-setup-|evidence-|results\.tgz\.)/i.test(name) && !allowedPayload(name)
      || /^monitor-audit-/i.test(name) && !((orphaned || stoppedAuditWait) && [auditDir, ready].includes(name))
      || orphaned && /^monitor-delivery-/i.test(name) && name !== delivery
      || stoppedAuditWait && /^(?:monitor-delivery-|(?:json|mixed)-audit-delivery\.|state\.json\.|monitor-terminal\.json|results\.tgz(?: |$))/i.test(name)
      || stoppedAuditWait && /\.lock[. ]*$/i.test(name) && !["operation.lock", "stream-recovery.lock"].includes(name)
      || collectedPreplan && (/^(?:custody-|monitor-delivery-|(?:json|mixed)-audit-delivery\.|state\.json\.|results\.tgz )/i.test(name)
        || /\.lock[. ]*$/i.test(name) && name !== "operation.lock"))
    || [createQuarantineFile, quarantineWitnessFile].some((name) => present(join(root, "receipts", name)));
  assert.ok(!hasConflict(), "external failure cannot supersede other evidence or custody");
  const capture = (name, max) => digest(regular(join(local, name), max));
  const journal = join(local, "monitor-journal.jsonl");
  const monitor = () => {
    if (orphaned || stoppedAuditWait) physical(join(local, auditDir));
    const subject = join(auditDir, (group === "json-api" ? "json" : "mixed") + "-audit-subject.json");
    const audit = orphaned ? [capture(ready, 8192), fileHash(join(local, delivery), streamLimits.deliveryBytes), capture(subject, streamLimits.deliveryBytes)]
      : [capture("monitor-invalid.json", 8192), capture("monitor-local-closed.json", 8192)];
    if (stoppedAuditWait || collectedPreplan) {
      const key = regular(join(local, "known_hosts"), 1024 * 1024), knownHosts = digest(key);
      assert.ok(key.length && knownHosts === state.launchHostKeySha256, "external failure launch host key differs");
      if (stoppedAuditWait) audit.push(capture(ready, 8192), capture(subject, streamLimits.deliveryBytes));
      audit.push(knownHosts);
    }
    return [...audit, capture("monitor-registration.json", 131072), fileHash(journal, streamLimits.journalBytes)];
  };
  const monitorFiles = monitor();
  let recoverAfterMs;
  if (orphaned) requireOrphanedAuditMonitor(local, state);
  else if (stoppedAuditWait) recoverAfterMs = requireStoppedJsonAuditWait(local, state);
  else {
    const { registration, terminal } = settledMonitor(local, state);
    if (collectedPreplan) {
      assert.ok(registration.host.hostname === state.name && terminal.publicationRevoked === true
        && terminal.remoteTerminal === false, "external pre-campaign monitor differs");
      requirePreplanJournal(local, registration);
      const prior = interruptedBytes && controllerState(JSON.parse(interruptedBytes.snapshot), round, { priorSelection: true });
      verifyPreplanCollection(local, state, prior, registration, !historical);
    } else requireUnfinishedJournal(journal, state.control.monitor.id);
  }
  const intent = readLaunchIntent(fleet), { batch, pid, approvalSha256, locks, owner } = preplanLocks ?? readOwnerLocks();
  assert.ok(owner.pid === pid && approvalSha256 === intent.approvalSha256 && Date.parse(owner.at) <= Date.parse(state.createIntentAt),
    "external failure requires original launch custody");
  const recoveryPath = join(local, "stream-recovery.lock");
  const recovery = stoppedAuditWait ? lockEvidence(recoveryPath) : undefined;
  let stoppedAuditOwners;
  if (recovery) {
    const { pid: recoveryPid, at, ...rest } = quarantineJson(recovery.bytes) ?? {};
    const time = Date.parse(at);
    assert.ok(!Object.keys(rest).length && Number.isSafeInteger(recoveryPid) && recoveryPid > 0 && recoveryPid !== pid
      && Number.isFinite(time) && new Date(time).toISOString() === at && time >= recoverAfterMs && time <= Date.now(),
    "external audit wait requires distinct recovery custody after monitor close");
    locks.push({ ...recovery, path: recoveryPath });
    const stoppedOwner = (id) => historical
      ? reportOwner(id, [batch, ...locks, historical.receipt], historical.processStart, Math.max(Date.parse(owner.at), time)) !== "busy"
      : reportOwner(id, [], () => undefined) === "absent";
    stoppedAuditOwners = () => stoppedOwner(recoveryPid) && stoppedOwner(pid);
    assert.ok(stoppedAuditOwners(), "external audit wait requires both controller owners stopped");
  }
  // This v4 route reads an already closed, unqualified attempt, not a live
  // retirement. A later process can reuse the ID without acquiring the locks.
  const preplanStopped = () => {
    const { recoverAfterMs } = JSON.parse(preplanClose.bytes);
    assert.ok(preplanClose.sha256 === capture("monitor-local-closed.json", 8192) && Number.isSafeInteger(recoverAfterMs)
      && recoverAfterMs > 0 && recoverAfterMs <= Date.now(), "external pre-campaign closure differs");
    const cutoff = Math.max(preplanClose.at, recoverAfterMs, Date.parse(owner.at));
    return preplanClose.dated && reportOwner(pid, [batch, ...locks], preplanProcessStart, cutoff, cutoff) !== "busy";
  };
  const stopped = recovery || (collectedPreplan ? preplanStopped() : historical
    ? reportOwner(pid, [batch, ...locks, historical.receipt], historical.processStart, Date.parse(owner.at)) !== "busy"
    : !retainedInvalidOwner(local, state));
  if (historical || collectedPreplan) assert.ok(stopped, "external failure requires the original stopped batch owner");
  if (recovery) assert.ok(stoppedAuditOwners(), "external audit wait custody changed during replay");
  assert.ok(stopped && (collectedPreplan
    || (recovery ? locks.every((lock) => stillSame(lock, lockEvidence(lock.path))) : sameChildLocks(local, locks))
    && sameReportBatch(batch, readBatch()))
    && isDeepStrictEqual(monitorFiles, monitor()) && stateSha256 === readGroup(fleet, group).stateSha256
    && isDeepStrictEqual(interruptedBytes, interrupted()) && !hasConflict(),
    "external failure custody changed or recovery is active");
  if (recovery) assert.ok(readLaunchIntent(fleet).sha256 === intent.sha256 && fileHash(fleet.path, 1024 * 1024) === manifestSha256
    && locks.every((lock) => stillSame(lock, lockEvidence(lock.path))) && sameReportBatch(batch, readBatch()),
  "external audit wait custody changed during replay");
  if (collectedPreplan) assert.ok(readLaunchIntent(fleet).sha256 === intent.sha256 && fileHash(fleet.path, 1024 * 1024) === manifestSha256,
    "external pre-campaign launch custody changed");
  if (preplanClose) assert.ok(sameChildLocks(local, locks) && sameReportBatch(batch, readBatch())
    && stillSame(preplanClose, lockEvidence(closePath, 8192)), "external pre-campaign custody changed");
  const binding = { round, group, accountId: provider.accountId, id: state.id, manifestSha256, stateSha256, launch: intent.sha256,
    batchLockSha256: batch.sha256, operationLockSha256: locks[0].sha256, launchLockSha256: locks[1].sha256, monitorFiles,
    ...(interruptedCustody ? { interruptedCustody } : {}),
    ...(recovery ? { recoveryLockSha256: recovery.sha256,
      lockIdentitiesSha256: digest(JSON.stringify([batch, ...locks].map(({ sha256, stamp }) => [sha256, stamp.map(String)]))) } : {}),
    nameSha256: digest(state.name), tagSha256: digest(state.tag) };
  // Compare these across the archive await without changing the v4 receipt.
  return { binding, lockStamps: preplanClose && [batch, ...locks, preplanClose].map(({ stamp }) => stamp) };
}

export function readExternalFailedHost(fleet, { processStart } = {}) {
  const dir = join(fleet.root, "receipts"), path = join(dir, externalFailedHostFile);
  if (!present(path)) return;
  physical(dir);
  const receipt = lockEvidence(path, 8192), { bytes } = receipt, record = quarantineJson(bytes);
  const orphaned = record?.schema === "benchmark-external-failed-host/v2";
  const stoppedAuditWait = record?.schema === "benchmark-external-failed-host/v3";
  const collectedPreplan = record?.schema === "benchmark-external-failed-host/v4";
  const terminalFailure = record?.schema === "benchmark-external-failed-host/v5";
  const schema = terminalFailure ? "benchmark-external-failed-host/v5" : collectedPreplan ? "benchmark-external-failed-host/v4" : stoppedAuditWait ? "benchmark-external-failed-host/v3"
    : orphaned ? "benchmark-external-failed-host/v2" : "benchmark-external-failed-host/v1";
  assert.ok(record?.schema === schema, "external failure schema differs");
  const { binding, preUpload } = terminalFailure ? terminalFailureSnapshot(fleet, false)
    : externalFailureBinding(fleet, { orphaned, stoppedAuditWait, collectedPreplan },
      { processStart: processStart ?? windowsProcessStart, receipt }, processStart);
  const operatorProofSha256 = record?.operatorProofSha256;
  assert.ok(typeof operatorProofSha256 === "string" && /^[a-f0-9]{64}$/.test(operatorProofSha256), "external failure operator proof required");
  const archiveSha256 = record.archiveSha256;
  if (orphaned || stoppedAuditWait) assert.ok(typeof archiveSha256 === "string" && /^[a-f0-9]{64}$/.test(archiveSha256), "external failure archive hash required");
  assert.ok(isDeepStrictEqual(record, { schema, binding, operatorProofSha256, ...(orphaned || stoppedAuditWait ? { archiveSha256 } : {}) }),
    "external failure binding differs");
  assert.ok(stillSame(receipt, lockEvidence(path, 8192)), "external failure receipt changed during replay");
  const { round, group, accountId, id, manifestSha256, stateSha256, launch, nameSha256, tagSha256 } = binding;
  return { round, group, accountId, id, manifestSha256, stateSha256, launch, nameSha256, tagSha256,
    root: fleet.root, externalFailureSha256: digest(bytes), ...(stoppedAuditWait ? { stoppedAuditWait: true } : {}),
    ...(collectedPreplan ? { collectedPreplan: true } : {}), ...(preUpload ? { preUpload: true } : {}),
    ...(terminalFailure ? { terminalFailure: true } : {}) };
}

export function recheckExternalFailedHost(root, row, successor) {
  assert.equal(dirname(row.root), root, "external failure belongs to another continuation");
  const fleet = readFleet(row.root, row.round, { priorSelection: true });
  assert.ok(isDeepStrictEqual(row.retiredDownload ? readRetiredDownload(fleet) : readExternalFailedHost(fleet), row),
    "external failure custody changed");
  if (row.retiredDownload && successor) assert.notEqual(successor.single?.group, row.group,
    "retired retained download does not approve retrying its own group");
  if (successor?.single?.group === row.group) {
    assert.ok(Number(successor.round.slice(1)) > Number(row.round.slice(1)), "external failure requires a higher round");
    assert.notEqual(successor.commit, fleet.manifest.commit, "retry after external failure requires a different measured commit");
  }
}

// Read-only per-group replay, shared by final inspection and staged admission.
// It does not inspect/ignore a root operation lock: its caller owns that policy.
export function recheckCollectedGroup(fleet, snapshot, retainPins) {
  const job = readGroup(fleet, snapshot.group);
  assert.equal(job.outcome, "available");
  assert.ok(!present(join(job.stateRoot, ".groups-launch.lock")), "group-launch-active");
  const { group, ...hashes } = snapshot;
  assert.deepEqual(evidenceSnapshot(job, retainPins), hashes, "group-evidence-changed");
}
// A prior provider-errored attempt of the admitted group, rechecked at the successor's
// final create gate: the same manifest and state bytes, its receipt, and no launch,
// operation or recheck lock. An old attempt that regained custody refuses the create.
export function recheckCreateErroredAttempt(root, row) {
  assert.equal(dirname(row.root), root, "create failure belongs to another continuation");
  const fleet = readFleet(row.root, row.round, { priorSelection: true });
  assert.ok(fleet.manifestSha256 === row.manifestSha256 && fleet.manifest.single?.group === row.group, "prior create failure changed");
  const saved = readGroup(fleet, row.group);
  assert.ok(saved.outcome === "available" && saved.stateSha256 === row.stateSha256, "prior create failure changed or holds custody");
  createErroredCustody(saved.local);
  verifyCreateErrored(saved.local, saved.state);
  assert.equal(saved.state.createErrored.evidenceSha256, row.receiptSha256, "prior create failure receipt changed");
  assert.ok(saved.state.createErrored.dropletId === row.dropletId && saved.state.provider.accountId === row.accountId, "prior create failure changed");
}

// The reservation can be eligible for exit-one recovery without having used it.
// Classify the retirement by its state-bound receipt, never the extracted exit marker.
export function settledExitOneRetirementReceipt(local, state) {
  const bytes = regular(join(local, "failed-native-host.json"), 65536);
  assert.equal(digest(bytes), state.retirement.evidenceSha256, "failed-native retirement receipt changed");
  const record = JSON.parse(bytes);
  if (["benchmark-failed-native-retirement/v1", "benchmark-failed-native-retirement/v2"].includes(record.schema))
    return undefined;
  assert.equal(record.schema, "benchmark-failed-native-retirement/v3");
  full(record.reservationSha256, /[a-f0-9]{64}/, "exit-one original reservation digest");
  return record;
}

function scopedRetirementSlot(root, row, exitOne = true, indexedCustody = []) {
  const fleet = readFleet(row.root, row.round, { priorSelection: true });
  assert.equal(fleet.manifestSha256, row.manifestSha256);
  let indexed;
  if (fleet.manifest.single) {
    assert.equal(dirname(fleet.root), root);
    assert.equal(fleet.manifest.single.group, row.group);
    assert.equal(readLaunchIntent(fleet).sha256, row.launch);
  } else {
    indexed = !exitOne && indexedCustody.find(({ root, manifestSha256 }) => root === fleet.root && manifestSha256 === row.manifestSha256);
    assert.ok(indexed, "ordinary retirement is not in the approved index");
    assert.equal(stagedFleet(fleet.manifest) && present(join(fleet.root, "launch-intent.json"))
      ? readLaunchIntent(fleet).sha256 : undefined, row.launch);
  }
  const saved = readGroup(fleet, row.group), { state } = saved;
  assert.ok(saved.outcome === "available" && saved.stateSha256 === row.stateSha256
    && (!exitOne || failedExitOneScope(state)) && state.status === "retired" && state.destroyedAt && state.retirement.kind === "native-failed");
  assert.equal(state.provider.accountId, row.accountId);
  assert.equal(state.id, row.id);
  assert.equal(state.retirement.evidenceSha256, row.receiptSha256);
  return { ...saved, indexed };
}

export function observeOrdinaryScopedRetirement(root, row, indexedCustody) {
  try {
    const { state, local, indexed } = scopedRetirementSlot(root, row, false, indexedCustody);
    assert.ok(!settledExitOneRetirementReceipt(local, state), "ordinary retirement receipt required");
    const { terminalSha256 } = verifySettledNativeRetirement(local, state);
    handoffLocks(local, false, true, !!indexed);
    if (indexed) {
      const batch = indexed.requireDeadOwner ? undefined : fleetBatchLock(indexed.root);
      assert.equal(indexed.requireDeadOwner ? fleetLockSnapshot(indexed.root) : batch && digest(batch), indexed.lock,
        "indexed retirement fleet lock changed");
    }
    return terminalSha256;
  } catch (cause) {
    throw new Error("prior scoped native retirement changed or holds custody; do not create", { cause });
  }
}

export function recheckOrdinaryScopedRetirement(root, row, indexedCustody) {
  assert.equal(observeOrdinaryScopedRetirement(root, row, indexedCustody), row.terminalSha256,
    "prior scoped native retirement changed: terminal observation differs from approval; do not create");
}

// Admission needs the exact retirement binding, not the failed result payload.
export function observeExitOneRetirement(root, row) {
  try {
    const { state, local } = scopedRetirementSlot(root, row);
    const { record, grouped } = verifyFailedExitOneRetirement(local, state, row.receiptSha256, false, true);
    assert.ok(record, "exit-one retirement receipt required");
    assert.equal(record.fleetManifestSha256, row.manifestSha256);
    assert.equal(record.launchIntentSha256, row.launch);
    assert.equal(record.reservationSha256, row.reservationSha256);
    assert.equal(digest(regular(join(local, "failed-native-reservation.json"), 1024 * 1024)), row.reservationSha256);
    exitOneReadLocks(local);
    return exitOneTerminalSha256(grouped.terminal);
  } catch (cause) {
    throw new Error("prior exit-one retirement changed or holds custody; do not create", { cause });
  }
}

export function recheckExitOneRetirement(root, row) {
  assert.ok(observeExitOneRetirement(root, row) === row.terminalSha256,
    "prior exit-one retirement changed: terminal observation differs from approval; do not create");
}
// A posted create is contradicted by a recorded reappearance, a witness or reappearance stage
// beside it, or a contradicted bind (retired or not).
export const postedContradiction = (saved) => !!saved.state?.createErrored?.reappeared || !!saved.state?.createContradicted
  || createContradiction(saved.local);
// Every earlier provider-errored attempt on this account, in any group, is rechecked at the
// successor's final gate against its admission snapshot, separately from the selected group's
// retry eligibility: the same manifest, state bytes and custody, no contradiction recorded
// since, and none still unretired. A retired contradicted attempt stays fenced by its ID in the
// census; it does not block a create. This cannot make the check atomic with the provider.
export function recheckPostedCreate(row) {
  const changed = "an earlier provider-errored create on this account changed, took custody or was contradicted before this create;"
    + " never create beside it; preserve reservation";
  const fleet = readFleet(row.root, row.round, { priorSelection: true });
  assert.ok(fleet.manifestSha256 === row.manifestSha256 && fleet.manifest.provider.accountId === row.accountId, changed);
  const saved = readGroup(fleet, row.group);
  assert.ok(saved.outcome === row.outcome && saved.stateSha256 === row.stateSha256, changed);
  // A launch, operation or recheck lock beside the attempt is custody, as for the selected group's own attempt.
  try { createErroredCustody(saved.local); } catch (cause) { throw new Error(changed, { cause }); }
  assert.equal((saved.state.createErrored ?? saved.state.createContradicted)?.dropletId, row.dropletId, changed);
  const contradicted = postedContradiction(saved);
  assert.equal(contradicted, row.contradicted, changed);
  assert.ok(!contradicted || saved.state.status === "retired" && !!saved.state.destroyedAt,
    "an earlier provider-errored create on this account is contradicted and not retired; never create beside it; preserve reservation");
}
export function differsCatalogRoster(selected, from = selection().groups.find(({ group }) => group === "catalog-page")) {
  return selected?.group === "catalog-page" && from?.group === "catalog-page"
    && !isDeepStrictEqual([...selected.apps].sort(), [...from.apps].sort());
}

// Launch custody is ordered by the exact index. Only the historical Catalog
// result that permits a changed roster carries a replay snapshot.
// In particular the worker must see a newly acquired staged batch lock even
// after the independent parent has consumed its own launch intent.
export function recheckIndexedLaunchCustody(root, indexSha256, custody) {
  const checkCustody = () => {
    const bytes = continuationIndex(root);
    assert.equal(digest(bytes), indexSha256, "continuation index changed");
    const entries = JSON.parse(bytes);
    assert.ok(Array.isArray(entries) && entries.length <= 64 && Array.isArray(custody) && entries.length === custody.length,
      "indexed launch custody must cover the continuation index");
    return entries.map((entry, i) => {
      const { root: saved, manifestSha256, lock, launch, remaining, requireDeadOwner } = custody[i];
      const fleet = readFleet(fleetRoot(entry.root), entry.round, { priorSelection: true });
      assert.equal(fleet.root, saved, "continuation source root changed");
      assert.ok(!fleet.manifest.single && fleet.manifest.commit === entry.commit);
      assert.equal(fleet.manifestSha256, manifestSha256, "continuation manifest changed");
      if (lock !== null) full(lock, /[a-f0-9]{64}/, "indexed fleet lock digest");
      const batch = requireDeadOwner ? undefined : fleetBatchLock(saved);
      assert.equal(requireDeadOwner ? fleetLockSnapshot(saved) : batch && digest(batch), lock, "continuation source lock changed");
      const intent = (file, read) => stagedFleet(fleet.manifest) && present(join(saved, file)) ? read(fleet).sha256 : undefined;
      assert.equal(intent("launch-intent.json", readLaunchIntent), launch, "historical launch intent changed");
      assert.equal(intent("remaining-intent.json", readRemainingIntent), remaining, "historical remaining intent changed");
      return { entry, fleet };
    });
  };
  const fleets = checkCustody();
  const pinned = [];
  for (const [i, { catalogResult }] of custody.entries()) {
    if (!catalogResult) continue;
    const { entry, fleet } = fleets[i];
    const { round, accountId, id, nameSha256, tagSha256, ...snapshot } = catalogResult;
    assert.ok(round === entry.round && snapshot.group === "catalog-page"
      && differsCatalogRoster(fleet.manifest.selection.groups.find(({ group }) => group === snapshot.group))
      && Object.hasOwn(entry.archives, snapshot.group) && snapshot.archiveSha256 === entry.archives[snapshot.group]
      && accountId === fleet.manifest.provider.accountId, "historical Catalog pin changed");
    const checkState = () => {
      const { state, stateSha256, outcome, stateRoot } = readGroup(fleet, snapshot.group);
      assert.ok(outcome === "available" && stateSha256 === snapshot.stateSha256
        && state.id === id && state.status === "collected" && state.collectedAt && state.validation?.status === "verified"
        && state.deletionIntentAt && state.destroyedAt && nameSha256 === digest(state.name) && tagSha256 === digest(state.tag)
        && !present(join(stateRoot, ".groups-launch.lock")), "historical Catalog deletion or result changed");
    };
    recheckCollectedGroup(fleet, snapshot, (pins) => pinned.push({ ...pins, checkState }));
  }
  if (!pinned.length) return checkCustody;
  const recheck = () => {
    for (const { archiveUnchanged, treeUnchanged } of pinned) {
      archiveUnchanged();
      treeUnchanged();
    }
    // Repeat indexed custody after the tree walk. Both this check and its
    // final dispatch call use the original identities, without rereading payloads.
    checkCustody();
    for (const { archiveUnchanged, checkState } of pinned) {
      checkState();
      archiveUnchanged();
    }
  };
  recheck();
  return recheck;
}
export async function verifyCollectedGroup(fleet, group, { inspect, start, details, bindArchive, interrupted = () => false } = {}) {
  const job = readGroup(fleet, group), { round, commit } = fleet.manifest;
  assert.equal(job.outcome, "available");
  const s = job.state;
  assert.ok(s.status === "collected" && s.collectedAt, "group-not-collected");
  assert.ok(!interrupted());
  const hashes = evidenceSnapshot(job), folder = join(job.local, s.evidence, "campaign");
  if (bindArchive) await verifyArchiveTree(join(job.local, "results.tgz"), dirname(folder), s.archiveSha256);
  const report = await inspectCampaign(Object.freeze({ folder, round, commit }), { inspect, start, interrupted });
  assert.ok(!interrupted());
  campaignOutcome(report, s, s.exitCode);
  assert.deepEqual(report.selection, s.selection);
  assert.equal(report.campaign, s.validation.campaign); assert.equal(report.status, s.validation.status);
  assert.equal(s.evidenceOutcome, report.status === "verified" ? "validated" : report.status);
  const reservationBytes = regular(join(folder, ".host-attempt.json"), 1024 * 1024);
  const reservation = JSON.parse(reservationBytes);
  const plan = JSON.parse(regular(join(folder, report.campaign, "plan.json"), 16 * 1024 ** 2));
  assert.equal(reservation.commit, commit); assert.equal(reservation.id, report.campaign);
  assert.equal(reservation.campaignSha256, report.campaignSha256);
  assert.equal(digest(reservationBytes), report.reservationSha256);
  assert.equal(plan.commit, commit); assert.equal(plan.round, round);
  assert.equal(plan.campaignSha256, report.campaignSha256); assert.equal(plan.sourceSha256, report.sourceSha256);
  assert.equal(regular(join(job.local, s.evidence, "exit-code"), 16).toString("ascii"), `${s.exitCode}\n`);
  const snapshot = { group, ...hashes };
  recheckCollectedGroup(fleet, snapshot);
  const outcome = !s.destroyedAt || !s.deletionIntentAt ? "cleanup-pending" : report.status === "verified" ? "verified" : report.status;
  const row = { group, outcome, id: s.id, host: s.host,
    hardwareEvidence: { artifact: `${group}/groups-${round}/${s.evidence}/host.txt`, sha256: fileHash(join(job.local, s.evidence, "host.txt")) },
    ...(report.offlineAuditExpired ? { offlineAuditExpired: report.offlineAuditExpired,
      nativeFailureEvidence: { artifact: `${group}/groups-${round}/${s.evidence}/campaign`, archiveTreeSha256: report.archiveTreeSha256,
        scope: "audit-expired-before-timing" } } : {
      nativeTimingEvidence: { artifact: `${group}/groups-${round}/${s.evidence}/campaign`, archiveTreeSha256: report.archiveTreeSha256,
        scope: "saved-native-journal-and-raw-timings-not-cross-host-comparable" } }),
    ...(report.offlineIngress ? { offlineIngress: report.offlineIngress } : {}),
    recordedTimes: { reservationCreatedAt: s.createdAt, collectedAt: s.collectedAt, ...(s.destroyedAt ? { destroyedAt: s.destroyedAt } : {}) },
    timeScope: "reservation-and-collection-not-provider-billing-or-benchmark-elapsed", ...hashes,
    campaignSha256: report.campaignSha256, sourceSha256: report.sourceSha256,
    ...(details ? { campaignCreatedAt: reservation.createdAt, baseEffectiveOptions: plan.bindings?.[0]?.execution?.effectiveOptions } : {}),
    ...(report.status === "verified" ? { appOutcomes: report.groups[0].appOutcomes.map(({ app, outcome, comparisonEligible, comparison }) =>
      ({ app, outcome, comparisonEligible, ...(comparisonEligible && comparison ? { comparison } : {}) })) } : {}) };
  return { evidenceMode: inspect ? "synthetic-inspection" : "native-replay", row, snapshot };
}

// inspect, compiler and processStart are in-process TEST seams only. The CLI never accepts code,
// module paths, reports or commands from JSON. Default replay imports fixed code.
export async function verifyFleet({ root, round, commit }, { inspect, start, details, bindArchive, priorSelection, interrupted = () => false,
  compiler = localCompiler, processStart = windowsProcessStart, retainCheck } = {}) {
  const base = { schema: "benchmark-group-fleet-inspection/v1", scope: "intrinsic-evidence", status: "incomplete",
    evidenceMode: inspect ? "synthetic-inspection" : "native-replay", nativeReadiness: false,
    publishableBaseline: false, comparisonScope: "within-group-host-only" };
  // Native replay needs this checkout's bench install; say so before reading any group.
  if (inspect === undefined && !compiler()) return { ...base, error: localCompilerMissing, groups: [] };
  let fleet;
  try {
    full(commit, /[a-f0-9]{40}/, "fleet-source");
    fleet = readFleet(fleetRoot(root), round, { priorSelection }); assert.equal(fleet.manifest.commit, commit);
  } catch { return { ...base, error: "fleet-invalid", groups: [] }; }
  const result = { ...base, round, commit, fleetSha256: fleet.manifest.fleetSha256,
    manifestSha256: fleet.manifestSha256, selection: fleet.manifest.selection, groups: [] };
  const lock = reportBatch(fleet, processStart);
  const busy = () => ({ ...result, fleetLock: "busy", error: "fleet-operation-busy", groups: [] });
  if (lock === "busy") return busy();
  if (lock !== null) result.fleetLock = "retained";
  const snapshots = [], retirements = [], identities = new Set();
  let remaining;
  if (stagedFleet(fleet.manifest) && present(join(fleet.root, "remaining-intent.json"))) {
    try { remaining = readRemainingIntent(fleet); }
    catch { return { ...result, error: "fleet-remaining-intent-invalid" }; }
  }
  let duplicate = false;
  for (const { group } of fleet.manifest.jobs) {
    let job;
    const add = (row) => {
      const s = job?.state;
      result.groups.push(details && s ? { ...row, id: s.id, host: s.host, reservationCreatedAt: s.createdAt,
        destroyedAt: s.destroyedAt, stateSha256: job.stateSha256, archiveSha256: s.archiveSha256,
        evidenceOutcome: s.evidenceOutcome, exitCode: s.exitCode, monitorPhase: s.control?.monitor?.phase,
        ...(s.retirement ? { retirement: s.retirement } : {}) } : row);
    };
    try {
      job = readGroup(fleet, group);
      if (job.state?.id) {
        for (const key of [`id:${job.state.id}`, `ip:${job.state.ip}`]) {
          if (identities.has(key)) duplicate = true;
          identities.add(key);
        }
      }
      const s = job.state;
      // Read-only exception: a fully verified retirement may keep the original
      // invalid monitor locks. Do not make that child available for fleet work.
      const noRecovery = () => !present(join(job.local, "stream-recovery.lock"));
      const retainedCandidate = job.outcome === "busy" && s.status === "retired" && s.retirement.kind === "native-failed"
        && s.control?.monitor?.phase === "invalid" && s.launchHostKeySha256 !== undefined && noRecovery();
      const historicalLocks = historicalChildLocks(job, processStart);
      const retained = retainedCandidate && (s.destroyedAt ? !!historicalLocks : !retainedInvalidOwner(job.local, s));
      if (job.outcome !== "available" && !retained) { add({ group, outcome: job.outcome }); continue; }
      if (s.createErrored) {
        // Resolved only with its receipt and with no launch, operation or recheck lock left.
        createErroredCustody(job.local);
        verifyCreateErrored(job.local, s);
        assert.equal(digest(regular(join(job.local, "state.json"), 1024 * 1024)), job.stateSha256, "create failure changed during verification");
        add({ group, outcome: "create-errored" }); continue;
      }
      if (s.status === "retired") {
        if (s.retirement.kind === "native-failed") {
          if (present(join(job.local, "stream-recovery.lock"))) { add({ group, outcome: "busy" }); continue; }
          const historicalCheck = historicalLocks && (() => {
            assert.ok(historicalLocks(), "historical child locks changed");
          });
          let exitOneCheck;
          if (failedExitOneCandidate(job.local, s)) {
            exitOneReadLocks(job.local);
            const { record, assertCustody } = verifyFailedExitOneRetirement(job.local, s, s.retirement.evidenceSha256, true);
            assert.equal(record.launchIntentSha256, readLaunchIntent(fleet).sha256, "exit-one launch intent differs");
            exitOneCheck = () => { exitOneReadLocks(job.local); assertCustody(); };
          } else if (historicalCheck) verifyHistoricalFailedNativeRetirement(job.local, s, historicalCheck);
          else verifyFailedNativeRetirement(job.local, s);
          assert.equal(digest(regular(join(job.local, "state.json"), 1024 * 1024)), job.stateSha256, "retirement changed during verification");
          if (historicalCheck) historicalCheck();
          else if (retained) assert.ok(noRecovery() && !retainedInvalidOwner(job.local, s), "retained lock owner changed during verification");
          retirements.push({ group, index: result.groups.length, stateSha256: job.stateSha256, retained, historicalLocks, historicalCheck, exitOneCheck });
          add({ group, outcome: s.destroyedAt ? "native-failed-retired" : "cleanup-pending", id: s.id }); continue;
        }
        const setup = s.retirement.kind === "setup-failed";
        if (setup) {
          verifySetupRetry(job);
          retirements.push({ group, index: result.groups.length, stateSha256: job.stateSha256, setup });
        }
        else {
          const bytes = regular(join(job.local, "unused-host.json"), 4096);
          assert.equal(digest(bytes), s.retirement.evidenceSha256);
          verifyUnusedEvidence(JSON.parse(bytes), s);
        }
        add({ group, outcome: s.destroyedAt ? setup ? "setup-failed-retired" : "unused-retired" : "cleanup-pending", id: s.id }); continue;
      }
      if (s.status !== "collected" || !s.collectedAt) { add({ group, outcome: "uncollected" }); continue; }
      const verified = await verifyCollectedGroup(fleet, group, { inspect, start, details, bindArchive, interrupted });
      snapshots.push(verified.snapshot); add(verified.row);
    } catch { add({ group, outcome: "error", error: "group-evidence-invalid" }); }
  }
  let evidenceError;
  try {
    assert.ok(!interrupted());
    assert.equal(readFleet(fleet.root, round, { priorSelection }).manifestSha256, fleet.manifestSha256);
    if (remaining) {
      assert.equal(readRemainingIntent(fleet).sha256, remaining.sha256);
      assert.deepEqual(snapshots.find(({ group }) => group === fleet.manifest.jobs[0].group), remaining.placement.firstGroup);
    }
    for (const snapshot of snapshots) recheckCollectedGroup(fleet, snapshot);
    assert.ok(!duplicate);
  } catch { evidenceError = "fleet-evidence-changed-or-duplicated"; }
  // A later sibling's replay may have overlapped failed-host recovery. Rebind
  // the status to the verified state and receipt, not the earlier display row.
  for (const { group, index, stateSha256, setup, retained, historicalLocks, historicalCheck, exitOneCheck } of retirements) {
    try {
      const job = readGroup(fleet, group);
      if (present(join(job.local, "stream-recovery.lock"))
          || (job.outcome === "busy" && (!retained || (historicalLocks
            ? !historicalLocks() : retainedInvalidOwner(job.local, job.state))))) {
        result.groups[index] = { group, outcome: "busy" }; continue;
      }
      assert.equal(job.outcome, retained ? "busy" : "available");
      assert.equal(job.stateSha256, stateSha256);
      if (setup) { verifySetupRetry(job); continue; }
      assert.equal(digest(regular(join(job.local, "failed-native-host.json"))), job.state.retirement.evidenceSha256);
      exitOneCheck?.();
      if (exitOneCheck) retainCheck?.(exitOneCheck);
      if (historicalCheck) retainCheck?.(historicalCheck);
    } catch { result.groups[index] = { group, outcome: "uncertain", error: "group-retirement-changed" }; }
  }
  if (!sameReportBatch(lock, reportBatch(fleet, processStart))) return { ...busy(), ...(evidenceError ? { evidenceError } : {}) };
  if (evidenceError) return { ...result, error: evidenceError };
  if (!fleet.manifest.single && lock === null && result.groups.every((g) => g.outcome === "verified")) result.status = "verified";
  return result;
}

export async function verifyFleetCli(args, { write = console.log } = {}) {
  try {
    assert.equal(args.length, 5); assert.equal(args[1], "--fleet-root"); assert.equal(args[3], "--commit");
    const report = await verifyFleet({ root: args[2], round: args[0], commit: args[4] });
    write(JSON.stringify(report)); return report.status === "verified" ? 0 : 1;
  } catch { write(JSON.stringify({ schema: "benchmark-group-fleet-inspection/v1", status: "incomplete", publishableBaseline: false, error: "fleet-inspection-invalid" })); return 2; }
}
if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href)
  verifyFleetCli(process.argv.slice(2)).then((code) => { process.exitCode = code; });
