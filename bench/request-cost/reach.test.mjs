import assert from "node:assert/strict";
import { test } from "node:test";
import { differences, executableCode, windowReach } from "./reach.mjs";
import { mapCases, validatedReach } from "./reach-report.mjs";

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
  return { binary: "/probe", sha256: head ? "head" : "base", code, ends };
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
      probeSha256: file === "count-get.json" ? side : "wrong binary", counts, median: isBase ? 5 : 6,
      windows: counts.map((n, at) => ({
        instructions: n * 1000, seconds: 1, others: 0, threads: 0,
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
  assert.deepEqual(reached("hot", "base"), [{ file: "count-get.json", sequence: [1] }]);
  assert.deepEqual(reached("hot", "head"), [{ file: "count-get.json", sequence: [3] }]);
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
