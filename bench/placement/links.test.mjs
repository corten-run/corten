// The shuffled link order of the "-shuffled" fixed PR classes: link seeds, what the plan resolves,
// the layout check of a shuffled placement and what the report refuses (links.mjs, README.md,
// Link order).
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { spawnSync } from "node:child_process";
import { after, test } from "node:test";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";
import { compare, steps } from "./layout.mjs";
import { linkSeed, linkSeeds, seedsText, SHUFFLE_GLOB, shuffleArg } from "./links.mjs";
import { readMap, record } from "./map.mjs";
import { declaration, planOneProblem, PR_PLACEMENTS, problems, resolve } from "./plan.mjs";
import { report } from "./report.mjs";
import { sides } from "./schedule.mjs";

const here = dirname(fileURLToPath(import.meta.url));
const EXAMPLE = JSON.parse(readFileSync(join(here, "example", "plan.json"), "utf8"));
const tmp = mkdtempSync(join(tmpdir(), "placement-links-"));
after(() => rmSync(tmp, { recursive: true, force: true }));
const has = (why, word) => assert.ok(why.some((w) => w.includes(word)), `no "${word}" in: ${why.join(" | ") || "nothing"}`);
const fixed = (K) => {
  const p = structuredClone(EXAMPLE);
  p.R = 4;
  p.load = { threads: 2, connections: 64, seconds: 3 };
  p.host.cpuModel = null;
  delete p.pilot;
  Object.assign(p.workloads[0], { K, reads: ["margin"], recordsSpread: false });
  delete p.workloads[0].sizedFrom;
  return p;
};

test("a link seed is the workload seed's and the pad's, from 1 to 2^32 - 2, and LLD's argument takes no other", () => {
  assert.equal(linkSeed(2026121501, 336), linkSeed(2026121501, 336));
  // Pinned: a seed written in a plan links the same order under every later kit.
  assert.deepEqual([linkSeed(0, 16), linkSeed(2026121501, 336), linkSeed(2026121501, 352)], [1785565949, 2689425295, 4042347077]);
  assert.notEqual(linkSeed(1, 336), linkSeed(2, 336));
  for (let pad = 16; pad < 40960; pad += 16) { const s = linkSeed(7, pad); assert.ok(s >= 1 && s <= 0xfffffffe, `${pad}: ${s}`); }
  assert.equal(shuffleArg(linkSeed(7, 32)), `-Wl,--shuffle-sections=${SHUFFLE_GLOB}=${linkSeed(7, 32)}`);
  for (const bad of [0, -1, 0xffffffff, 1.5, "12a"]) assert.throws(() => shuffleArg(bad), /not a link seed/);
  assert.throws(() => linkSeed(1, 0), /no link seed/);
  assert.equal(seedsText([[16, 5], [32, 9]]).text, "16 5\n32 9\n");
});

test("the shuffled classes pin their own K and a seed a pad; the old class names keep theirs and link no shuffle", () => {
  for (const [kind, K] of Object.entries({ ordinary: 23, delay: 51, pipeline: 33, brotli: 80 })) {
    assert.equal(PR_PLACEMENTS[kind], K);
    const r = resolve(fixed(kind), "gated", "plain");
    assert.equal(r.linkOrder, undefined);
    assert.equal(r.linkSeeds, undefined);
    assert.ok(!declaration(r).join("\n").includes("link order"));
  }
  for (const [kind, K] of Object.entries({ "ordinary-shuffled": 53, "pipeline-shuffled": 62, "delay-shuffled": 82 })) {
    const p = fixed(kind);
    assert.deepEqual(problems(p), []);
    const r = resolve(p, "gated", "plain"), seeds = new Map(r.linkSeeds);
    assert.deepEqual([r.K, r.fixedK, r.margin, r.linkOrder, r.linkSeeds.length], [K, kind, 0.02, "shuffled", 2 * K]);
    for (const pad of [...r.P, ...r.Q]) assert.equal(seeds.get(pad), linkSeed(p.workloads[0].seed, pad));
    for (let i = 1; i <= K; i++) {
      // The change's two sides share their pad's seed; the A/A's two sides never share one.
      const [a, b] = sides(`change-plain`, i, r.P, r.Q).map((x) => Number(x.split("-p")[1]));
      assert.equal(seeds.get(a), seeds.get(b));
      const [c, d] = sides(`aa-plain`, i, r.P, r.Q).map((x) => Number(x.split("-p")[1]));
      assert.notEqual(seeds.get(c), seeds.get(d));
    }
    assert.match(declaration(r).join("\n"), new RegExp(`link order: shuffled; .*--shuffle-sections=\\.text\\.\\*=.*SHA-256 ${seedsText(r.linkSeeds).sha256}`));
    p.workloads[0].retry = true;
    assert.deepEqual([resolve(p, "gated", "plain").K, resolve(p, "gated", "plain").linkOrder], [Math.ceil(1.5 * K), "shuffled"]);
    const q = fixed(kind);
    q.R = 3;
    has(problems(q), "needs R = 4");
  }
  has(problems(fixed("brotli-shuffled")), "a fixed PR class");
});

// Made-up symbols: the unpadded binary's functions at 16-byte steps from .text at 0x1000, and a
// placement of them after a pad of 64 bytes in another order.
const names = Array.from({ length: 40 }, (_, i) => `f${i}`);
const unpadded = new Map(names.map((n, i) => [n, 0x1000 + 32 * i]));
const laid = (order, pad = 64, text = 0x1000) => new Map([["corten_layout_pad", text], ...order.map((n, i) => [n, text + pad + 32 * i])]);
const mixed = names.map((_, i) => names[(7 * i) % 40]);

// Each function its own input section of 32 bytes, aligned to 16 but f5's, aligned to 4.
const stepOf = steps([{ name: ".text", inputs: names.map((n, i) => ({ at: 0x1000 + 32 * i, size: 32, align: i === 5 ? 4 : 16 })) }, { name: ".init", inputs: [{ at: 0x1600, size: 0x17, align: 4 }] }, { name: ".data", inputs: [] }]);

test("a shuffled placement holds its side's functions after the pad, each at its step, in another order", () => {
  assert.deepEqual([stepOf(0x1000), stepOf(0x1000 + 32 * 5 + 31), stepOf(0x1600), stepOf(0x1000 + 32 * 40), stepOf(0xfff)], [16, 4, 4, null, null]);
  assert.throws(() => steps([{ name: ".data", inputs: [] }]), /no \.text/);
  const ok = compare(unpadded, laid(mixed), 0x1000, 64, false, 99, stepOf);
  assert.deepEqual([ok.ok, ok.shuffle, ok.step, ok.coarse, ok.functions], [true, 99, 40, 1, 40], ok.why.join("; "));
  assert.ok(2 * ok.neighboursKept <= ok.neighbours);
  // The unshuffled order passes the ordinary check and fails the shuffled one.
  assert.equal(compare(unpadded, laid(names), 0x1000, 64).ok, true);
  has(compare(unpadded, laid(names), 0x1000, 64, false, 99, stepOf).why, "not a shuffled order");
  // A section aligned to 4 may lie off a 16-byte step, but not off its own.
  const four = laid(mixed); four.set("f5", four.get("f5") + 4);
  assert.equal(compare(unpadded, four, 0x1000, 64, false, 99, stepOf).ok, true);
  four.set("f5", four.get("f5") + 2);
  has(compare(unpadded, four, 0x1000, 64, false, 99, stepOf).why, "1 of 40 functions not at their unpadded address modulo their step");
  // A function off its 16-byte step, one before the pad's end, one missing, the pad not first.
  const off = laid(mixed); off.set("f3", off.get("f3") + 8);
  has(compare(unpadded, off, 0x1000, 64, false, 99, stepOf).why, "not at their unpadded address modulo their step");
  const early = laid(mixed); early.set("f3", 0x1010);
  has(compare(unpadded, early, 0x1000, 64, false, 99, stepOf).why, "before the end of the pad");
  const gone = laid(mixed); gone.delete("f3");
  has(compare(unpadded, gone, 0x1000, 64, false, 99, stepOf).why, "functions only in the unpadded binary");
  const moved = laid(mixed); moved.set("corten_layout_pad", 0x2000);
  has(compare(unpadded, moved, 0x1000, 64, false, 99, stepOf).why, "the pad is not at the start of .text");
  const elsewhere = new Map([...unpadded, ["g", 0x9000]]), placed = laid(mixed); placed.set("g", 0x9040);
  has(compare(elsewhere, placed, 0x1000, 64, false, 99, stepOf).why, "1 functions in no input section");
  assert.throws(() => compare(unpadded, laid(mixed), 0x1000, 64, true, 99, stepOf), /no second pad/);
  assert.throws(() => compare(unpadded, laid(mixed), 0x1000, 64, false, 99), /unpadded map/);
});

// A complete made-up gated run of a shuffled class, as run.sh leaves its results (README.md, Tests).
const row = (at, size, align, rest) => `${at.toString(16)} ${at.toString(16)} ${size.toString(16)} ${align} ${rest}`;
const MAP = [row(0x1000, 0x400, 64, ".text"), row(0x1000, 0x40, 16, "        /usr/lib/Scrt1.o:(.text)"), row(0x1000, 0, 1, "                _start"),
  row(0x1040, 0x100, 16, "        /t/out/x.o:(.text.fill)"), row(0x1040, 0, 1, "                fill"), row(0x3000, 0x40, 8, ".data")].join("\n") + "\n";
const RUN = "0f8fad5b-d9cb-469f-a165-70867728950e";
let made = 0;
function results(touch = () => {}, plan = fixed("ordinary-shuffled")) {
  const dir = join(tmp, `run-${++made}`), work = join(dir, "work"), res = join(work, "results");
  mkdirSync(join(dir, "probe", "src"), { recursive: true });
  writeFileSync(join(dir, "probe", "src", "main.rs"), "fn main() {}\n");
  writeFileSync(join(dir, "plan.json"), JSON.stringify(plan, null, 1));
  const env = { ...process.env };
  delete env.DRYRUN;
  const ran = spawnSync(process.execPath, [join(here, "plan.mjs"), join(dir, "plan.json"), "gated", "plain", work], { encoding: "utf8", env });
  assert.equal(ran.status, 0, ran.stderr);
  const r = JSON.parse(readFileSync(join(work, "plan", "resolved.json"), "utf8")), seeds = new Map(r.linkSeeds);
  const put = (f, text) => { mkdirSync(dirname(join(res, f)), { recursive: true }); writeFileSync(join(res, f), text); };
  for (const f of ["plan.json", "resolved.json", "schedule.txt", "request.lua", "inputs.sha256", ...(r.linkOrder ? ["link-seeds.txt"] : []), "headers.txt", "mask.json"]) put(join("plan", f), readFileSync(join(work, "plan", f)));
  put(join("probe", "src", "main.rs"), "fn main() {}\n");
  put("run-id", `${RUN}\n`);
  put("schedule.txt", readFileSync(join(work, "plan", "schedule.txt")));
  put("host-id.txt", "model Made-up CPU\nmicrocode 0x1\nkernel 6.12.0\nos Debian GNU/Linux 13 (trixie)\n");
  const sha = (name) => Buffer.from(name.padEnd(32, ".")).toString("hex"), used = new Set();
  for (const c of r.comparisons) for (let i = 1; i <= r.P.length; i++) for (const b of sides(c, i, r.P, r.Q)) used.add(b);
  put("sha256.txt", [...r.sides, ...used].map((b) => `${b} ${sha(b)} 1000 bytes\n`).join(""));
  put(join("verify", "verdicts.txt"), [...used].map((b) => `${b} as ${b.replace(/-p\d+$/, "")}: answers: same; body 6077 bytes as received\n`).join(""));
  for (const side of r.sides) { put(join("maps", `${side}.map.gz`), gzipSync(MAP)); put(`record-${side}.json`, JSON.stringify(record(readMap(MAP))) + "\n"); }
  const pad = (b) => Number(b.replace(/^.*-p/, ""));
  for (const b of used) put(join("layout", `${b}.txt`), `functions in both: 2\nJSON ${JSON.stringify({ ok: true, pad: pad(b), second: false, ...(r.linkOrder && { shuffle: seeds.get(pad(b)) }) })}\n`);
  if (r.linkOrder) put("link-orders.txt", [...used].map((b) => `${b} ${seeds.get(pad(b))}\n`).join(""));
  const t = (n) => new Date(Date.UTC(2026, 11, 16, 12, 0, 0) + 1000 * n).toISOString().replace(/\.\d+Z$/, "Z");
  for (const s of r.schedule) {
    const [A, B] = sides(s.comparison, s.i, r.P, r.Q), p = join(s.comparison, `p${String(s.i).padStart(3, "0")}`), x = s.comparison === "aa-plain" ? ((s.i % 7) - 3) / 1000 : 0.005;
    put(join(p, "placement.txt"), [`comparison ${s.comparison} placement ${s.i} workload plain`, `A ${A} ${sha(A)}`, `B ${B} ${sha(B)}`, `run ${RUN}`, `plan ${r.plan}`, `seq ${s.seq}`, `started ${t(100 * s.seq)}`, `ended ${t(100 * s.seq + 90)}`].join("\n") + "\n");
    put(join(p, "answers", "verdict.txt"), "answers: same\n");
    const line = (pair, version, on) => `${pair},${version},100000,${Math.round(3e9 * (1 + on * x))},${Math.round(1e9 * (1 + on * x))},9000000000,2000000\n`;
    put(join(p, "counts-plain.csv"), "pair,version,requests,cycles_u,cycles_k,instructions_u,L1_icache_load_misses_u\n" + Array.from({ length: r.R }, (_, k) => (k % 2 ? line(k + 1, "head", 1) + line(k + 1, "base", 0) : line(k + 1, "base", 0) + line(k + 1, "head", 1))).join(""));
  }
  touch(res, put, r);
  return res;
}

test("the report reads a shuffled run's link order and refuses a placement without its pad's seed or shuffled check", () => {
  // Replayed as report.test.mjs replays its made-up runs (--legacy): these results carry no sealed-v2
  // start bodies, and the link order's checks are the same either way.
  const replay = (dir) => report(dir, { legacy: true });
  const ok = replay(results());
  assert.equal(ok.exit, 0, JSON.stringify(ok.json.refused));
  assert.deepEqual([ok.json.K, ok.json.gated.fixedK, ok.json.gated.reading, ok.json.linkOrder.order], [53, "ordinary-shuffled", "pass", "shuffled"]);
  assert.match(ok.md, /Link order: shuffled\. Each placement is its pad and a link order/);
  assert.match(ok.md, /every placement passed the shuffled order's check/);
  assert.doesNotMatch(ok.md, /every function moved by exactly its pad/);
  const refused = (touch, word) => has(replay(results(touch)).json.refused ?? [], word);
  refused((res, put, r) => { const b = `base-p${r.P[0]}`; put("link-orders.txt", readFileSync(join(res, "link-orders.txt"), "utf8").replace(new RegExp(`^${b} \\d+$`, "m"), `${b} 12345`)); }, "is not a placement with its pad's link seed");
  refused((res) => rmSync(join(res, "link-orders.txt")), "no link-orders.txt");
  refused((res, put, r) => { const b = `head-p${r.P[1]}`; put(join("layout", `${b}.txt`), `JSON ${JSON.stringify({ ok: true, pad: r.P[1], second: false })}\n`); }, "no passing layout check for a pad");
  refused((res, put, r) => { const j = JSON.parse(readFileSync(join(res, "plan", "resolved.json"), "utf8")); j.linkSeeds[0][1] += 1; put(join("plan", "resolved.json"), JSON.stringify(j)); }, "resolved.json's linkSeeds is not what plan.mjs gives");
});

test("a plan 2 reads a class with pads alone only where a side has code aligned beyond 16 bytes; a plan 1 keeps its class", () => {
  const v = (n, K) => { const p = fixed(K); p.plan = n; return p; };
  for (const n of [0, 3, "2"]) has(problems(v(n, "ordinary")), '"plan": 2 is missing');
  for (const kind of ["ordinary", "pipeline", "delay"]) {
    assert.deepEqual(problems(v(2, kind)), []);
    const r = resolve(v(2, kind), "gated", "plain");
    assert.deepEqual([r.padsAlone, r.linkOrder], [true, undefined]);
    assert.match(declaration(r).join("\n"), new RegExp(`link order: pads alone, .* ${kind}-shuffled reads such a workload`));
    assert.equal(resolve(v(1, kind), "gated", "plain").padsAlone, undefined);
    assert.equal(resolve(v(2, `${kind}-shuffled`), "gated", "plain").padsAlone, undefined);
  }
  // Brotli has no shuffled class, so a plan 2 reads it with pads alone, as a plan 1 does.
  assert.equal(resolve(v(2, "brotli"), "gated", "plain").padsAlone, undefined);
  // Neither side of the made-up run has code aligned beyond 16 bytes.
  const replay = (dir) => report(dir, { legacy: true });
  has(replay(results(undefined, v(2, "ordinary"))).json.refused ?? [], "reads ordinary with pads alone");
  has(replay(results((res, put) => {
    const j = JSON.parse(readFileSync(join(res, "plan", "resolved.json"), "utf8"));
    delete j.padsAlone;
    put(join("plan", "resolved.json"), JSON.stringify(j));
  }, v(2, "ordinary"))).json.refused ?? [], "resolved.json's padsAlone is not what plan.mjs gives");
  // A plan 1 still reads ordinary; --legacy prints the page main's legacy reader printed, so the
  // pads-alone line is report.test.mjs's to check on a sealed-v2 run.
  const old = replay(results(undefined, v(1, "ordinary")));
  assert.equal(old.exit, 0, JSON.stringify(old.json.refused));
  assert.doesNotMatch(old.md, /Link order/);
  assert.equal(old.json.linkOrder, undefined);
});
test("a plan 2 takes only a fixed class; a plan 1 with one is refused on a base whose kit has plan 2 or that git cannot read", () => {
  for (const K of [23, "pilot"]) { const p = fixed(K); p.plan = 2; has(problems(p), "a plan 2 takes a fixed PR class"); }
  assert.deepEqual(problems(EXAMPLE), []);
  // This checkout's own commit has plan 2 in its tree, whatever history or merge brought it.
  const head = spawnSync("git", ["-C", here, "rev-parse", "HEAD"], { encoding: "utf8" }).stdout.trim();
  assert.match(head, /^[0-9a-f]{40}$/, "the placement tests run in a git checkout");
  const late = fixed("ordinary");
  late.base = head;
  has([planOneProblem(late) ?? ""], 'a new plan is "plan": 2');
  assert.equal(planOneProblem({ ...late, plan: 2 }), null);
  // The example's base predates plan 2, so a fixed class declared on it as a plan 1 stands.
  assert.equal(planOneProblem(fixed("ordinary")), null);
  // A base git cannot read is refused rather than taken for an old one.
  has([planOneProblem({ ...late, base: "f".repeat(40) }) ?? ""], 'fetch the base, or declare "plan": 2');
  // A replay names only the fetch: its plan cannot change without breaking the recorded digest.
  const replayed = planOneProblem({ ...late, base: "f".repeat(40) }, { replay: true });
  has([replayed ?? ""], "fetch the plan's base commit");
  assert.doesNotMatch(replayed, /declare "plan"/);
  assert.doesNotMatch(planOneProblem(late, { replay: true }), /"plan": 2/);
  // A tree that lists the kit's plan.mjs whose file git cannot read (a partial clone that cannot
  // fetch it) is refused, not read as a base without plan 2; a base without the file stands.
  // The repository is kept from the user's and the system's git config (signing, hooks, object
  // format), and every git step must succeed.
  const repo = join(tmp, "partial"), noConfig = join(tmp, "empty.gitconfig");
  writeFileSync(noConfig, "");
  const env = { ...process.env, GIT_CONFIG_GLOBAL: noConfig, GIT_CONFIG_NOSYSTEM: "1" };
  const g = (...a) => {
    const r = spawnSync("git", ["-C", repo, "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", ...a], { encoding: "utf8", env });
    assert.equal(r.status, 0, `git ${a.join(" ")}: ${r.stderr}`);
    return r;
  };
  mkdirSync(join(repo, "bench", "placement"), { recursive: true });
  g("init", "-q", "--object-format=sha1");
  writeFileSync(join(repo, "README.md"), "no kit\n");
  g("add", "README.md");
  g("commit", "-q", "-m", "no kit");
  const old = g("rev-parse", "HEAD").stdout.trim();
  writeFileSync(join(repo, "bench", "placement", "plan.mjs"), "export const PLAN_VERSIONS = [1, 2];\n");
  g("add", "bench/placement/plan.mjs");
  g("commit", "-q", "-m", "kit");
  const kit = g("rev-parse", "HEAD").stdout.trim();
  has([planOneProblem({ ...late, base: kit }, { repo }) ?? ""], 'a new plan is "plan": 2');
  assert.equal(planOneProblem({ ...late, base: old }, { repo }), null);
  const blob = g("rev-parse", `${kit}:bench/placement/plan.mjs`).stdout.trim();
  const loose = join(repo, ".git", "objects", blob.slice(0, 2), blob.slice(2));
  assert.ok(existsSync(loose), "the kit's plan.mjs is a loose object to remove");
  rmSync(loose);
  has([planOneProblem({ ...late, base: kit }, { repo }) ?? ""], "cannot read its base");
  // The standing trend's plans are plan 1 of "pilot" or numbers, on a release that will hold plan 2.
  assert.equal(planOneProblem({ ...EXAMPLE, base: head }), null);
  assert.equal(planOneProblem({ ...EXAMPLE, base: "f".repeat(40) }), null);
  const dir = join(tmp, "late"), work = join(dir, "work");
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "plan.json"), JSON.stringify(late, null, 1));
  const ran = spawnSync(process.execPath, [join(here, "plan.mjs"), join(dir, "plan.json"), "gated", "plain", work], { encoding: "utf8" });
  assert.equal(ran.status, 1, ran.stdout);
  assert.match(ran.stderr, /a new plan is "plan": 2/);
  assert.ok(!existsSync(work), "plan.mjs wrote a work directory for a refused plan");
  // A replay refuses it too: results of the same plan with the base moved, as if run that way.
  const res = results((at, put) => {
    const bytes = JSON.stringify(late, null, 1), j = JSON.parse(readFileSync(join(at, "plan", "resolved.json"), "utf8"));
    put(join("plan", "plan.json"), bytes);
    put(join("plan", "resolved.json"), JSON.stringify({ ...j, plan: createHash("sha256").update(bytes).digest("hex") }));
  }, fixed("ordinary"));
  assert.deepEqual(report(res, { legacy: true }).json.refused, [`plan.json: ${planOneProblem(late, { replay: true })}`]);
});