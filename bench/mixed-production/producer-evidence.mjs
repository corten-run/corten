import assert from "node:assert/strict";
import { closeSync, constants, fstatSync, fsyncSync, lstatSync, openSync, readSync, readdirSync, unlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { gzipSync, gunzipSync } from "node:zlib";

const roles = ["app", "upstream", "load"];
const idPattern = /^[a-f0-9]{64}$/;

export const timingJsonMax = 32 * 1024 ** 2, timingJsonExpandedMax = 4 * 1024 ** 3;
export const nativeEvidenceStorage = Object.freeze({ files: 100000, bytes: 1024 ** 3, fileBytes: 256 * 1024 ** 2, depth: 64 });
const timingJsonMin = 16 * 1024;
export function packedTimingPath(path) {
  return /^measurement\/[a-z][a-z0-9-]*\/(?:fixture|api)\/(?:calibration-0|steady-[1-5])\/(?:(?:settings|window|(?:final-)?upstream-ledger|receipt|resource-boundaries)|(?:cycle|warmup)_\d{1,3}\/(?:capture|request_\d{1,5}))\.json$/.test(path);
}

export function unpackTimingJson(bytes, remaining = timingJsonMax) {
  assert.ok(Number.isSafeInteger(remaining) && remaining >= timingJsonMin, "packed timing evidence exceeds decode budget");
  const logical = gunzipSync(bytes, { maxOutputLength: Math.min(remaining, timingJsonMax) });
  assert.ok(logical.length >= timingJsonMin && logical.length > bytes.length, "invalid packed timing evidence size");
  return logical;
}

const sameFile = (a, b) => b?.isFile() && a.nlink === 1 && ["dev", "ino", "size", "mtimeMs", "ctimeMs", "nlink"].every((k) => a[k] === b[k]);
export function readTimingFile(path, before) {
  assert.ok(Number.isSafeInteger(before.size) && before.size >= 0 && before.size <= timingJsonMax, "oversized timing evidence file");
  const raw = Buffer.alloc(before.size), fd = openSync(path, constants.O_RDONLY | (constants.O_NOFOLLOW ?? 0));
  try {
    assert.ok(sameFile(before, fstatSync(fd)), "timing evidence input changed");
    for (let at = 0; at < raw.length;) {
      const count = readSync(fd, raw, at, raw.length - at, at);
      assert.ok(count > 0, "short timing evidence input"); at += count;
    }
    assert.ok(sameFile(before, fstatSync(fd)) && sameFile(before, lstatSync(path)), "timing evidence input changed");
    return raw;
  } finally { closeSync(fd); }
}

export function packTimingEvidence(root) {
  let remaining = timingJsonExpandedMax;
  const visit = (relative, depth) => {
    const dir = join(root, relative), stat = lstatSync(dir, { throwIfNoEntry: false });
    if (!stat) return;
    assert.ok(stat.isDirectory() && !stat.isSymbolicLink(), "unsafe timing evidence directory");
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      const logical = `${relative}/${entry.name}`;
      if (entry.isDirectory() && depth < 4) visit(logical, depth + 1);
      if (!packedTimingPath(logical)) continue;
      const input = join(root, logical), output = `${input}.gz`, before = lstatSync(input);
      assert.ok(before.isFile() && before.nlink === 1, "unsafe timing evidence input");
      if (before.size < timingJsonMin || before.size > timingJsonMax) continue;
      const packed = gzipSync(readTimingFile(input, before));
      if (packed.length >= before.size) continue;
      remaining -= before.size; assert.ok(remaining >= 0, "packed timing evidence exceeds encode budget");
      assert.ok(!lstatSync(output, { throwIfNoEntry: false }), "packed timing evidence already exists");
      const out = openSync(output, "wx", 0o600);
      let written;
      try { writeFileSync(out, packed); fsyncSync(out); written = fstatSync(out); } finally { closeSync(out); }
      assert.ok(readTimingFile(output, written).equals(packed), "packed timing evidence changed before publication");
      if (process.platform !== "win32") {
        const parent = openSync(dir, constants.O_RDONLY | (constants.O_DIRECTORY ?? 0));
        try {
          const held = fstatSync(parent);
          assert.ok(held.dev === stat.dev && held.ino === stat.ino, "timing evidence directory changed");
          fsyncSync(parent);
        } finally { closeSync(parent); }
      }
      assert.ok(sameFile(written, lstatSync(output)), "packed timing evidence changed before publication");
      assert.ok(sameFile(before, lstatSync(input)), "timing evidence input changed");
      unlinkSync(input);
    }
  };
  visit("measurement", 0);
}

// Report a count or size overflow before the runner seals an apparently successful native round.
export function checkNativeEvidenceStorage(folder, limits = nativeEvidenceStorage) {
  let entries = 0, bytes = 0;
  const visit = (directory, relative, depth) => {
    assert.ok(depth <= limits.depth);
    for (const entry of readdirSync(directory, { withFileTypes: true })) {
      assert.ok(++entries <= limits.files, "artifact count exceeded");
      const path = join(directory, entry.name), stat = lstatSync(path), logical = relative ? `${relative}/${entry.name}` : entry.name;
      if (stat.isDirectory()) visit(path, logical, depth + 1);
      else {
        assert.ok(stat.isFile() && stat.nlink === 1 && stat.size <= limits.fileBytes, "unsafe/oversized artifact");
        if (logical.startsWith("measurement/") && logical.endsWith(".json"))
          assert.ok(stat.size <= timingJsonMax, "timing JSON exceeds replay limit");
        bytes += stat.size; assert.ok(bytes <= limits.bytes, "artifact bytes exceeded");
      }
    }
  };
  visit(folder, "", 0);
}

// Persist the original response before parsing it, including unsuccessful reads.
export async function cpuBoundary({ docker, reader, participants, phase, onReceipt }) {
  assert.ok(["before", "after"].includes(phase));
  assert.deepEqual(Object.keys(participants).sort(), [...roles].sort());
  const ids = roles.map((role) => participants[role].id);
  assert.ok(ids.every((id) => idPattern.test(id)) && new Set(ids).size === roles.length);
  const receipt = { schema: "mixed-native-cpu-boundary/v1", phase,
    participantIds: Object.fromEntries(roles.map((role) => [role, participants[role].id])),
    startedUnixMs: Date.now(), receivedUnixMs: null, raw: null, failure: null };
  try {
    receipt.raw = await docker(["exec", reader, "node", "/src/bench/catalog/cgroup.mjs", ...ids]);
  } catch {
    receipt.failure = "cgroup-command-failed";
  }
  receipt.receivedUnixMs = Date.now();
  onReceipt(receipt);
  return replayCpuBoundary(receipt, participants, phase);
}

export function replayCpuBoundary(receipt, participants, phase) {
  assert.equal(receipt.schema, "mixed-native-cpu-boundary/v1");
  assert.equal(receipt.phase, phase);
  assert.deepEqual(Object.keys(participants).sort(), [...roles].sort());
  const expected = Object.fromEntries(roles.map((role) => [role, participants[role].id]));
  assert.ok(Object.values(expected).every((id) => idPattern.test(id)) && new Set(Object.values(expected)).size === roles.length);
  assert.deepEqual(receipt.participantIds, expected, "cgroup response participant identity changed");
  assert.ok(Number.isSafeInteger(receipt.startedUnixMs) && Number.isSafeInteger(receipt.receivedUnixMs)
    && receipt.receivedUnixMs >= receipt.startedUnixMs, "cgroup boundary clock invalid");
  assert.equal(receipt.failure, null, "cgroup boundary command failed");
  assert.ok(typeof receipt.raw === "string" && Buffer.byteLength(receipt.raw) <= 16384, "cgroup response missing/oversize");
  const values = JSON.parse(receipt.raw);
  assert.ok(values && !Array.isArray(values) && typeof values === "object");
  // JSON.parse alone silently accepts duplicate object members. The collector's
  // flat, ID-keyed numeric response has no other string values or nesting.
  assert.match(receipt.raw, /^\s*\{\s*"[a-f0-9]{64}"\s*:\s*\d+(?:\s*,\s*"[a-f0-9]{64}"\s*:\s*\d+)*\s*\}\s*$/);
  const keys = [...receipt.raw.matchAll(/"([a-f0-9]{64})"\s*:/g)].map((m) => m[1]);
  assert.equal(new Set(keys).size, keys.length, "duplicate cgroup participant");
  assert.deepEqual(keys.toSorted(), Object.values(expected).toSorted(), "missing/extra cgroup participant");
  assert.ok(Object.values(values).every((value) => Number.isSafeInteger(value) && value >= 0), "invalid CPU counter");
  return Object.fromEntries(roles.map((role) => [role, values[expected[role]]]));
}

export async function participantEvidence({ inspect, name, imageId, role, paused = false, onReceipt }) {
  const info = await inspect(name);
  const evidence = { schema: "mixed-native-participant-boundary/v1", role, id: info.Id, imageId: info.Image,
    startedAt: info.State?.StartedAt, restartCount: info.RestartCount,
    running: info.State?.Running, oomKilled: info.State?.OOMKilled, paused: info.State?.Paused };
  // A failed participant remains evidence rather than disappearing at an assert.
  onReceipt(evidence);
  assert.ok(idPattern.test(evidence.id));
  assert.equal(evidence.imageId, imageId, "native participant image changed");
  assert.ok(evidence.running === true && evidence.oomKilled === false && evidence.restartCount === 0,
    "native participant stopped/restarted/OOM");
  assert.equal(evidence.paused, paused, "native participant pause state changed");
  assert.ok(typeof evidence.startedAt === "string" && Number.isFinite(Date.parse(evidence.startedAt)));
  const environment = info.Config.Env.filter((value) => /^(?:MARKETPLACE_SOURCE=(?:fixture|api)|PROFILE=(?:matched)?|PORT=8080|PLAYWRIGHT_BROWSERS_PATH=\/ms-playwright)$/.test(value));
  return { role, id: info.Id, imageId: info.Image, startedAt: info.State.StartedAt,
    state: Object.fromEntries(["Status", "Running", "Paused", "Restarting", "OOMKilled", "Dead", "Pid", "ExitCode", "StartedAt", "FinishedAt"].filter((key) => info.State[key] !== undefined).map((key) => [key, info.State[key]])),
    config: { env: environment, memory: info.HostConfig.Memory,
      nanoCpus: info.HostConfig.NanoCpus, cpuset: info.HostConfig.CpusetCpus, networkMode: info.HostConfig.NetworkMode } };
}
