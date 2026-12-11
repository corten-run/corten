// The reach of the counted instructions in a probe ELF, not a call graph or a source map.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync, realpathSync } from "node:fs";
import { normalizedCode, normalizedData, symbolIdentities } from "./reach-layout.mjs";

const sha256 = (/** @type {Buffer} */ bytes) => createHash("sha256").update(bytes).digest("hex");
/** @typedef {{ kind: 'function' | 'section', names: string[], identities?: string[], start: number, size: number, digest: string | null, normalized?: string }} Code */
/** @typedef {{ address: number, offset: number, size: number }} Segment */
/** @typedef {{ binary: string, sha256: string, extentSha256?: string, code: Code[], ends: number[], segments?: Segment[], data?: { name: string, digest: string, normalized: string }[] }} Image */

export const codeIdentity = (/** @type {Code} */ entry) => JSON.stringify([entry.kind, entry.identities ?? entry.names]);
/** @typedef {{ functions: number[], mapped: number, outside: number, unknown: number }} Reach */

/** Read the actual bytes using GNU readelf's ELF section offsets and symbol extents. @param {string} binary */
export function image(binary, { normalize = true } = {}) {
  const path = realpathSync(binary);
  const bytes = readFileSync(path);
  const elf = execFileSync("readelf", ["-WlSs", "--sym-base=10", "--", path], {
    encoding: "utf8", env: { ...process.env, LC_ALL: "C" }, maxBuffer: 16 * 1024 * 1024,
  });
  const code = executableCode(elf, bytes);
  let end = 0;
  const ends = code.map(({ start, size }) => (end = Math.max(end, start + size)));
  const segments = executableSegments(elf, bytes.length);
  const extentSha256 = sha256(Buffer.from(JSON.stringify({ code, segments })));
  const index = { binary: path, sha256: sha256(bytes), extentSha256, code, ends, segments };
  if (!normalize) return index;
  const names = symbolIdentities(code.flatMap(entry => entry.names));
  const identified = code.map(entry => ({ ...entry, identities: entry.names.map(name => names.get(name) ?? name).sort() }));
  const { targets, data } = normalizedData(path, elf, bytes, identified);
  return { ...index, code: normalizedCode(path, bytes, identified, targets), data };
}

/** @param {string} elf @param {number} length @returns {Segment[]} */
export function executableSegments(elf, length) {
  const segments = [];
  for (const line of elf.split("\n")) {
    const match = /^\s*LOAD\s+(0x[0-9a-f]+)\s+(0x[0-9a-f]+)\s+0x[0-9a-f]+\s+(0x[0-9a-f]+)\s+0x[0-9a-f]+\s+([RWE ]+)\s+0x[0-9a-f]+\s*$/.exec(line);
    if (!match?.[4].includes("E")) continue;
    const [offset, address, size] = match.slice(1, 4).map(Number);
    if (![address + size, offset + size].every(Number.isSafeInteger) || offset + size > length) throw new Error("invalid executable ELF load segment");
    if (size) segments.push({ address, offset, size });
  }
  if (!segments.length) throw new Error("probe ELF has no file-backed executable load segment");
  return segments;
}

/** @param {string} elf @param {Buffer} bytes @returns {Code[]} */
export function executableCode(elf, bytes) {
  if (!/^Symbol table '\.symtab' /m.test(elf)) throw new Error("probe ELF has no full symbol table");
  const sections = new Map();
  const functions = new Map();
  const lines = elf.split("\n");
  for (const line of lines) {
    const section = /^\s*\[\s*(\d+)\]\s+(\S+)\s+PROGBITS\s+([0-9a-f]+)\s+([0-9a-f]+)\s+([0-9a-f]+)\s+[0-9a-f]+\s+(\S+)/.exec(line);
    if (!section || !section[6].includes("X")) continue;
    const [, index, name, address, offset, length] = section;
    const [start, file, size] = [address, offset, length].map((n) => Number.parseInt(n, 16));
    if (![start, file, size, start + size, file + size].every(Number.isSafeInteger) || file + size > bytes.length) {
      throw new Error("invalid executable ELF section extent");
    }
    sections.set(index, { name, start, file, size, entries: [] });
  }
  for (const line of lines) {
    const symbol = /^\s*\d+:\s+([0-9a-f]+)\s+(\d+)\s+(?:FUNC|IFUNC)\s+\S+\s+\S+\s+(\d+)\s+(\S+)\s*$/.exec(line);
    if (!symbol) continue;
    const [, address, length, index, name] = symbol;
    const section = sections.get(index);
    if (!section) continue;
    const start = Number.parseInt(address, 16), size = Number(length);
    const offset = start - section.start;
    if (!Number.isSafeInteger(offset + size) || offset < 0 || offset + size > section.size) {
      throw new Error("invalid executable ELF function extent");
    }
    const key = `${start}:${size}`;
    let entry = functions.get(key);
    if (!entry) {
      entry = { kind: "function", names: new Set(), start, size, digest: size ? sha256(bytes.subarray(section.file + offset, section.file + offset + size)) : null };
      functions.set(key, entry);
      section.entries.push(entry);
    }
    entry.names.add(name);
  }
  if (!functions.size) throw new Error("probe ELF has no executable function symbols");
  const code = [];
  const crt = new Set(["deregister_tm_clones", "register_tm_clones", "__do_global_dtors_aux", "frame_dummy", "_init", "_fini"]);
  for (const { name, start, file, size, entries } of sections.values()) {
    let end = start;
    entries.sort((a, b) => a.start - b.start || b.size - a.size);
    for (const [i, entry] of entries.entries()) {
      const names = [...entry.names].sort();
      const next = entries[i + 1]?.start ?? start + size;
      if (!entry.size && entry.start >= end && entry.start < next && names.every(name => crt.has(name))) {
        // GNU start files omit sizes. Compare the whole interval to the next symbol,
        // including padding. Ordinary unsized functions still have no proven range.
        const offset = file + entry.start - start;
        const length = next - entry.start;
        code.push({ kind: "function", names, start: entry.start, size: length, digest: sha256(bytes.subarray(offset, offset + length)) });
      } else {
        code.push({ ...entry, names });
      }
      end = Math.max(end, entry.start + entry.size);
    }
    // Linker stubs such as .plt may have no ELF function symbols; compare the whole section.
    if (!entries.length && size) code.push({ kind: "section", names: [name], start, size, digest: sha256(bytes.subarray(file, file + size)) });
  }
  return code.sort((a, b) => a.start - b.start || a.size - b.size);
}

/** Find all extents containing an instruction. Overlapping functions both get credit. @param {Image} image @param {number} at */
function covering({ code, ends }, at) {
  let first = 0, stop = code.length;
  while (first < stop) {
    const mid = (first + stop) >>> 1;
    if (ends[mid] < at) first = mid + 1;
    else stop = mid;
  }
  const found = [];
  for (let i = first; i < code.length && code[i].start <= at; i++) {
    const { start, size } = code[i];
    if (at < start + size || (!size && at === start)) found.push(i);
  }
  return found;
}

/**
 * Callgrind uses absolute addresses for unnamed objects. Require the same file-backed
 * executable mapping at both dates. Identify external objects by device/inode and translate
 * an address in the probe using the intersection of its mapped file offsets and ELF loads.
 * @param {string} binary @param {string[]} maps
 */
function stableMappings(binary, maps) {
  if (maps.length !== 2) return { own: [], outside: [] };
  const before = new Set(maps[0].split("\n"));
  const files = maps[1].split("\n").filter((line) => before.has(line)).flatMap((line) => {
    const m = /^([0-9a-f]+)-([0-9a-f]+) ..x[ps] ([0-9a-f]+) ([0-9a-f:]+ +[1-9]\d*) +(\/.*)$/.exec(line);
    if (!m || m[5].endsWith(" (deleted)")) return [];
    const [start, end, offset] = m.slice(1, 4).map(n => Number.parseInt(n, 16));
    return [start, end, offset, offset + end - start].every(Number.isSafeInteger) && start < end ? [{ start, end, offset, inode: m[4], path: m[5] }] : [];
  });
  const own = files.filter(f => f.path === binary);
  const inodes = new Set(own.map(f => f.inode));
  return inodes.size === 1 ? { own, outside: files.filter(f => !inodes.has(f.inode)) } : { own: [], outside: [] };
}

function probeAddress(at, segments, own) {
  const mapped = own.filter(f => f.start <= at && at < f.end);
  if (mapped.length !== 1) return null;
  const offset = mapped[0].offset + (at - mapped[0].start);
  const loads = segments.filter(s => s.offset <= offset && offset < s.offset + s.size);
  return loads.length === 1 ? loads[0].address + (offset - loads[0].offset) : null;
}

/**
 * Read self Ir only: the cost line immediately after `calls=` is inclusive, not another
 * execution of its caller. Count every self cost and reconcile it against each dump's total.
 * `ob=` is the charged object; `cob=` is only the called object's name. Never use the warm dump.
 * @param {Image} image @param {string[]} profiles @param {number} expected @param {string[]} [maps] @returns {Reach}
 */
export function windowReach(image, profiles, expected, maps = []) {
  let mapped = 0, outside = 0, unknown = 0;
  const { own, outside: external } = stableMappings(image.binary, maps);
  const functions = new Set();
  const locations = new Map();
  for (const profile of profiles) {
    let object, inclusive = false, positions = false, events = false, total, sum = 0;
    for (const line of profile.split("\n")) {
      if (line.startsWith("positions:")) positions = line.trimEnd() === "positions: instr line";
      else if (line.startsWith("events:")) events = line.trimEnd() === "events: Ir";
      else if (line.startsWith("totals:")) total = Number(line.slice(7));
      else if (line.startsWith("ob=")) object = line.slice(3);
      else if (line.startsWith("calls=")) inclusive = true;
      else if (/^[0-9]/.test(line)) {
        const cost = /^(0x[0-9a-f]+|\d+) \d+ (\d+)\s*$/.exec(line);
        if (!cost || !positions || !events) throw new Error("unexpected Callgrind instruction cost line");
        if (inclusive) { inclusive = false; continue; }
        const ir = Number(cost[2]);
        sum += ir;
        if (ir === 0) continue;
        const unnamed = !object || object === "???";
        const address = Number(cost[1]);
        const probe = object === image.binary ? address : unnamed ? probeAddress(address, image.segments ?? [], own) : null;
        if (probe !== null) {
          let ids = locations.get(probe);
          if (ids === undefined) {
            ids = covering(image, probe);
            locations.set(probe, ids);
          }
          if (!ids.length) unknown += ir;
          else {
            mapped += ir;
            for (const id of ids) functions.add(id);
          }
        } else if (unnamed) {
          if (external.some(({ start, end }) => address >= start && address < end)) outside += ir;
          else unknown += ir;
        } else outside += ir;
      }
    }
    if (!positions || !events || inclusive || !Number.isSafeInteger(total) || total !== sum) {
      throw new Error("Callgrind self costs do not account for the dump's instructions");
    }
  }
  if (!mapped || mapped + outside + unknown !== expected) throw new Error("reach does not account for the counted window");
  return { functions: [...functions].sort((a, b) => a - b), mapped, outside, unknown };
}

/**
 * Match a unique alias set, using only recognized Rust naming normalization where available.
 * A repeated identity or an extent without bytes is unmatched, never an unchanged function.
 * A missing unique identity is an addition/removal, not a guess based on its placement.
 * @param {Code[]} base @param {Code[]} head
 * @returns {{ status: 'changed' | 'added' | 'removed' | 'unmatched' | 'layout only', base?: number, head?: number }[]}
 */
export function differences(base, head) {
  const group = (/** @type {Code[]} */ code) => {
    const groups = new Map(), counts = new Map();
    for (const [i, entry] of code.entries()) {
      const key = codeIdentity(entry);
      if (!groups.has(key)) groups.set(key, []);
      groups.get(key).push(i);
      for (const name of new Set(entry.identities ?? entry.names)) counts.set(name, (counts.get(name) ?? 0) + 1);
    }
    const ambiguous = new Set(code.flatMap((entry, i) => (entry.identities ?? entry.names).some(name => counts.get(name) > 1) ? [i] : []));
    return { groups, ambiguous };
  };
  const aIndex = group(base), bIndex = group(head), as = aIndex.groups, bs = bIndex.groups;
  /** @type {ReturnType<typeof differences>} */
  const result = [];
  for (const key of new Set([...as.keys(), ...bs.keys()])) {
    const a = as.get(key) ?? [], b = bs.get(key) ?? [];
    if (a.length > 1 || b.length > 1 || a.some(i => base[i].digest === null || aIndex.ambiguous.has(i)) || b.some(i => head[i].digest === null || bIndex.ambiguous.has(i))) {
      for (const i of a) result.push({ status: "unmatched", base: i });
      for (const i of b) result.push({ status: "unmatched", head: i });
    } else if (!a.length) result.push({ status: "added", head: b[0] });
    else if (!b.length) result.push({ status: "removed", base: a[0] });
    else if (base[a[0]].digest !== head[b[0]].digest || base[a[0]].normalized !== head[b[0]].normalized) {
      const same = base[a[0]].normalized && base[a[0]].normalized === head[b[0]].normalized;
      result.push({ status: same ? "layout only" : "changed", base: a[0], head: b[0] });
    }
  }
  return result;
}
