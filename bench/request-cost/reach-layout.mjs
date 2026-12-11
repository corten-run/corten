// Conservative address normalization for the hosted x86-64 ELF probes. When GNU binutils
// cannot identify an operand and its target, leave every byte intact.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";

const tools = { encoding: /** @type {const} */ ("utf8"), maxBuffer: 128 * 1024 * 1024, env: { ...process.env, LC_ALL: "C" } };
const hex = (/** @type {string} */ text) => Number.parseInt(text, 16);
const digest = (/** @type {Buffer | string} */ value) => createHash("sha256").update(value).digest("hex");
const initial = /^(?:\.rodata|\.srodata|\.data|\.sdata|\.tdata|\.got|\.(?:preinit|init|fini)_array|\.ctors|\.dtors)(?:\.|$)/;
const rustSymbol = /^(?<stem>_R[A-Za-z0-9_]+|_ZN[A-Za-z0-9_$]+17h[0-9a-f]{16}E)(?:\.(?:llvm\.\d+|cold(?:\.\d+)?|part\.\d+))*$/;

/** A candidate identity only. Extent pairing and relocation targets separately demand uniqueness. @param {string[]} names */
export function symbolIdentities(names) {
  const selected = [...new Set(names)].flatMap(name => {
    const match = rustSymbol.exec(name);
    return match ? [[name, match.groups.stem]] : [];
  });
  if (!selected.length) return new Map();
  const output = execFileSync("c++filt", ["--format=rust"], { ...tools, input: selected.map(([, stem]) => stem).join("\n") + "\n" }).trimEnd().split(/\r?\n/);
  if (output.length !== selected.length) throw new Error("Rust symbol demangler did not return one line per name");
  return new Map(selected.flatMap(([name, stem], i) => {
    if (!output[i] || output[i] === stem) return [];
    // Preserve generic arguments and closure numbers. Demangling does not prove that
    // differently numbered closures are the same definition.
    const path = stem.startsWith("_ZN") ? output[i].replace(/::h[0-9a-f]{16}$/, "") : output[i].replace(/(?<=\w)\[[0-9a-f]{1,16}\](?=::|$)/g, "");
    return [[name, path]];
  }));
}

/** @param {string} path @param {string} elf @param {Buffer} bytes @param {import('./reach.mjs').Code[]} code */
export function normalizedData(path, elf, bytes, code) {
  const locations = new Map(), identities = new Map();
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
    if (fn.kind === "function" && fn.size && aliases.every(alias => occurrences.get(alias) === 1)) nameAt(fn.start, JSON.stringify(aliases));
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
  for (const line of elf.split("\n")) {
    const symbol = /^\s*\d+:\s+([0-9a-f]+)\s+(\d+)\s+(OBJECT|NOTYPE)\s+\S+\s+\S+\s+(\d+)\s+(\S+)\s*$/.exec(line);
    const section = symbol && sections.get(symbol[4]);
    if (!section) continue;
    const address = hex(symbol[1]), size = Number(symbol[2]);
    if (!Number.isSafeInteger(address + size) || address < section.start || address + size > section.end) {
      if (size && symbol[3] === "OBJECT") throw new Error("invalid initialized ELF object extent");
      continue;
    }
    nameAt(address, JSON.stringify([section.name, symbol[5]]));
    if (size && symbol[3] === "OBJECT") section.symbols.push({ name: symbol[5], start: address - section.start, size });
  }
  const targets = new Map();
  for (const [at, names] of locations) {
    if (names.size !== 1) continue;
    const [name] = names;
    if (identities.get(name).size === 1) targets.set(at, name);
  }
  const x64 = /Machine:\s+Advanced Micro Devices X86-64/.test(execFileSync("readelf", ["-h", "--", path], tools));
  if (!x64) throw new Error("reach data comparison requires x86-64 ELF");
  // The dynamic relocation table is part of the initial contents even when its destination
  // holds zero on disk. Normalize only RELA absolute pointers to an exact unique target.
  const relocs = execFileSync("readelf", ["-Wr", "--", path], tools);
  const byAddress = [...sections.values()];
  const slots = new Map();
  for (const line of relocs.split("\n")) {
    const m = /^\s*([0-9a-f]+)\s+[0-9a-f]+\s+(R_\S+)\s*(.*?)\s*$/.exec(line);
    if (!m) continue;
    const at = hex(m[1]);
    const section = byAddress.find(({ start, end }) => start <= at && at < end);
    if (!section) continue;
    const offset = at - section.start;
    if (/^\.got(?:\.plt)?$/.test(section.name) && /^R_X86_64_(?:GLOB_DAT|JUMP_SLOT)$/.test(m[2]) && !targets.has(at)) {
      // A RIP-relative reference to an imported symbol's slot may move even though
      // the imported symbol, its version and the relocation itself have not changed.
      const external = /^0+\s+(\S+)\s+\+\s+0$/.exec(m[3]);
      if (external && offset + 8 <= section.raw.length) {
        const key = JSON.stringify([section.name, m[2], external[1]]);
        if (!slots.has(key)) slots.set(key, []);
        slots.get(key).push(at);
      }
    }
    const target = m[2] === "R_X86_64_RELATIVE" && /^[0-9a-f]+$/.test(m[3]) && targets.get(hex(m[3]));
    if (target && offset + 8 <= section.raw.length) {
      section.normalized.fill(0, offset, offset + 8);
      section.relocations.push([offset, m[2], target]);
    } else {
      section.relocations.push([offset, m[2], m[3]]);
    }
  }
  for (const [key, addresses] of slots) if (addresses.length === 1) targets.set(addresses[0], key);
  const data = byAddress.map(({ name, raw, normalized, relocations, symbols }) => ({
    name, digest: digest(raw), normalized: digest(Buffer.concat([normalized, Buffer.from(JSON.stringify(relocations))])),
    symbols: [...new Map(symbols.map(({ name, start, size }) => {
      const relative = relocations.filter(([at]) => at >= start && at < start + size).map(([at, ...value]) => [at - start, ...value]);
      const hash = digest(Buffer.concat([normalized.subarray(start, start + size), Buffer.from(JSON.stringify(relative))]));
      return [`${start}:${size}:${name}`, { name, size, hash }];
    })).values()],
  }));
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
    const rip = /(?:^|[\s,])(-?0x[0-9a-f]+)\(%rip\).*#\s*([0-9a-f]+)\b/.exec(operands);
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
