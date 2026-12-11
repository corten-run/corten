import test from "node:test";
import assert from "node:assert/strict";
import fs, { mkdtempSync, rmSync, writeFileSync, readFileSync, unlinkSync } from "node:fs";
import { createHash } from "node:crypto";
import { deflateSync } from "node:zlib";
import { syncBuiltinESMExports } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { EvidenceStore, openEvidence, encoded, sha256 } from "./native-evidence.mjs";
import { jsonSha256, encodeMetadata, maxPackedPageBytes, writeJSON } from "./json-records.mjs";
import { recordSchema, retainCell, saveSummary } from "./cell-records.mjs";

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

test("wide compressed pages keep distinct receipts in one physical bundle", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "browser-records-wide-")); t.after(() => rmSync(folder, { recursive: true }));
  const store = new EvidenceStore(folder);
  const receipts = Array.from({ length: 2400 }, (_, i) => ({
    request: `request-${i}`, observation: "observation-".repeat(32), sequence: i,
  }));
  const ref = store.recordJSON("receipts", { receipts }), manifest = store.seal();
  assert.equal(manifest.files.length, 1);
  assert.ok(store.total < 64 * 1024, `wrote ${store.total} bytes`);
  assert.equal(manifest.schema, "native-browser-evidence/v5");
  assert.deepEqual(manifest.structured, []);
  assert.deepEqual(manifest.packed, []);
  assert.ok(manifest.bundles[0][1].length <= 41, "Widening no longer bounds the number of logical pages");
  const reader = openEvidence(folder);
  assert.deepEqual(reader.json(ref), { receipts }); reader.finish();
});

test("a completed multi-page record fits in the last physical slot without changing its logical root", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "browser-records-last-slot-")); t.after(() => rmSync(folder, { recursive: true }));
  const store = new EvidenceStore(folder), timed = { observer: "timed" }, raw = store.json(timed);
  const receipts = { body: raw, events: Array.from({ length: 1_000 }, (_, i) => ({ request: i, observation: "observed-".repeat(32) })) };
  const pages = new Map(), oldRoot = writeJSON(receipts, (bytes) => {
    const hash = sha256(bytes); pages.set(hash, bytes);
    return { path: `native-evidence/blobs/${hash}`, bytes: bytes.length, sha256: hash };
  }, new Set(), true);
  assert.ok(pages.size > 1);
  const near = store.files;
  Object.defineProperty(near, "size", { get: () => 49_998 + [...near.keys()].length });
  try { assert.deepEqual(store.recordJSON("result", receipts), oldRoot); }
  finally { store.files = new Map(near); }
  assert.deepEqual(store.readJSON(oldRoot), receipts);
  const manifest = store.seal(), reader = openEvidence(folder);
  assert.equal(manifest.schema, "native-browser-evidence/v5");
  assert.equal(manifest.files.length, 2);
  assert.deepEqual(reader.read(raw), encoded(["v", timed]));
  assert.deepEqual(reader.json(oldRoot), receipts);
  for (const [hash, bytes] of pages) {
    assert.deepEqual(reader.read({ path: `native-evidence/blobs/${hash}`, bytes: bytes.length, sha256: hash }), bytes);
  }
  reader.finish();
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

for (const pressure of ["bytes", "three slots", "two slots", "standalone slots"]) test(`partial raw reuse and bundling preserve the tighter budget: ${pressure}`, (t) => {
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
  assert.ok(raw.count > 1 && raw.count < packed.count && raw.bytes < packed.bytes, `raw: ${costs(raw)}; packed: ${costs(packed)}`);
  const bytePressure = pressure === "bytes", standalone = pressure === "standalone slots";
  const timed = { events: Array.from({ length: bytePressure ? 128 : 1 }, (_, i) => receipt(2_000 + i)) };
  const timedPages = new Map();
  writeJSON(timed, (bytes) => {
    const hash = sha256(bytes); timedPages.set(hash, bytes.length);
    return { path: `native-evidence/blobs/${hash}`, bytes: bytes.length, sha256: hash };
  }, new Set());
  const timedBytes = [...timedPages.values()].reduce((n, bytes) => n + bytes, 0);
  const remainingBytes = bytePressure ? 190_000 : 1024 ** 3 - store.total;
  const remainingFiles = bytePressure ? 50_000 - store.files.size : standalone ? packed.count : pressure === "three slots" ? 3 : 2;
  if (bytePressure) {
    assert.ok(timedPages.size > 1 && packed.bytes < remainingBytes
      && packed.bytes + timedBytes > remainingBytes && raw.bytes + timedBytes <= remainingBytes);
  } else {
    assert.equal(raw.count, 3); assert.equal(timedPages.size, 1);
    const survivingSlots = standalone ? remainingFiles - raw.count : remainingFiles - 1;
    assert.ok(timedPages.size <= survivingSlots && packed.bytes + timedBytes <= remainingBytes);
  }
  const total = store.total, initialFiles = store.files.size, virtual = store.virtual;
  const fakeBytes = 1024 ** 3 - remainingBytes - total;
  store.total += fakeBytes;
  if (!bytePressure) Object.defineProperty(original, "size", { get() {
    // The simulated files occupy slots but do not appear in the sealed test namespace.
    return 50_000 - remainingFiles - initialFiles + Reflect.get(Map.prototype, "size", original);
  } });
  if (standalone) Object.defineProperty(virtual, "size", { value: 50_000 });
  let result, next;
  try {
    result = store.recordJSON("result", value);
    next = store.json(timed);
  } finally { store.files = new Map(original); store.virtual = new Map(virtual); store.total -= fakeBytes; }
  const expectedRaw = bytePressure || standalone;
  assert.deepEqual(result, expectedRaw ? raw.ref : packed.ref);
  assert.equal(store.bundles.size, expectedRaw ? 0 : 1);
  store.seal();
  const reader = openEvidence(folder);
  assert.deepEqual(reader.json(initial), chunks);
  assert.deepEqual(reader.json(result), value);
  assert.deepEqual(reader.json(next), timed);
  reader.finish();
  const packedPlacement = costs({ ...packed, count: standalone ? packed.count : 1 });
  t.diagnostic(`raw: ${costs(raw)}; packed: ${packedPlacement}; subsequent timed: ${costs({ count: timedPages.size, bytes: timedBytes })}`);
});

function bundledFixture(t) {
  const folder = mkdtempSync(join(tmpdir(), "browser-records-bundled-")); t.after(() => rmSync(folder, { recursive: true }));
  const store = new EvidenceStore(folder);
  const original = { rows: Array.from({ length: 1000 }, (_, i) => ({ occurrence: i, payload: "observed-".repeat(32) })) };
  const ref = store.recordJSON("result", original), total = store.total;
  assert.deepEqual(store.recordJSON("copy", original), ref);
  assert.equal(store.total, total);
  const manifest = store.seal();
  assert.equal(manifest.bundles.length, 1); assert.equal(manifest.files.length, 1);
  return { folder, ref, original, manifest, manifestPath: join(folder, "native-evidence/manifest.json") };
}

test("a packed record falls back to the same standalone pages when virtual slots run out", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "browser-records-standalone-")); t.after(() => rmSync(folder, { recursive: true }));
  const store = new EvidenceStore(folder);
  const observation = (kind) => ({ rows: Array.from({ length: 1000 }, (_, i) => ({ i, observation: kind.repeat(40) })) });
  const bundled = observation("bundled-"), bundledRef = store.recordJSON("bundled", bundled);
  const value = observation("observed-");
  const plan = (packed) => {
    const pages = new Map();
    const root = writeJSON(value, (bytes) => {
      const hash = sha256(bytes);
      if (!store.files.has(hash) && !store.virtual.has(hash)) pages.set(hash, bytes.length);
      return { path: `native-evidence/blobs/${hash}`, bytes: bytes.length, sha256: hash };
    }, new Set(), packed);
    return { root, pages, bytes: [...pages.values()].reduce((n, bytes) => n + bytes, 0) };
  };
  const raw = plan(false), packed = plan(true), remaining = 64_000;
  assert.ok(raw.bytes > remaining && packed.bytes < remaining && packed.pages.size > 1);
  const virtual = store.virtual, total = store.total;
  Object.defineProperty(virtual, "size", { value: 49_999 });
  store.total = 1024 ** 3 - remaining;
  let ref;
  try { ref = store.recordJSON("standalone", value); }
  finally { store.virtual = new Map(virtual); store.total -= 1024 ** 3 - remaining - total; }
  assert.deepEqual(ref, packed.root);
  assert.equal(store.total - total, packed.bytes);
  assert.deepEqual(store.readJSON(ref), value);
  const manifest = store.seal(), reader = openEvidence(folder);
  assert.equal(manifest.bundles.length, 1); assert.equal(manifest.files.length, 1 + packed.pages.size);
  assert.deepEqual(manifest.packed, [...packed.pages.keys()].sort());
  assert.deepEqual(reader.json(bundledRef), bundled); assert.deepEqual(reader.json(ref), value);
  reader.finish();
  t.diagnostic(`standalone packed: ${packed.pages.size} files, ${packed.bytes} bytes; raw: ${raw.bytes} bytes`);
});

test("every bounded refusal leaves the physical and logical inventories unchanged", async (t) => {
  for (const constraint of ["virtual", "physical", "bytes"]) await t.test(constraint, (t) => {
    const folder = mkdtempSync(join(tmpdir(), "browser-records-refuse-")); t.after(() => rmSync(folder, { recursive: true }));
    const store = new EvidenceStore(folder), timed = store.json({ raw: true }), total = store.total;
    const original = Array.from({ length: 1000 }, (_, i) => ({ occurrence: i, payload: "observed-".repeat(32) }));
    const files = store.files, virtual = store.virtual;
    const entries = { get: () => (constraint === "virtual" ? 49_999 : 50_000) };
    if (constraint === "bytes") store.total = 1024 ** 3;
    else {
      Object.defineProperty(files, "size", entries);
      if (constraint === "virtual") Object.defineProperty(virtual, "size", { value: 49_999 });
    }
    try { assert.throws(() => store.recordJSON("blocked", original), /bounds/); }
    finally { store.files = new Map(files); store.virtual = new Map(virtual); store.total = total; }
    assert.deepEqual(store.records, {}); assert.deepEqual([...store.structured], [timed.sha256]);
    assert.equal(store.files.size, 1); assert.equal(store.bundles.size, 0); assert.equal(store.virtual.size, 0); assert.equal(store.packed.size, 0);
    store.seal();
  });
});

test("a packed record uses standalone pages when its concatenation is already a raw blob", (t) => {
  const folder = mkdtempSync(join(tmpdir(), "browser-records-address-")); t.after(() => rmSync(folder, { recursive: true }));
  const store = new EvidenceStore(folder);
  const value = Array.from({ length: 1000 }, (_, i) => ({ i, payload: "observed-".repeat(32) }));
  const pages = new Map();
  const expected = writeJSON(value, (bytes) => {
    const hash = sha256(bytes); pages.set(hash, bytes);
    return { path: `native-evidence/blobs/${hash}`, bytes: bytes.length, sha256: hash };
  }, new Set(), true);
  assert.ok(pages.size > 1);
  const existing = Buffer.concat([...pages.values()]), raw = store.blob(existing);
  assert.deepEqual(store.recordJSON("result", value), expected);
  const manifest = store.seal();
  assert.equal(manifest.schema, "native-browser-evidence/v4");
  assert.equal(manifest.files.length, pages.size + 1);
  const reader = openEvidence(folder);
  assert.deepEqual(reader.read(raw), existing);
  assert.deepEqual(reader.json(expected), value);
  reader.finish();
});

test("bundle indices refuse duplicate, malformed, oversized and unindexed slices", async (t) => {
  for (const [name, mutate] of [
    ["duplicate bundle", (m) => m.bundles.push(m.bundles[0])],
    ["duplicate page", (m, parts) => { parts[1][0] = parts[0][0]; }],
    ["physical alias", (m, parts) => { parts[0][0] = m.files[0].sha256; }],
    ["virtual standalone declaration", (m, parts) => m.structured.push(parts[0][0])],
    ["missing physical bundle", (m) => { m.bundles[0][0] = "0".repeat(64); }],
    ["explicit offset", (m, parts) => parts[0].push(0)],
    ["short coverage", (m, parts) => { parts.at(-1)[1]--; }],
    ["long coverage", (m, parts) => { parts.at(-1)[1]++; }],
    ["zero length", (m, parts) => { parts[0][1] = 0; }],
  ]) await t.test(name, (t) => {
    const { folder, manifest, manifestPath } = bundledFixture(t);
    mutate(manifest, manifest.bundles[0][1]); writeFileSync(manifestPath, encoded(manifest));
    assert.throws(() => openEvidence(folder));
  });
});

test("physical coverage does not excuse an oversized slice or too many virtual pages", async (t) => {
  const limit = 50_000;
  for (const bound of ["slice", "count"]) await t.test(bound, (t) => {
    const folder = mkdtempSync(join(tmpdir(), "browser-bundle-bounds-")); t.after(() => rmSync(folder, { recursive: true }));
    const store = new EvidenceStore(folder), bundles = [];
    const add = (pages) => {
      const file = store.blob(Buffer.concat(pages));
      bundles.push([file.sha256, pages.map((page) => [sha256(page), page.length])]);
    };
    const manifestPath = join(folder, "native-evidence/manifest.json");
    if (bound === "slice") add([Buffer.alloc(maxPackedPageBytes + 1), Buffer.from("second page")]);
    else {
      const pages = Array.from({ length: limit - 1 }, (_, i) => Buffer.from(String(i).padStart(5, "0")));
      add(pages); add([Buffer.from("second bundle / first"), Buffer.from("second bundle / last")]);
    }
    const manifest = { ...store.seal(), schema: "native-browser-evidence/v5",
      bundles: bundles.sort(([a], [b]) => a.localeCompare(b, "en")) };
    writeFileSync(manifestPath, encoded(manifest));
    assert.throws(() => openEvidence(folder), bound === "slice" ? /page length exceeds bounds/ : /page count exceeds bounds/);
  });
});

test("bundle slice hashes are verified, and raw reads cannot discharge virtual pages", (t) => {
  const { folder, manifest, manifestPath, ref, original } = bundledFixture(t);
  const reader = openEvidence(folder), parts = manifest.bundles[0][1];
  assert.throws(() => reader.read(manifest.files[0]), "A physical bundle is not a logical reference");
  for (const [hash, bytes] of parts) reader.read({ path: `native-evidence/blobs/${hash}`, bytes, sha256: hash });
  assert.throws(() => reader.finish(), /packed JSON record not validated/);
  assert.deepEqual(reader.json(ref), original); reader.finish();
  [parts[0], parts[1]] = [parts[1], parts[0]];
  writeFileSync(manifestPath, encoded(manifest));
  assert.throws(() => openEvidence(folder).json(ref), { code: "ERR_ASSERTION" });
});

test("a valid unused compressed slice cannot hide beside used pages in the same bundle", (t) => {
  const { folder, manifest, manifestPath, ref, original } = bundledFixture(t);
  const extra = deflateSync(encoded(["v", "unreachable observation"])), before = join(folder, manifest.files[0].path);
  const bundle = Buffer.concat([readFileSync(before), extra]), hash = sha256(bundle), path = `native-evidence/blobs/${hash}`;
  writeFileSync(join(folder, path), bundle); unlinkSync(before);
  manifest.files = [{ path, bytes: bundle.length, sha256: hash }];
  manifest.sha256 = sha256(encoded(manifest.files));
  manifest.bundles[0][0] = hash; manifest.bundles[0][1].push([sha256(extra), extra.length]);
  writeFileSync(manifestPath, encoded(manifest));
  const reader = openEvidence(folder);
  assert.deepEqual(reader.json(ref), original);
  assert.throws(() => reader.finish(), /packed JSON record not validated/);
});

test("a bundle slice refuses a physical file changed during its read", (t) => {
  const { folder, manifest, ref } = bundledFixture(t);
  const reader = openEvidence(folder), path = join(folder, manifest.files[0].path);
  const read = fs.readSync, write = fs.appendFileSync; let changed = false;
  const hook = t.mock.method(fs, "readSync", (...args) => {
    const n = read(...args);
    if (!changed) { write(path, "x"); changed = true; }
    return n;
  });
  syncBuiltinESMExports();
  try { assert.throws(() => reader.read(ref), /changed during read/); assert.equal(changed, true); }
  finally { hook.mock.restore(); syncBuiltinESMExports(); }
});

test("a historical v4 graph still reads standalone packed pages at its original paths", (t) => {
  const { folder, ref } = hostile(t, (node) => node(["l", [node(["v", { retained: true }]), node(["v", 42])]]));
  const manifestPath = join(folder, "native-evidence/manifest.json"), before = readFileSync(manifestPath), reader = openEvidence(folder);
  assert.equal(reader.manifest.schema, "native-browser-evidence/v4");
  assert.deepEqual(reader.json(ref), [{ retained: true }, 42]);
  for (const r of reader.manifest.files) assert.deepEqual(reader.read(r), readFileSync(join(folder, r.path)));
  reader.finish(); assert.deepEqual(readFileSync(manifestPath), before);
});

test("saved Browser verifier accepts the v5 namespace and checks the same summary manifest binding", async (t) => {
  const { validateSaved } = await import("./verify.mjs");
  const { candidates } = await import("./contract.mjs");
  const folder = mkdtempSync(join(tmpdir(), "browser-records-verify-")); t.after(() => rmSync(folder, { recursive: true }));
  const store = new EvidenceStore(folder), evidence = { steps: Array.from({ length: 800 }, (_, i) => ({ i, observation: "observed-".repeat(40) })) };
  const row = retainCell(store, "corten", 0, { evidence }), manifest = store.seal();
  assert.equal(manifest.schema, "native-browser-evidence/v5");
  const native = { schema: "native-browser-run/v2", source: null, sourceBinding: null, inputsBefore: null, inputsAfter: null,
    toolsBefore: null, toolsAfter: null, execution: null, targets: null, contexts: [], browserTerminal: null, manifest };
  const cells = Object.fromEntries(candidates.map((app) => [app, app === "corten" ? [row] : []]));
  const summary = { schema: recordSchema, cells, builds: {}, native };
  const check = () => validateSaved({ folder, round: "w1", commit: "a".repeat(40) });
  saveSummary(folder, summary);
  const admitted = await check();
  // This is deliberately not a complete run. The v5 namespace and root reader
  // must get as far as the unchanged required production-root check.
  assert.equal(admitted.status, "invalid"); assert.equal(admitted.qualificationPassed, false);
  assert.deepEqual(admitted.invalid, ["Unknown/missing native record roots"]);
  native.manifest = { ...manifest, bundles: [] }; saveSummary(folder, summary);
  const mismatch = await check();
  assert.equal(mismatch.status, "invalid");
  assert.deepEqual(mismatch.invalid, ["Producer native manifest differs from sealed namespace"]);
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
