import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { test } from "node:test";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { relativeOperand, symbolIdentity } from "./reach-layout.mjs";
import { differences, executableCode, executableSegments, image, windowReach } from "./reach.mjs";
import { mapCases, pairFor, validatedReach } from "./reach-report.mjs";

function fixture(head = false) {
  // Reorder the unchanged symbol; change bytes in one reached and one unreached function.
  const symbols = [
    [head ? "110" : "100", 4, "same"],
    [head ? "100" : "110", 4, "hot"],
    ["120", 4, "cold"],
    ["130", 4, "duplicate"],
    ...(head ? [["140", 4, "duplicate"]] : []),
    ["150", 4, head ? "next" : "previous"],
    ["160", 0, "unsized"],
  ];
  const elf = [
    "  [ 4] .text PROGBITS 00000100 000020 000080 00 AX 0 0 16",
    "  [ 5] .plt  PROGBITS 00000200 0000a0 000010 00 AX 0 0 16",
    "Symbol table '.symtab' contains 9 entries:",
    ...symbols.map(([start, size, name], i) => ` ${i}: ${start} ${size} FUNC LOCAL DEFAULT 4 ${name}`),
    ` 9: ${head ? "110" : "100"} 4 FUNC GLOBAL DEFAULT 4 same_alias`,
  ].join("\n");
  const bytes = Buffer.alloc(0xb0);
  bytes.write("same", head ? 0x30 : 0x20);
  bytes.write(head ? "hot2" : "hot1", head ? 0x20 : 0x30);
  bytes.write(head ? "new!" : "old!", 0x40);
  const code = executableCode(elf, bytes);
  let end = 0;
  const ends = code.map(({ start, size }) => (end = Math.max(end, start + size)));
  return { binary: "/probe", sha256: head ? "head" : "base", extentSha256: "index", code, ends };
}

const profile = (/** @type {string[]} */ lines, /** @type {number} */ sum) => [
  "positions: instr line", "events: Ir", ...lines, `totals: ${sum}`, "",
].join("\n");

test("reach matches exact bytes, including changes neither window reached", () => {
  const base = fixture(), head = fixture(true);
  const first = windowReach(base, [profile(["ob=/probe", "0x100 0 3", "0x111 0 2", "0x200 0 1"], 6)], 6);
  const second = windowReach(head, [profile(["ob=/probe", "0x100 0 4", "0x112 0 2"], 6)], 6);
  const changed = differences(base.code, head.code);
  const named = changed.map(({ status, base: b, head: h }) => [status, (b === undefined ? head.code[h] : base.code[b]).names[0]]);
  assert.deepEqual(first.functions.map((i) => base.code[i].names[0]), ["same", "hot", ".plt"]);
  assert.deepEqual(second.functions.map((i) => head.code[i].names[0]), ["hot", "same"]);
  assert.deepEqual(named, [["changed", "hot"], ["changed", "cold"], ["unmatched", "duplicate"], ["unmatched", "duplicate"],
    ["unmatched", "duplicate"], ["removed", "previous"], ["unmatched", "unsized"], ["unmatched", "unsized"], ["added", "next"]]);
  assert.deepEqual(changed.filter(({ base: i }) => first.functions.includes(i)).map(({ base: i }) => base.code[i].names), [["hot"]]);
  assert.deepEqual(changed.filter(({ head: i }) => second.functions.includes(i)).map(({ head: i }) => head.code[i].names), [["hot"]]);
  const uncertain = windowReach(base, [profile(["ob=/probe", "0x130 0 1"], 1)], 1);
  assert.ok(changed.some(({ status, base: i }) => status === "unmatched" && uncertain.functions.includes(i)));
});

test("reach uses only self costs and accounts for other objects and unattributed bytes", () => {
  const base = fixture();
  const serving = profile(["ob=/probe", "fn=same", "0x100 0 9", "cob=/lib.so", "cfn=external", "calls=2 0x500 0", "0x102 0 200",
    "0x103 0 3", "ob=/lib.so", "0x500 0 200", "ob=???", "0x600 0 1"], 213);
  const clock = profile(["ob=/probe", "0x110 0 7", "0x190 0 1"], 8);
  const kept = windowReach(base, [serving], 213);
  assert.deepEqual(kept, { functions: [0], mapped: 12, outside: 200, unknown: 1 });
  const turnover = windowReach(base, [serving, clock], 221);
  assert.deepEqual(turnover, { functions: [0, 1], mapped: 19, outside: 200, unknown: 2 });
  assert.throws(() => windowReach(base, [serving], 221), /does not account/);
  assert.throws(() => windowReach(base, [serving.replace("totals: 213", "totals: 1")], 213), /self costs/);
  assert.throws(() => windowReach(base, [serving.replace("0x100 0 9", "* 0 9")], 213), /self costs/);
  assert.equal(validatedReach(turnover, 221, base.code.length), turnover);
  assert.equal(validatedReach(turnover, 220, base.code.length), null);
  assert.equal(validatedReach({ ...turnover, functions: [1, 1] }, 221, base.code.length), null);
  assert.equal(validatedReach({ ...turnover, functions: [base.code.length] }, 221, base.code.length), null);
  assert.equal(validatedReach(null, 221, base.code.length), null);
});

test("the report binds each sighting and span to the corresponding probe and window", () => {
  const probes = [fixture(), fixture(true)];
  const result = mapCases(probes, false, (side, file) => {
    if (!["count-get.json", "count-unstaged.json"].includes(file)) return "";
    const isBase = side === "base";
    const counts = isBase ? [4, 6, 5] : [6, 7, 6];
    return JSON.stringify({
      kind: "instructions", case: file.slice(6, -5), depth: 1, requests: 1000, connection: "historical",
      probeSha256: file === "count-get.json" ? side : "wrong binary", counts, median: isBase ? 5 : 6, extentSha256: "index",
      windows: counts.map((n, at) => ({
        instructions: n * 1000, seconds: 1, others: 0, threads: 0,
        startupInstructions: 1000, startupReach: { functions: [isBase ? 0 : 1], mapped: 1000, outside: 0, unknown: 0 },
        reach: { functions: at === (isBase ? 0 : 2) ? [0, 1] : [isBase ? 0 : 1], mapped: n * 1000, outside: 0, unknown: 0 },
      })),
    });
  });
  const get = result.cases.find((row) => row.file === "count-get.json");
  assert.deepEqual([get?.status, get?.baseSpan, get?.movement, get?.changedExtents], ["different code ran", 2, 1, 1]);
  for (const [name, status] of [["unstaged", "missing reach"], ["page", "missing figure"]]) {
    assert.equal(result.cases.find((row) => row.file === `count-${name}.json`)?.status, status);
  }
  const reached = (name, side) => result.code.find((entry) => entry[side]?.names.includes(name))?.[side]?.reached;
  assert.deepEqual(reached("hot", "base"), [{ file: "count-get.json", window: 1 }]);
  assert.deepEqual(reached("hot", "head"), [{ file: "count-get.json", window: 3 }]);
  assert.deepEqual(reached("cold", "base"), []);
  assert.deepEqual(reached("cold", "head"), []);
});

test("an unnamed address is external only with the same file mapping at both boundaries", () => {
  const base = fixture();
  const samples = [profile(["ob=/probe", "0x100 0 1", "ob=???", "0x600 0 5", "0x800 0 7"], 13)];
  const before = "00000400-00000500 r-xp 0 fc:00 234 /probe\n00000600-00000700 r-xp 0 fc:00 235 /lib.so\n00000800-00000900 r-xp 0 fc:00 234 /other-probe-name\n";
  assert.deepEqual(windowReach(base, samples, 13, [before, before]), { functions: [0], mapped: 1, outside: 5, unknown: 7 });
  assert.deepEqual(windowReach(base, samples, 13, [before, before.replace("235", "236")]), { functions: [0], mapped: 1, outside: 0, unknown: 12 });
});

test("clear reach fails closed for changed data, startup, different identities, unattributed or unmatched code", () => {
  const classify = (mode) => {
    const probes = [fixture(), fixture(true)];
    if (mode === "data") probes[1].data = [{ name: ".rodata", digest: "new", normalized: "new" }];
    if (mode === "layout data") {
      probes[0].data = [{ name: ".data.rel.ro", digest: "a", normalized: "same" }];
      probes[1].data = [{ name: ".data.rel.ro", digest: "b", normalized: "same" }];
    }
    return mapCases(probes, false, (side, file) => {
      if (file !== "count-get.json") return "";
      const base = side === "base";
      const same = base ? 0 : 1, hot = base ? 1 : 0;
      const reach = (functions, unknown = 0) => ({ functions, mapped: 1000 - unknown, outside: 0, unknown });
      return JSON.stringify({ kind: "instructions", case: "get", depth: 1, requests: 1000, connection: "historical",
        probeSha256: side, extentSha256: mode === "table" && !base ? "wrong" : "index", counts: [1, 1, 1], median: 1,
        windows: Array.from({ length: 3 }, () => ({ instructions: 1000, seconds: 1, others: 0, threads: 0, startupInstructions: 1000,
          startupReach: reach(mode === "startup" ? [hot] : [same]),
          reach: reach(mode === "identities" && !base ? [probes[1].code.length - 1] : mode === "unmatched" ? [3] : [same], mode === "unknown" ? 1 : 0),
        })),
      });
    }).cases.find(row => row.file === "count-get.json");
  };
  assert.equal(classify("clear").status, "no different code observed in replay");
  assert.equal(classify("layout data").status, "no different code observed in replay");
  assert.deepEqual(classify("data").blockers, ["unattributable data difference"]);
  assert.deepEqual(classify("startup").blockers, ["different code ran before the window"]);
  assert.deepEqual(classify("identities").blockers, ["reached identities differ"]);
  assert.deepEqual(classify("unknown").blockers, ["unattributed instructions"]);
  assert.equal(classify("unmatched").unmatchedOnly, true);
  assert.deepEqual(classify("table").blockers, ["missing reach"]);
});

test("the collector refuses missing collection, moved commits and incorrect binary digests", t => {
  const dir = mkdtempSync(join(tmpdir(), "request-cost-reach-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const builds = join(dir, "builds"), joined = join(dir, "joined");
  const load = () => ({ sha256: "invalid" });
  for (const root of [builds, joined]) for (const side of ["base", "head"]) mkdirSync(join(root, side), { recursive: true });
  assert.match(pairFor(builds, joined, load).unavailable, /No verified collection/);
  writeFileSync(join(joined, "collection"), `pair ${"1".repeat(64)} ${"2".repeat(64)}\n`);
  assert.throws(() => pairFor(builds, joined, load), /commit/);
  for (const root of [builds, joined]) for (const side of ["base", "head"]) writeFileSync(join(root, side, "commit"), `${"a".repeat(40)}\n`);
  assert.throws(() => pairFor(builds, joined, load), /checksum/);
});

test("normalize only the recognized x86 displacement, preserving other bytes", () => {
  assert.deepEqual(relativeOperand(0x1000, Buffer.from("e8fb0f0000", "hex"), "call 2000"), { from: 1, width: 4, target: 0x2000 });
  assert.deepEqual(relativeOperand(0x1000, Buffer.from("488b05f90f0000", "hex"), "mov 0xff9(%rip),%rax # 2000"), { from: 3, width: 4, target: 0x2000 });
  assert.deepEqual(relativeOperand(0x1000, Buffer.from("ff15fa0f0000", "hex"), "call *0xffa(%rip) # 2000"), { from: 2, width: 4, target: 0x2000 });
  assert.equal(relativeOperand(0x1000, Buffer.from("488b05f90f0000", "hex"), "mov 0xff9(%rip),%rax # 2001"), null);
});

test("ELF comparison distinguishes layout from a changed table entry or constant", { skip: process.platform !== "linux" || process.arch !== "x64" || ["cc", "readelf", "objdump"].some(tool => spawnSync(tool, ["--version"]).status !== 0) }, t => {
  const dir = mkdtempSync(join(tmpdir(), "request-cost-elf-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const build = (variant, pad, target, constant, interior = 1, imported = 4) => {
    const src = join(dir, `${variant}.s`), bin = join(dir, variant);
    writeFileSync(src, `
.text
.globl hot, cold, entry, table, constant, use_plt
.type use_plt,@function
use_plt: jmp strlen@PLT
.size use_plt, .-use_plt
.type hot,@function
hot: mov $1,%eax; ret
.size hot, .-hot
.fill ${pad},1,0x90
.type cold,@function
cold: mov $2,%eax; ret
.size cold, .-cold
.type entry,@function
entry: call hot; mov constant(%rip),%eax; call *puts@GOTPCREL(%rip); ret
.size entry, .-entry
.section .rodata
.type constant,@object
constant: .long ${constant}
.size constant, .-constant
.section .data.rel.ro,"aw"
.type table,@object
table: .quad ${target}, cold+${interior}, puts+${imported}
.size table, .-table
.section .note.GNU-stack,"",@progbits
`);
    execFileSync("cc", ["-nostdlib", "-pie", "-Wl,-e,entry,-z,now", src, "-lc", "-o", bin]);
    return image(bin);
  };
  const base = build("base", 0, "cold", 7), shifted = build("shifted", 8, "cold", 7);
  const switched = build("switched", 0, "hot", 7), changedData = build("rodata", 0, "cold", 8);
  const compared = head => mapCases([base, head], false, () => "");
  assert.equal(base.data.filter(section => /^\.got(?:\.plt)?$/.test(section.name)).reduce((n, section) => n + section.resolved, 0), 2);
  assert.ok(compared(shifted).code.some(change => change.status === "layout only" && change.base?.names.includes("entry")));
  assert.ok(compared(shifted).data.every(section => section.status === "layout only"));
  const tableChange = head => compared(head).data.find(section => section.name === ".data.rel.ro" && section.status === "unattributable data difference");
  for (const changed of [switched, build("interior", 8, "cold", 7, 2), build("imported", 8, "cold", 7, 1, 8)]) {
    const change = tableChange(changed);
    assert.ok(change);
    assert.equal(change.base.unresolved, 0);
    assert.equal(change.head.unresolved, 0);
    assert.notEqual(change.base.symbols.find(s => s.name === "table").hash, change.head.symbols.find(s => s.name === "table").hash);
  }
  assert.ok(compared(changedData).data.some(section => section.status === "unattributable data difference" && section.name === ".rodata"));
});

test("attribute GNU startup code through its next boundary, not arbitrary unsized symbols", () => {
  const symbols = `
 [ 8] .text PROGBITS 00000100 000020 000040 00 AX 0 0 16
Symbol table '.symtab' contains 3 entries:
 1: 00000100 0 FUNC LOCAL DEFAULT 8 register_tm_clones
 2: 00000110 0 FUNC LOCAL DEFAULT 8 no_extent
 3: 00000120 8 FUNC LOCAL DEFAULT 8 main
`;
  const bytes = Buffer.alloc(0x60, 0xcc);
  const code = executableCode(symbols, bytes);
  assert.equal(code[0].size, 0x10);
  assert.equal(code[1].digest, null);
  const reach = windowReach({ binary: "/probe", code, ends: [0x110, 0x110, 0x128] }, [profile(["ob=/probe", "0x109 0 1", "0x112 0 1"], 2)], 2);
  assert.deepEqual(reach, { functions: [0], mapped: 1, outside: 0, unknown: 1 });
});

test("attribute an unnamed probe PC only via a stable executable mapping and ELF segment", () => {
  const base = fixture();
  const line = "  LOAD  0x000004 0x000100 0x000100 0x000040 0x000040 R E 0x1000";
  const segments = executableSegments(line, 0x80);
  assert.deepEqual(segments, [{ offset: 4, address: 0x100, size: 0x40 }]);
  const map = "00000400-00000500 r-xp 0 fc:00 234 /probe\n";
  const samples = [profile(["ob=/probe", "0x100 0 1", "ob=???", "0x414 0 5", "0x480 0 7"], 13)];
  assert.deepEqual(windowReach({ ...base, segments }, samples, 13, [map, map]), { functions: [0, 1], mapped: 6, outside: 0, unknown: 7 });
  assert.deepEqual(windowReach({ ...base, segments }, samples, 13, [map, map.replace("234", "235")]), { functions: [0], mapped: 1, outside: 0, unknown: 12 });
  assert.throws(() => executableSegments(line, 0x30), /invalid executable ELF load segment/);
});

test("normalized aliases do not disguise changed bytes or collide ambiguously", () => {
  const entry = (name, aliases, digest) => ({ kind: "function", names: [name], identities: aliases, start: 0x100, size: 4, digest });
  const base = entry("old.llvm.1", ["work"], "equal");
  const head = entry("new.llvm.2", ["work"], "equal");
  assert.deepEqual(differences([base], [head]), []);
  assert.deepEqual(differences([base], [{ ...head, digest: "changed" }]), [{ status: "changed", base: 0, head: 0 }]);
  assert.deepEqual(differences([base], [head, entry("ambiguous", ["work", "other"], "equal")]).map(x => x.status), ["unmatched", "unmatched", "unmatched"]);
});

test("drop only the numeric LLVM decoration from a Rust v0 identity", () => {
  const stem = "_RNvCsjvQ92qYVd2b_5hello4main";
  const other = "_RNvCs1234_5hello4main";
  assert.equal(symbolIdentity(`${stem}.llvm.1`), stem);
  assert.equal(symbolIdentity(`${stem}.llvm.2`), stem);
  assert.equal(symbolIdentity(`${other}.llvm.2`), other);
  for (const suffix of [".cold", ".part.2", ".llvm.1.part.2", ".invented.1"]) {
    assert.equal(symbolIdentity(stem + suffix), stem + suffix);
  }
  assert.equal(symbolIdentity("_ZN4demo4work17h0123456789abcdefE.llvm.1"), "_ZN4demo4work17h0123456789abcdefE.llvm.1");
});
