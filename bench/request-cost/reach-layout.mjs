// Conservative address normalization for the hosted x86-64 ELF probes. When GNU binutils
// cannot identify an operand and its target, leave every byte intact.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";

const tools = { encoding: /** @type {const} */ ("utf8"), maxBuffer: 128 * 1024 * 1024, env: { ...process.env, LC_ALL: "C" } };
const hex = (/** @type {string} */ text) => Number.parseInt(text, 16);
const digest = (/** @type {Buffer | string} */ value) => createHash("sha256").update(value).digest("hex");
const initial = /^(?:\.rodata|\.srodata|\.data|\.sdata|\.tdata|\.got|\.(?:preinit|init|fini)_array|\.ctors|\.dtors)(?:\.|$)/;
// The historical pair changed only LLVM's numeric decoration, not the Rust v0
// name. Keep the exact mangling, including crate and definition disambiguators,
// generic arguments, and closure numbers. In particular, do not merge fragments.
const rustClone = /^(_R[A-Za-z0-9_]+)\.llvm\.\d+$/;

/** A candidate only: extent pairing and relocation targets demand uniqueness. @param {string} name */
export function symbolIdentity(name) {
  return rustClone.exec(name)?.[1] ?? name;
}

/** @param {string} path @param {string} elf @param {Buffer} bytes @param {import('./reach.mjs').Code[]} code */
export function normalizedData(path, elf, bytes, code) {
  const locations = new Map(), identities = new Map(), ranges = new Map(), imports = new Map();
  const extent = (start, size) => ranges.set(`${start}:${size}`, { start, end: start + size });
  const nameAt = (/** @type {number} */ address, /** @type {string} */ identity) => {
    if (!locations.has(address)) locations.set(address, new Set());
    locations.get(address).add(identity);
    if (!identities.has(identity)) identities.set(identity, new Set());
    identities.get(identity).add(address);
  };
  const occurrences = new Map();
  for (const fn of code) for (const alias of new Set(fn.identities ?? fn.names)) occurrences.set(alias, (occurrences.get(alias) ?? 0) + 1);
  for (const fn of code) {
    const aliases = fn.identities ?? fn.names;
    if (fn.kind !== "function" || !fn.size) continue;
    extent(fn.start, fn.size);
    if (aliases.every(alias => occurrences.get(alias) === 1)) nameAt(fn.start, JSON.stringify(aliases));
  }
  const sections = new Map();
  for (const line of elf.split("\n")) {
    const section = /^\s*\[\s*(\d+)\]\s+(\S+)\s+\S+\s+([0-9a-f]+)\s+([0-9a-f]+)\s+([0-9a-f]+)\s+\S+\s+([A-Z]+)\s/.exec(line);
    if (!section || !initial.test(section[2]) || !section[6].includes("A")) continue;
    const [, index, name, address, offset, length] = section;
    const start = hex(address), file = hex(offset), end = start + hex(length);
    if (![start, file, end, file + end - start].every(Number.isSafeInteger) || file + end - start > bytes.length) throw new Error("invalid initialized data extent");
    if ([...sections.values()].some(entry => entry.name === name)) throw new Error("ambiguous initialized ELF section name");
    const raw = bytes.subarray(file, file + end - start);
    sections.set(index, { name, start, end, raw, normalized: Buffer.from(raw), relocations: [], symbols: [] });
  }
  let dynamic = false;
  for (const line of elf.split("\n")) {
    if (line.startsWith("Symbol table ")) dynamic = line.startsWith("Symbol table '.dynsym'");
    const imported = dynamic && /^\s*(\d+):\s+0+\s+\d+\s+\S+\s+\S+\s+\S+\s+UND\s+(\S+)(?:\s+\(\d+\))?\s*$/.exec(line);
    if (imported) imports.set(Number(imported[1]), imported[2]);
    const symbol = /^\s*\d+:\s+([0-9a-f]+)\s+(\d+)\s+(OBJECT|NOTYPE)\s+\S+\s+\S+\s+(\d+)\s+(\S+)\s*$/.exec(line);
    const section = symbol && sections.get(symbol[4]);
    if (!section) continue;
    const address = hex(symbol[1]), size = Number(symbol[2]);
    if (!Number.isSafeInteger(address + size) || address < section.start || address + size > section.end) {
      if (size && symbol[3] === "OBJECT") throw new Error("invalid initialized ELF object extent");
      continue;
    }
    const identity = symbolIdentity(symbol[5]);
    nameAt(address, JSON.stringify([section.name, identity]));
    if (size && symbol[3] === "OBJECT") {
      extent(address, size);
      section.symbols.push({ name: symbol[5], identity, start: address - section.start, size });
    }
  }
  const targets = new Map();
  for (const [at, names] of locations) {
    if (names.size !== 1) continue;
    const [name] = names;
    if (identities.get(name).size === 1) targets.set(at, name);
  }
  const x64 = /Machine:\s+Advanced Micro Devices X86-64/.test(execFileSync("readelf", ["-h", "--", path], tools));
  if (!x64) throw new Error("reach data comparison requires x86-64 ELF");
  const extents = [...ranges.values()];
  const relative = at => {
    if (!Number.isSafeInteger(at)) return null;
    if (targets.has(at)) return ["local", targets.get(at), 0];
    // An interior pointer can be expressed as symbol + offset only when its complete
    // containing extent is unique. No guessing by nearest symbol or section address.
    const found = extents.filter(r => r.start <= at && at < r.end);
    if (found.length !== 1 || !targets.has(found[0].start)) return null;
    return ["local", targets.get(found[0].start), at - found[0].start];
  };
  const listing = execFileSync("readelf", ["-Wrd", "--", path], tools);
  const eager = /\(BIND_NOW\)|\(FLAGS(?:_1)?\)[^\n]*\b(?:BIND_NOW|NOW)\b/.test(listing);
  const byAddress = [...sections.values()];
  const slots = new Map();
  for (const line of listing.split("\n")) {
    const m = /^\s*([0-9a-f]+)\s+([0-9a-f]+)\s+(R_\S+)\s*(.*?)\s*$/.exec(line);
    if (!m) continue;
    const [, address, info, kind, value] = m;
    const at = hex(address);
    const section = byAddress.find(({ start, end }) => start <= at && at < end);
    if (!section) continue;
    let target = null;
    const known = /^R_X86_64_(?:RELATIVE|64|GLOB_DAT|JUMP_SLOT)$/.test(kind);
    if (kind === "R_X86_64_RELATIVE" && /^[0-9a-f]+$/.test(value)) target = relative(hex(value));
    else if (known && (kind !== "R_X86_64_JUMP_SLOT" || eager)) {
      const name = imports.get(Number(BigInt(`0x${info}`) >> 32n));
      const external = /^0+\s+(\S+)\s+([+-])\s+([0-9a-f]+)$/.exec(value);
      if (external && external[1] === name) target = ["import", name, (BigInt(`0x${external[3]}`) * (external[2] === "-" ? -1n : 1n)).toString()];
    }
    section.relocations.push({ offset: at - section.start, kind, value, target, known });
  }
  const data = byAddress.map(({ name, start, raw, normalized, relocations, symbols }) => {
    relocations.sort((a, b) => a.offset - b.offset);
    // The supported forms overwrite eight bytes. Do not erase stored bytes where a
    // different relocation may also write them, or where the write crosses the section.
    const known = relocations.every(r => r.known);
    const fields = relocations.map(({ offset, kind, value, target }, i) => {
      const replace = known && target && offset + 8 <= raw.length
        && (i === 0 || relocations[i - 1].offset + 8 <= offset)
        && (i + 1 === relocations.length || offset + 8 <= relocations[i + 1].offset);
      if (!replace) return { offset, entry: [offset, kind, value], resolved: false };
      normalized.fill(0, offset, offset + 8);
      const at = start + offset;
      if (/^\.got(?:\.plt)?$/.test(name) && !targets.has(at)) {
        const key = JSON.stringify([name, kind, target]);
        if (!slots.has(key)) slots.set(key, []);
        slots.get(key).push(at);
      }
      return { offset, entry: [offset, kind, target], resolved: true };
    });
    return {
      name, digest: digest(raw), normalized: digest(Buffer.concat([normalized, Buffer.from(JSON.stringify(fields.map(f => f.entry)))])),
      resolved: fields.filter(f => f.resolved).length, unresolved: fields.filter(f => !f.resolved).length,
      symbols: [...new Map(symbols.map(({ name, identity, start, size }) => {
        const end = start + size;
        const entries = fields.filter(f => f.offset < end && f.offset + 8 > start);
        const complete = entries.every(f => f.offset >= start && f.offset + 8 <= end);
        const body = (complete ? normalized : raw).subarray(start, end);
        const signature = entries.map(({ entry: [offset, ...rest] }) => [offset - start, ...rest]);
        const hash = digest(Buffer.concat([body, Buffer.from(JSON.stringify(signature))]));
        return [`${start}:${size}:${name}`, { name, identity, size, hash, unresolved: entries.filter(f => !f.resolved).length + (complete ? 0 : 1) }];
      })).values()],
    };
  });
  for (const [key, addresses] of slots) if (addresses.length === 1) targets.set(addresses[0], key);
  return { targets, data };
}

/** @param {number} address @param {Buffer} bytes @param {string} operands */
export function relativeOperand(address, bytes, operands) {
  // Direct near call/jump and conditional branches; no prefixes or indirect forms.
  let from = 0, width = 0;
  if (bytes.length === 5 && (bytes[0] === 0xe8 || bytes[0] === 0xe9)) [from, width] = [1, 4];
  else if (bytes.length === 6 && bytes[0] === 0x0f && (bytes[1] & 0xf0) === 0x80) [from, width] = [2, 4];
  else if (bytes.length === 2 && (bytes[0] === 0xeb || (bytes[0] & 0xf0) === 0x70)) [from, width] = [1, 1];
  else {
    const rip = /(?:^|[\s,])\*?(-?0x[0-9a-f]+)\(%rip\).*#\s*([0-9a-f]+)\b/.exec(operands);
    if (!rip || /%(?:fs|gs):/.test(operands)) return null;
    const displacement = hex(rip[1]);
    if (address + bytes.length + displacement !== hex(rip[2])) return null;
    const offsets = [];
    for (let at = 2; at + 4 <= bytes.length; at++) {
      if ((bytes[at - 1] & 0xc7) === 5 && bytes.readInt32LE(at) === displacement) offsets.push(at);
    }
    if (offsets.length !== 1) return null;
    [from, width] = [offsets[0], 4];
  }
  return { from, width, target: address + bytes.length + bytes.readIntLE(from, width) };
}

/** @param {string} path @param {Buffer} binary @param {import('./reach.mjs').Code[]} code @param {Map<number, string>} targets */
export function normalizedCode(path, binary, code, targets) {
  const output = execFileSync("objdump", ["-dw", "--", path], tools);
  const replacements = code.map(() => []);
  let first = 0;
  for (const line of output.split("\n")) {
    const m = /^\s*([0-9a-f]+):\s+((?:[0-9a-f]{2} )+)\s+(.+)$/.exec(line);
    if (!m) continue;
    const address = hex(m[1]);
    const bytes = Buffer.from(m[2].replaceAll(" ", ""), "hex");
    const operand = relativeOperand(address, bytes, m[3]);
    const target = operand && targets.get(operand.target);
    if (!target) continue;
    // GNU objdump can restart at another section. Do not skip its ranges as a result.
    if (first >= code.length || address < code[first].start) first = 0;
    // Find all containing extents; overlaps are not assigned an arbitrary winner.
    while (first < code.length && code[first].start + code[first].size <= address) first++;
    for (let i = first; i < code.length && code[i].start <= address; i++) {
      if (address + bytes.length <= code[i].start + code[i].size && code[i].kind === "function") {
        replacements[i].push([address - code[i].start + operand.from, operand.width, target]);
      }
    }
  }
  // Reconstruct the extents directly from the ELF bytes, not from printed disassembly.
  const sections = execFileSync("readelf", ["-WS", "--", path], tools).split("\n").flatMap(line => {
    const m = /^\s*\[\s*\d+\]\s+\S+\s+PROGBITS\s+([0-9a-f]+)\s+([0-9a-f]+)\s+([0-9a-f]+)\s+\S+\s+([A-Z]+)\s/.exec(line);
    return m?.[4].includes("X") ? [{ start: hex(m[1]), file: hex(m[2]), end: hex(m[1]) + hex(m[3]) }] : [];
  });
  return code.map((entry, i) => {
    if (!replacements[i].length) return entry;
    const section = sections.find(s => s.start <= entry.start && entry.start + entry.size <= s.end);
    if (!section) return entry;
    const start = section.file + entry.start - section.start;
    const bytes = readCode(start, entry.size);
    if (digest(bytes) !== entry.digest) throw new Error("disassembly and ELF extent disagree");
    for (const [offset, width] of replacements[i]) bytes.fill(0, offset, offset + width);
    return { ...entry, normalized: digest(Buffer.concat([bytes, Buffer.from(JSON.stringify(replacements[i]))])) };
  });
  function readCode(start, size) {
    return Buffer.from(binary.subarray(start, start + size));
  }
}
