// The reach of the counted instructions in a probe ELF, not a call graph or a source map.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { readFileSync, realpathSync } from "node:fs";
import { normalizedCode, normalizedData } from "./reach-layout.mjs";

const sha256 = (/** @type {Buffer} */ bytes) => createHash("sha256").update(bytes).digest("hex");
/** @typedef {{ kind: 'function' | 'section', names: string[], start: number, size: number, digest: string | null, normalized?: string }} Code */
/** @typedef {{ binary: string, sha256: string, extentSha256?: string, code: Code[], ends: number[], data?: { name: string, digest: string, normalized: string }[] }} Image */
/** @typedef {{ functions: number[], mapped: number, outside: number, unknown: number }} Reach */

/** Read the actual bytes using GNU readelf's ELF section offsets and symbol extents. @param {string} binary */
export function image(binary, { normalize = true } = {}) {
  const path = realpathSync(binary);
  const bytes = readFileSync(path);
  const elf = execFileSync("readelf", ["-WSs", "--sym-base=10", "--", path], {
    encoding: "utf8", env: { ...process.env, LC_ALL: "C" }, maxBuffer: 16 * 1024 * 1024,
  });
  const code = executableCode(elf, bytes);
  let end = 0;
  const ends = code.map(({ start, size }) => (end = Math.max(end, start + size)));
  const extentSha256 = sha256(Buffer.from(JSON.stringify(code)));
  const index = { binary: path, sha256: sha256(bytes), extentSha256, code, ends };
  if (!normalize) return index;
  const { targets, data } = normalizedData(path, elf, bytes, code);
  return { ...index, code: normalizedCode(path, bytes, code, targets), data };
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
 * Callgrind uses absolute addresses for unnamed objects. Only a stable, file-backed
 * executable mapping with a different device/inode can account for one as external code.
 * @param {string} binary @param {string[]} maps
 */
function externalMappings(binary, maps) {
  if (maps.length !== 2) return [];
  const before = new Set(maps[0].split("\n"));
  const files = maps[1].split("\n").filter((line) => before.has(line)).flatMap((line) => {
    const m = /^([0-9a-f]+)-([0-9a-f]+) ..x[ps] [0-9a-f]+ ([0-9a-f:]+ +[1-9]\d*) +(\/.*)$/.exec(line);
    return m && !m[4].endsWith(" (deleted)") ? [{ start: parseInt(m[1], 16), end: parseInt(m[2], 16), inode: m[3], path: m[4] }] : [];
  });
  const own = new Set(files.filter((f) => f.path === binary).map((f) => f.inode));
  return own.size ? files.filter((f) => !own.has(f.inode)) : [];
}

/**
 * Read self Ir only: the cost line immediately after `calls=` is inclusive, not another
 * execution of its caller. Count every self cost and reconcile it against each dump's total.
 * `ob=` is the charged object; `cob=` is only the called object's name. Never use the warm dump.
 * @param {Image} image @param {string[]} profiles @param {number} expected @param {string[]} [maps] @returns {Reach}
 */
export function windowReach(image, profiles, expected, maps = []) {
  let mapped = 0, outside = 0, unknown = 0;
  const external = externalMappings(image.binary, maps);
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
        if (object === image.binary) {
          let ids = locations.get(cost[1]);
          if (ids === undefined) {
            ids = covering(image, Number(cost[1]));
            locations.set(cost[1], ids);
          }
          if (!ids.length) unknown += ir;
          else {
            mapped += ir;
            for (const id of ids) functions.add(id);
          }
        } else if (!object || object === "???") {
          const address = Number(cost[1]);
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
 * Match a unique exact alias set, then compare its bytes. A repeated identity or an extent
 * without bytes is unmatched, never an unchanged function. A missing unique identity is an
 * addition/removal, not a guess based on similarly demangled names or where the code landed.
 * @param {Code[]} base @param {Code[]} head
 * @returns {{ status: 'changed' | 'added' | 'removed' | 'unmatched' | 'layout only', base?: number, head?: number }[]}
 */
export function differences(base, head) {
  const group = (/** @type {Code[]} */ code) => {
    const byName = new Map();
    for (const [i, entry] of code.entries()) {
      const key = JSON.stringify([entry.kind, entry.names]);
      if (!byName.has(key)) byName.set(key, []);
      byName.get(key).push(i);
    }
    return byName;
  };
  const as = group(base), bs = group(head);
  /** @type {ReturnType<typeof differences>} */
  const result = [];
  for (const key of new Set([...as.keys(), ...bs.keys()])) {
    const a = as.get(key) ?? [], b = bs.get(key) ?? [];
    if (a.length > 1 || b.length > 1 || a.some((i) => base[i].digest === null) || b.some((i) => head[i].digest === null)) {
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
