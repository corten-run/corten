import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { constants, closeSync, existsSync, fstatSync, lstatSync, mkdirSync, openSync, readSync, readdirSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { physical, durable } from "../workloads/isolated/evidence.mjs";
import { writeJSON, readJSON, encodeMetadata, maxPackedPageBytes } from "./json-records.mjs";

export const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
export const encoded = (value) => Buffer.from(JSON.stringify(value) + "\n");
export function exact(value, keys) { assert.deepEqual(Object.keys(value).sort(), [...keys].sort()); }
const maxFile = 256 * 1024 ** 2, maxTotal = 1024 ** 3, maxFiles = 50000;
const maxVirtualPages = 50000;
const digestPattern = /^[a-f0-9]{64}$/;
const refPath = (hash) => `native-evidence/blobs/${hash}`;
const refFor = (hash, bytes) => ({ path: refPath(hash), bytes, sha256: hash });
function local(folder) {
  assert.ok(typeof folder === "string" && !folder.replaceAll("\\", "/").startsWith("//"), "network evidence root refused");
  return resolve(folder);
}
function reference(ref) {
  exact(ref, ["path", "bytes", "sha256"]);
  assert.match(ref.sha256, /^[a-f0-9]{64}$/);
  assert.equal(ref.path, refPath(ref.sha256));
  assert.ok(Number.isSafeInteger(ref.bytes) && ref.bytes >= 0 && ref.bytes <= maxFile);
}
// Same physical/identity rules as isolated readRegular, but bound allocation
// BEFORE reading. A concurrently enlarged saved blob cannot allocate past cap.
function readBytes(path, limit = maxFile, digestOnly = false, slice = null) {
  physical(dirname(path)); const before = lstatSync(path);
  assert.ok(before.isFile() && !before.isSymbolicLink() && before.nlink === 1 && before.size <= limit);
  const length = slice?.ref.bytes ?? before.size, offset = slice?.offset ?? 0;
  if (slice) assert.ok(before.size === slice.file.bytes && length <= maxPackedPageBytes && offset + length <= before.size,
    "Packed bundle size differs");
  const same = (a, b) => ["dev", "ino", "size", "mtimeMs", "ctimeMs", "nlink"].every((key) => a[key] === b[key]);
  const fd = openSync(path, constants.O_RDONLY | (constants.O_NOFOLLOW ?? 0));
  try {
    assert.ok(same(before, fstatSync(fd)), "Native evidence changed before read");
    const bytes = Buffer.alloc(digestOnly ? Math.min(64 * 1024, length) : length), digest = digestOnly ? createHash("sha256") : null; let at = 0;
    while (at < length) {
      const count = readSync(fd, bytes, digestOnly ? 0 : at, Math.min(bytes.length, length - at), offset + at); assert.ok(count > 0);
      if (digest) digest.update(bytes.subarray(0, count)); at += count;
    }
    assert.ok(same(before, fstatSync(fd)) && same(before, lstatSync(path)), "Native evidence changed during read");
    physical(dirname(path)); return digest ? digest.digest("hex") : bytes;
  } finally { closeSync(fd); }
}
function readPage(root, ref, slice) {
  const bytes = readBytes(join(root, "blobs", slice?.file.sha256 ?? ref.sha256), maxFile, false, slice);
  assert.equal(bytes.length, ref.bytes); assert.equal(sha256(bytes), ref.sha256);
  return bytes;
}
function indexBundle(virtual, file, parts, files) {
  assert.ok(Array.isArray(parts) && parts.length >= 2 && parts.length <= maxVirtualPages - virtual.size,
    "Packed bundle page count exceeds bounds");
  let offset = 0;
  for (const part of parts) {
    assert.ok(Array.isArray(part) && part.length === 2, "Malformed packed bundle page");
    const [hash, bytes] = part;
    assert.ok(typeof hash === "string" && digestPattern.test(hash) && !files.has(hash) && !virtual.has(hash),
      "Duplicate or invalid packed bundle page");
    assert.ok(Number.isSafeInteger(bytes) && bytes > 0 && bytes <= maxPackedPageBytes && offset + bytes <= file.bytes,
      "Packed bundle page length exceeds bounds");
    virtual.set(hash, { ref: refFor(hash, bytes), file, offset }); offset += bytes;
  }
  assert.equal(offset, file.bytes, "Packed bundle has unindexed bytes");
}
function inventory(folder) {
  physical(folder); physical(join(folder, "blobs"));
  const members = readdirSync(folder).sort();
  assert.ok(members.length === 2 && members[0] === "blobs" && members[1] === "manifest.json", "Unknown native evidence member");
  const names = readdirSync(join(folder, "blobs")).sort();
  assert.ok(names.length <= maxFiles, "Native evidence inventory exceeds bounds");
  let total = 0;
  const entries = names.map((name) => {
    assert.match(name, /^[a-f0-9]{64}$/);
    const path = join(folder, "blobs", name), stat = lstatSync(path);
    assert.ok(stat.isFile() && stat.size <= maxFile, "Native evidence member exceeds bounds");
    total += stat.size; assert.ok(total <= maxTotal, "Native evidence total exceeds bounds");
    return { name, path, size: stat.size };
  });
  return entries.map(({ name, path, size }) => {
    assert.equal(readBytes(path, maxFile, true), name);
    return { path: refPath(name), bytes: size, sha256: name };
  });
}
function parse(bytes) {
  assert.ok(bytes.length <= 32 * 1024 ** 2);
  const value = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes));
  assert.ok(encoded(value).equals(bytes), "noncanonical/duplicate-key evidence JSON");
  return value;
}

/** Exclusive namespace. Caller never passes a path obtained from saved evidence. */
export class EvidenceStore {
  constructor(folder) {
    physical(local(folder)); this.root = join(local(folder), "native-evidence");
    mkdirSync(this.root, { mode: 0o700 }); mkdirSync(join(this.root, "blobs"), { mode: 0o700 });
    this.records = {}; this.files = new Map(); this.structured = new Set(); this.packed = new Set();
    this.bundles = new Map(); this.virtual = new Map(); this.total = 0; this.sealed = false;
  }
  blob(value) {
    assert.equal(this.sealed, false); const bytes = Buffer.from(value), hash = sha256(bytes);
    assert.ok(bytes.length <= maxFile);
    assert.ok(!this.bundles.has(hash) && !this.virtual.has(hash), "Native evidence blob overlaps a packed bundle");
    const ref = refFor(hash, bytes.length);
    if (!this.files.has(hash)) {
      assert.ok(this.files.size < maxFiles && this.total + bytes.length <= maxTotal);
      durable(join(this.root, "blobs", hash), bytes); this.files.set(hash, ref); this.total += bytes.length;
    } else assert.ok(readBytes(join(this.root, "blobs", hash)).equals(bytes));
    return ref;
  }
  record(name, value) {
    assert.match(name, /^[a-z][a-z0-9-]{0,79}$/); assert.ok(!Object.hasOwn(this.records, name));
    // Source/tool/execution metadata keeps its original canonical byte identity,
    // notably the execution root also used as the native host subject.
    const bytes = encodeMetadata(value);
    const ref = this.blob(bytes); this.records[name] = ref; return ref;
  }
  recordJSON(name, value) {
    assert.match(name, /^[a-z][a-z0-9-]{0,79}$/); assert.ok(!Object.hasOwn(this.records, name));
    assert.equal(this.sealed, false);
    // Completed records are outside the timed journey. Try the wider layout
    // without touching the store: inlining can cost more than sharing.
    const slotsLeft = maxFiles - this.files.size, bytesLeft = maxTotal - this.total;
    const pressure = (slots, bytes) => Math.max(slots / Math.max(1, slotsLeft), bytes / Math.max(1, bytesLeft));
    const plan = (packed, ceiling) => {
      const pages = new Map(), fresh = new Map();
      const cost = { files: 0, bytes: 0 };
      const root = writeJSON(value, (bytes) => {
        const hash = sha256(bytes), ref = refFor(hash, bytes.length);
        assert.ok(!this.bundles.has(hash) && (!this.structured.has(hash) || this.packed.has(hash) === packed),
          "Mixed codecs in JSON record");
        if (!this.files.has(hash) && !this.virtual.has(hash) && !fresh.has(hash)) {
          fresh.set(hash, bytes);
          cost.files = fresh.size; cost.bytes += bytes.length;
          assert.ok((packed ? 1 : cost.files) <= slotsLeft && cost.bytes <= bytesLeft, "Native evidence inventory exceeds bounds");
          assert.ok(ceiling === undefined || pressure(cost.files, cost.bytes) <= ceiling, "Raw layout costs more than its ceiling");
        }
        pages.set(hash, bytes);
        return ref;
      }, new Set(), packed);
      let bundle;
      if (packed && cost.files > 1 && cost.bytes <= maxFile && this.virtual.size + cost.files <= maxVirtualPages) {
        const digest = createHash("sha256");
        for (const page of fresh.values()) digest.update(page);
        const hash = digest.digest("hex");
        if (!this.files.has(hash) && !this.virtual.has(hash) && !fresh.has(hash)) bundle = refFor(hash, cost.bytes);
      }
      const slots = bundle ? 1 : cost.files;
      assert.ok(slots <= slotsLeft, "Native evidence inventory exceeds bounds");
      return { pages, fresh, root, packed, bundle, slots, score: pressure(slots, cost.bytes), bytes: cost.bytes };
    };
    const tryPlan = (packed, ceiling) => {
      try { return plan(packed, ceiling); } catch { return null; }
    };
    // Keep the most room in the tighter budget without assuming what later
    // timed observations will need. Always reuse an already retained raw root.
    let chosen = tryPlan(false, 0) ?? tryPlan(true);
    if (chosen?.packed) {
      const raw = tryPlan(false, chosen.score);
      if (raw && (raw.score < chosen.score || (raw.slots < chosen.slots && raw.bytes <= chosen.bytes
        || raw.bytes < chosen.bytes && raw.slots <= chosen.slots))) chosen = raw;
    }
    chosen ??= plan(false);
    const { fresh } = chosen;
    for (const [hash, page] of chosen.pages) if (!fresh.has(hash)) {
      assert.ok(readPage(this.root, refFor(hash, page.length), this.virtual.get(hash)).equals(page));
    }
    if (chosen.bundle) {
      const file = chosen.bundle, body = Buffer.concat([...fresh.values()], file.bytes);
      const parts = [...fresh].map(([h, b]) => [h, b.length]);
      const locations = new Map();
      indexBundle(locations, file, parts, this.files);
      this.blob(body); this.bundles.set(file.sha256, parts);
      for (const [h, slice] of locations) this.virtual.set(h, slice);
    } else {
      for (const page of fresh.values()) this.blob(page);
    }
    for (const hash of chosen.pages.keys()) {
      this.structured.add(hash);
      if (chosen.packed) this.packed.add(hash);
    }
    this.records[name] = chosen.root; return chosen.root;
  }
  // DOM projections call this while measuring a journey: retain raw v3 pages.
  json(value) { assert.equal(this.sealed, false); return writeJSON(value, (bytes) => this.blob(bytes), this.structured); }
  readJSON(ref) {
    const packed = this.packed.has(ref.sha256);
    return readJSON(ref, (r) => {
      const slice = this.virtual.get(r.sha256);
      reference(r); assert.deepEqual(slice?.ref ?? this.files.get(r.sha256), r, "Unknown JSON record reference");
      assert.equal(this.packed.has(r.sha256), packed, "Mixed codecs in JSON record");
      return readPage(this.root, r, slice);
    }, this.structured, parse, packed);
  }
  seal() {
    assert.equal(this.sealed, false);
    const files = [...this.files.values()].sort((a, b) => a.path.localeCompare(b.path, "en"));
    const bundled = this.bundles.size > 0, standalone = (pages) => [...pages].filter((h) => !this.virtual.has(h)).sort();
    const value = { schema: bundled ? "native-browser-evidence/v5" : "native-browser-evidence/v4",
      records: this.records, structured: standalone(this.structured), packed: standalone(this.packed),
      ...(bundled ? { bundles: [...this.bundles].sort(([a], [b]) => a.localeCompare(b, "en")) } : {}),
      files, sha256: sha256(encoded(files)) };
    const bytes = encoded(value); assert.ok(bytes.length <= 32 * 1024 ** 2, "Native evidence manifest exceeds parser bounds");
    durable(join(this.root, "manifest.json"), bytes); this.sealed = true;
    assert.ok(encoded(inventory(this.root)).equals(encoded(files)), "Store inventory differs"); return value;
  }
}

export function openEvidence(folder) {
  const root = join(local(folder), "native-evidence");
  assert.ok(existsSync(root)); physical(root);
  assert.ok(lstatSync(join(root, "manifest.json")).size <= 32 * 1024 ** 2);
  const before = readBytes(join(root, "manifest.json"), 32 * 1024 ** 2), manifest = parse(before);
  const bundled = manifest.schema === "native-browser-evidence/v5", compressed = bundled || manifest.schema === "native-browser-evidence/v4";
  assert.ok(compressed || ["native-browser-evidence/v2", "native-browser-evidence/v3"].includes(manifest.schema));
  const paged = manifest.schema !== "native-browser-evidence/v2";
  exact(manifest, ["schema", "records", "files", "sha256", ...(paged ? ["structured"] : []),
    ...(compressed ? ["packed"] : []), ...(bundled ? ["bundles"] : [])]);
  const files = inventory(root); assert.ok(encoded(manifest.files).equals(encoded(files)), "Manifest inventory differs");
  assert.equal(manifest.sha256, sha256(encoded(files)));
  assert.ok(manifest.records && typeof manifest.records === "object" && !Array.isArray(manifest.records));
  const available = new Map(files.map((r) => [r.sha256, r])), used = new Set(), bundles = new Set(), virtual = new Map();
  if (bundled) {
    assert.ok(Array.isArray(manifest.bundles) && manifest.bundles.length > 0 && manifest.bundles.length <= available.size,
      "Malformed packed bundle inventory");
    let previous = "";
    for (const entry of manifest.bundles) {
      assert.ok(Array.isArray(entry) && entry.length === 2, "Malformed packed bundle");
      const [hash, parts] = entry;
      assert.ok(typeof hash === "string" && hash > previous && available.has(hash), "Duplicate, unordered or missing packed bundle");
      bundles.add(hash); previous = hash; indexBundle(virtual, available.get(hash), parts, available);
    }
    assert.ok(Array.isArray(manifest.structured) && manifest.structured.length <= available.size - bundles.size
      && Array.isArray(manifest.packed) && manifest.packed.length <= manifest.structured.length, "Packed page inventory exceeds bounds");
  }
  const logical = (hash) => virtual.get(hash)?.ref ?? (bundles.has(hash) ? undefined : available.get(hash));
  const structured = new Set(paged ? manifest.structured : []);
  if (paged) {
    assert.ok(Array.isArray(manifest.structured) && encoded([...structured].sort()).equals(encoded(manifest.structured)), "Noncanonical structured inventory");
    for (const hash of structured) assert.ok(available.has(hash) && !bundles.has(hash), "Missing structured page");
  }
  const packed = new Set(compressed ? manifest.packed : []), checkedPacked = new Set();
  if (compressed) {
    assert.ok(Array.isArray(manifest.packed) && encoded([...packed].sort()).equals(encoded(manifest.packed)), "Noncanonical packed inventory");
    for (const hash of packed) assert.ok(structured.has(hash), "Missing packed page");
  }
  for (const hash of virtual.keys()) { structured.add(hash); packed.add(hash); }
  for (const [name, ref] of Object.entries(manifest.records)) {
    assert.match(name, /^[a-z][a-z0-9-]{0,79}$/); reference(ref); assert.deepEqual(logical(ref.sha256), ref);
  }
  const read = (ref) => {
    reference(ref); assert.deepEqual(logical(ref.sha256), ref);
    const slice = virtual.get(ref.sha256), bytes = readPage(root, ref, slice);
    used.add(slice?.file.sha256 ?? ref.sha256); return bytes;
  };
  const json = (ref) => {
    if (!structured.has(ref.sha256)) return parse(read(ref));
    const isPacked = packed.has(ref.sha256);
    const seen = isPacked ? new Set() : null;
    const value = readJSON(ref, (page) => {
      assert.equal(packed.has(page.sha256), isPacked, "Mixed codecs in JSON record");
      const bytes = read(page); seen?.add(page.sha256); return bytes;
    }, structured, parse, isPacked);
    if (seen) for (const sha256 of seen) checkedPacked.add(sha256);
    return value;
  };
  return { manifest, read, json, finish() {
    assert.ok(before.equals(readBytes(join(root, "manifest.json"), 32 * 1024 ** 2)), "manifest changed during replay");
    assert.ok(encoded(inventory(root)).equals(encoded(files)), "evidence changed during replay");
    assert.ok(used.size === available.size && [...available.keys()].every((hash) => used.has(hash)), "unconsumed evidence blob");
    assert.equal(checkedPacked.size, packed.size, "packed JSON record not validated");
    return manifest;
  } };
}
