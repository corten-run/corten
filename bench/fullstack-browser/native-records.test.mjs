import test from "node:test";
import assert from "node:assert/strict";
import fs, { mkdtempSync, rmSync, writeFileSync, readFileSync, unlinkSync } from "node:fs";
import { createHash } from "node:crypto";
import { deflateSync } from "node:zlib";
import { syncBuiltinESMExports } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { EvidenceStore, openEvidence, encoded, sha256 } from "./native-evidence.mjs";
import { jsonSha256, encodeMetadata, writeJSON } from "./json-records.mjs";

// Repeated native journals/proofs and cumulative upstream samples, not large
// error strings. Each logical occurrence must survive, including failed cells.
function cell(index) {
  const events = Array.from({ length: 256 }, (_, i) => ({ request: `request-${i}`, id: String(i), started: i, completed: i + 1, cancelled: null, status: 200 }));
  const journal = { events: events.map((e) => ({ ...e, native: "observed-".repeat(64) })), realms: [{ realm: "realm-1", context: 1 }] };
  return { case: `case-${index}`, outcome: index % 2 ? "failed" : "unsupported", qualificationPassed: false,
    evidence: { steps: Array.from({ length: 16 }, (_, i) => ({ action: { id: `action-${i}` }, lifecycle: structuredClone(journal) })),
      upstreamLedger: { baseline: { events }, phases: Array.from({ length: 16 }, (_, i) => ({ phase: String(i), before: { events: structuredClone(events) }, after: { events: structuredClone(events) } })) },
      platformLifecycle: journal, platformRetirementProofs: Array.from({ length: 16 }, () => ({ journal: structuredClone(journal), outcome: "unknown" })),
      harnessClosedLifecycle: structuredClone(journal), failures: ["A genuine observed failure"], gaps: ["Native proof unsupported"] } };
}

test("multi-cell raw observations deduplicate without discarding logical occurrences", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "browser-records-")); t.after(() => rmSync(folder, { recursive: true }));
  const store = new EvidenceStore(folder), refs = Array.from({ length: 8 }, (_, i) => store.recordJSON(`cell-${i}`, cell(i)));
  const manifest = store.seal();
  assert.ok(store.total < 2 * 1024 ** 2, `Repeated structured observations occupied ${store.total} bytes`);
  const reader = openEvidence(folder);
  for (const [i, ref] of refs.entries()) {
    const value = reader.json(ref);
    assert.equal(value.case, `case-${i}`); assert.equal(value.evidence.steps.length, 16);
    assert.equal(value.evidence.platformRetirementProofs.length, 16);
    assert.equal(value.evidence.upstreamLedger.phases[15].after.events.length, 256);
    assert.equal(value.evidence.harnessClosedLifecycle.events[255].native, "observed-".repeat(64));
    assert.equal(value.outcome, i % 2 ? "failed" : "unsupported");
  }
  reader.finish();
  t.diagnostic(`cells=${refs.length} storedBytes=${store.total} files=${manifest.files.length}`);
});

test("a logical record beyond the old JSON parse bound replays and hashes incrementally", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "browser-records-large-")); t.after(() => rmSync(folder, { recursive: true }));
  const store = new EvidenceStore(folder), raw = cell(0), one = JSON.stringify(raw), copies = 8;
  assert.ok(Buffer.byteLength(one) * copies > 32 * 1024 ** 2);
  const expected = createHash("sha256").update("[");
  for (let i = 0; i < copies; i++) { if (i) expected.update(","); expected.update(one); }
  const ref = store.recordJSON("app", Array(copies).fill(raw)); store.seal();
  assert.ok(ref.bytes < 64 * 1024 && store.total < 2 * 1024 ** 2);
  const reader = openEvidence(folder), replay = reader.json(ref);
  assert.equal(replay.length, copies); assert.equal(jsonSha256(replay), expected.update("]").digest("hex")); reader.finish();
});

test("JSON hashing and record pages preserve Unicode, holes, nulls and property order", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "browser-records-json-")); t.after(() => rmSync(folder, { recursive: true }));
  const store = new EvidenceStore(folder), value = { "10": 10, "2": 2, missing: undefined, array: [undefined, , null, -0, NaN],
    text: ("a".repeat(2047) + "\uD83D\uDE00\uD800\uDC00\uD800\n\\\"").repeat(12), ...JSON.parse('{"__proto__":{"observed":true}}') };
  const text = JSON.stringify(value), ref = store.recordJSON("unicode", value); store.seal();
  assert.equal(jsonSha256(value), sha256(text));
  assert.ok(encodeMetadata(value).equals(Buffer.from(text + "\n")));
  const reader = openEvidence(folder), replay = reader.json(ref);
  assert.equal(JSON.stringify(replay), text); assert.equal(Object.getPrototypeOf(replay), Object.prototype); reader.finish();
  assert.throws(() => { const cyclic = {}; cyclic.self = cyclic; jsonSha256(cyclic); }, /Cyclic/);
});

test("raw native metadata keeps canonical bytes and refuses excess before storage", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "browser-records-metadata-")); t.after(() => rmSync(folder, { recursive: true }));
  const store = new EvidenceStore(folder), value = Array(9000).fill("x".repeat(4096));
  assert.throws(() => store.record("oversized-metadata", value), /bounds/); assert.equal(store.files.size, 0);
});

function hostile(t, make) {
  const folder = mkdtempSync(join(tmpdir(), "browser-records-hostile-")); t.after(() => rmSync(folder, { recursive: true }));
  const store = new EvidenceStore(folder), node = (packet) => {
    const ref = store.blob(deflateSync(encoded(packet))); store.structured.add(ref.sha256); store.packed.add(ref.sha256); return ref;
  };
  const ref = make(node, store); store.records.hostile = ref; store.seal(); return { folder, ref };
}

test("bounded graph replay rejects aliases, duplicate members, oversized pages and expansion bombs", async (t) => {
  for (const change of ["alias", "duplicate", "oversize", "expansion", "missing"]) await t.test(change, (t) => {
    const { folder, ref } = hostile(t, (node) => {
      const leaf = node(["v", [1, 2, 3]]);
      if (change === "alias") return node(["l", [leaf, { ...leaf, path: "native-evidence/blobs/" + "0".repeat(64) }]]);
      if (change === "duplicate") return node(["o", [["same", leaf], ["same", leaf]]]);
      if (change === "oversize") return node(["v", "x".repeat(240 * 1024)]);
      if (change === "expansion") { let root = leaf; for (let i = 0; i < 6; i++) root = node(["a", Array(64).fill(root)]); return root; }
      return leaf;
    });
    if (change === "missing") unlinkSync(join(folder, ref.path));
    assert.throws(() => { const reader = openEvidence(folder); reader.json(ref); reader.finish(); });
  });
});

test("wide compressed pages keep distinct receipts and consume a smaller physical inventory", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "browser-records-wide-")); t.after(() => rmSync(folder, { recursive: true }));
  const store = new EvidenceStore(folder);
  const receipts = Array.from({ length: 2400 }, (_, i) => ({
    request: `request-${i}`, observation: "observation-".repeat(32), sequence: i,
  }));
  const ref = store.recordJSON("receipts", { receipts }), manifest = store.seal();
  assert.ok(manifest.files.length <= 41, `wrote ${manifest.files.length} files`);
  assert.ok(store.total < 64 * 1024, `wrote ${store.total} bytes`);
  assert.equal(manifest.schema, "native-browser-evidence/v4");
  assert.deepEqual(manifest.packed, manifest.structured);
  const reader = openEvidence(folder);
  assert.deepEqual(reader.json(ref), { receipts }); reader.finish();
});

test("wider inlining that duplicates a large shared journal falls back before writing any pages", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "browser-records-shared-")); t.after(() => rmSync(folder, { recursive: true }));
  const store = new EvidenceStore(folder), journal = { proof: "proof-".repeat(37_000) };
  const snapshots = Array.from({ length: 155 }, (_, observedAt) => ({ observedAt, journal }));
  const root = store.recordJSON("shared", snapshots);
  assert.equal(store.packed.size, 0);
  assert.ok(store.total < 512 * 1024, `wrote ${store.total} bytes`);
  store.seal();
  const reader = openEvidence(folder);
  assert.equal(jsonSha256(reader.json(root)), jsonSha256(snapshots));
  reader.finish();
});

test("timed store JSON keeps the exact raw page while completed records can use packed pages", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "browser-records-mixed-")); t.after(() => rmSync(folder, { recursive: true }));
  const store = new EvidenceStore(folder), observation = { observer: "timed-dom" };
  const raw = store.json(observation);
  assert.equal(raw.sha256, sha256(encoded(["v", observation])));
  assert.equal(store.packed.size, 0);
  const result = { observation: raw, proof: "result-".repeat(64) };
  const packed = store.recordJSON("result", result);
  assert.deepEqual(store.readJSON(raw), observation);
  assert.deepEqual(store.readJSON(packed), result);
  assert.deepEqual(store.seal().packed, [packed.sha256]);
  const reader = openEvidence(folder);
  assert.deepEqual(reader.json(reader.json(packed).observation), observation);
  reader.finish();
});

test("packed roots cannot follow raw structured edges", (t) => {
  const { folder, ref } = hostile(t, (node, store) => node(["l", [store.json(null)]]));
  assert.throws(() => openEvidence(folder).json(ref), /Mixed codecs/);
});

test("a full inventory can reuse already stored raw pages without publishing a packed plan", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "browser-records-full-")); t.after(() => rmSync(folder, { recursive: true }));
  const store = new EvidenceStore(folder), value = { already: "retained as raw pages" };
  const timed = store.json(value);
  const realFiles = store.files;
  const full = new Map(realFiles); Object.defineProperty(full, "size", { value: 50_000 });
  store.files = full;
  try { assert.deepEqual(store.recordJSON("result", value), timed); }
  finally { store.files = realFiles; }
  assert.equal(store.packed.size, 0);
  assert.equal(store.seal().files.length, 1);
  const reader = openEvidence(folder);
  assert.deepEqual(reader.json(timed), value);
  reader.finish();
});

test("a zero-cost raw record leaves the last slot and bytes for later observations", async (t) => {
  for (const budget of ["file", "bytes"]) await t.test(budget, (t) => {
    const folder = mkdtempSync(join(tmpdir(), "browser-records-reuse-")); t.after(() => rmSync(folder, { recursive: true }));
    const store = new EvidenceStore(folder), first = { existing: "short observation" }, second = { new: "another observation" };
    const already = store.json(first);
    const packedBytes = deflateSync(encoded(["v", first]), { level: 1 }).length;
    assert.ok(encoded(["v", second]).length <= packedBytes, "both plans must individually fit");
    const files = store.files, total = store.total, near = new Map(files);
    if (budget === "file") {
      Object.defineProperty(near, "size", { get: () => 49_999 + [...near.keys()].filter((hash) => !files.has(hash)).length });
      store.files = near;
    } else store.total = 1024 ** 3 - packedBytes;
    let next;
    try {
      assert.deepEqual(store.recordJSON("first", first), already);
      next = store.json(second);
      assert.deepEqual(store.recordJSON("second", second), next);
    } finally {
      if (budget === "file") store.files = new Map(store.files);
      else store.total = total + (next?.bytes ?? 0);
    }
    assert.equal(store.packed.size, 0);
    assert.equal(store.seal().files.length, 2);
    const reader = openEvidence(folder);
    assert.deepEqual(reader.json(already), first);
    assert.deepEqual(reader.json(next), second);
    reader.finish();
  });
});

test("a partially retained raw record costs less than packing and leaves room for the next timed page", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "browser-records-prefix-")); t.after(() => rmSync(folder, { recursive: true }));
  const store = new EvidenceStore(folder);
  const receipt = (id) => ({ id, observations: Array.from({ length: 4 }, (_, i) => sha256(`${id}/${i}`)) });
  const chunks = Object.fromEntries(Array.from({ length: 18 }, (_, chunk) => [
    `chunk-${chunk}`, Array.from({ length: 64 }, (_, i) => receipt(chunk * 64 + i)),
  ]));
  const initial = store.json(chunks);
  const value = { ...chunks, "chunk-17": [...chunks["chunk-17"], receipt(18 * 64)] };
  const original = store.files;
  const plan = (packed) => {
    const pages = new Map();
    const ref = writeJSON(value, (bytes) => {
      const hash = sha256(bytes);
      if (!original.has(hash)) pages.set(hash, bytes.length);
      return { path: `native-evidence/blobs/${hash}`, bytes: bytes.length, sha256: hash };
    }, new Set(), packed);
    return { ref, count: pages.size, bytes: [...pages.values()].reduce((sum, n) => sum + n, 0) };
  };
  const raw = plan(false), packed = plan(true);
  const costs = ({ count, bytes }) => `${count} files, ${bytes} bytes`;
  assert.ok(raw.count > 0 && raw.count < packed.count && raw.bytes < packed.bytes, `raw: ${costs(raw)}; packed: ${costs(packed)}`);
  const near = new Map(original);
  Object.defineProperty(near, "size", { get: () => 50_000 - packed.count + [...near.keys()].filter((key) => !original.has(key)).length });
  store.files = near;
  let result, next;
  try {
    result = store.recordJSON("result", value);
    next = store.json({ next: "timed page after record storage" });
  } finally { store.files = new Map(near); }
  assert.deepEqual(result, raw.ref);
  assert.equal(store.packed.size, 0);
  store.seal();
  const reader = openEvidence(folder);
  assert.deepEqual(reader.json(initial), chunks);
  assert.deepEqual(reader.json(result), value);
  assert.deepEqual(reader.json(next), { next: "timed page after record storage" });
  reader.finish();
});

test("byte consumption cannot stand in for validating a packed declaration", (t) => {
  const { folder, ref } = hostile(t, (_node, store) => {
    const ref = store.blob(Buffer.from("body { color: red; }"));
    store.structured.add(ref.sha256); store.packed.add(ref.sha256);
    return ref;
  });
  const reader = openEvidence(folder);
  assert.equal(reader.read(ref).toString(), "body { color: red; }");
  assert.throws(() => reader.json(ref));
  assert.throws(() => reader.finish(), /packed JSON record not validated/);
});

test("packed pages reject expansion, trailing bytes and invalid zlib streams", async (t) => {
  const page = deflateSync(encoded(["v", null]));
  for (const [name, bytes] of [
    ["expansion", deflateSync(Buffer.alloc(256 * 1024 + 1))],
    ["trailing", Buffer.concat([page, Buffer.from([0])])],
    ["concatenated", Buffer.concat([page, page])],
    ["invalid checksum", Buffer.concat([page.subarray(0, -1), Buffer.from([page.at(-1) ^ 1])])],
  ]) await t.test(name, (t) => {
    const { folder, ref } = hostile(t, (_node, store) => {
      const ref = store.blob(bytes); store.structured.add(ref.sha256); store.packed.add(ref.sha256); return ref;
    });
    assert.throws(() => openEvidence(folder).json(ref));
  });
});

test("v3 keeps raw pages and their original bounds", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "browser-records-v3-")); t.after(() => rmSync(folder, { recursive: true }));
  const store = new EvidenceStore(folder);
  const a = store.blob(encoded(["v", { value: "old observation" }]));
  const b = store.blob(encoded(["v", "x".repeat(16 * 1024)]));
  for (const ref of [a, b]) store.structured.add(ref.sha256);
  const manifest = store.seal(); delete manifest.packed; manifest.schema = "native-browser-evidence/v3";
  writeFileSync(join(folder, "native-evidence/manifest.json"), encoded(manifest));
  const old = openEvidence(folder);
  assert.deepEqual(old.json(a), { value: "old observation" });
  assert.throws(() => old.json(b), /Oversized JSON value page/);
});

test("legacy raw JSON records remain readable without promoting historical evidence", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "browser-records-history-")); t.after(() => rmSync(folder, { recursive: true }));
  const store = new EvidenceStore(folder), original = { schema: "historical-diagnostic/v1", passed: false, observations: [1, 2, 3] };
  const ref = store.blob(encoded(original)); store.records.history = ref; const manifest = store.seal();
  delete manifest.structured; delete manifest.packed; manifest.schema = "native-browser-evidence/v2";
  writeFileSync(join(folder, "native-evidence/manifest.json"), encoded(manifest));
  const before = readFileSync(join(folder, "native-evidence/manifest.json")), reader = openEvidence(folder);
  assert.equal(jsonSha256(reader.json(ref)), jsonSha256(original)); reader.finish();
  assert.ok(before.equals(readFileSync(join(folder, "native-evidence/manifest.json"))));
});

test("physical file and cumulative limits reject inventory before opening blob content", async (t) => {
  for (const change of ["file", "cumulative"]) await t.test(change, (t) => {
    const folder = mkdtempSync(join(tmpdir(), "browser-records-bounds-")); t.after(() => rmSync(folder, { recursive: true }));
    const store = new EvidenceStore(folder); for (let i = 0; i < 5; i++) store.blob(`blob-${i}`); store.seal();
    const stat = fs.lstatSync, open = fs.openSync; let opened = 0;
    const statMock = t.mock.method(fs, "lstatSync", (path, ...args) => {
      const result = stat(path, ...args);
      if (String(path).replaceAll("\\", "/").includes("/native-evidence/blobs/") && result.isFile()) result.size = 256 * 1024 ** 2 + (change === "file" ? 1 : 0);
      return result;
    });
    const openMock = t.mock.method(fs, "openSync", (path, ...args) => {
      if (String(path).replaceAll("\\", "/").includes("/native-evidence/blobs/")) opened++;
      return open(path, ...args);
    });
    syncBuiltinESMExports();
    try { assert.throws(() => openEvidence(folder), /bounds/); assert.equal(opened, 0); }
    finally { statMock.mock.restore(); openMock.mock.restore(); syncBuiltinESMExports(); }
  });
});
