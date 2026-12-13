// node --test bench/request-cost/allocations.test.mjs
import assert from "node:assert/strict";
import test from "node:test";
import { allocatorCalls, instructions, requestedPerRequest, requestedSnapshot } from "./allocations.mjs";

test("byte snapshots require both native size counters, safe integers and a clean hook", () => {
  const snapshot = (...words) => requestedSnapshot(Buffer.from(new BigUint64Array(words.map(BigInt)).buffer));
  assert.deepEqual(snapshot(7, 31, 56, 2, 9, 16, 0), [7, 31, 56, 2, 9, 16]);
  assert.equal(snapshot(7, 31, 56, 2, 9, 16, 1), null);
  assert.equal(snapshot(7, 2n ** 53n, 56, 2, 9, 16, 0), null);
  assert.equal(snapshot(7, 31, 2n ** 53n, 2, 9, 16, 0), null);
  assert.equal(snapshot(7, 31, 2, 9, 0), null);
  assert.equal(snapshot(7, 31), null);
});

test("impossible cumulative counters cannot cancel out across a byte window", () => {
  const final = [19840, 119040, 158720, 0, 0, 0];
  const row = { requests: 1000, allocations: 16000 };
  for (const warm of [[3840, 63040, 30720, 0, 0, 0], [3840, 0, 3839, 0, 0, 0], [3840, 0, 30720, 0, 0, 1],
    [3840, 0, 30720, 1, 17, 16]]) {
    const window = { ...row, requestedBytes: [warm, warm, final, final] };
    assert.equal(requestedPerRequest(window, false), "missing or invalid byte counters");
    assert.equal(requestedSnapshot(Buffer.from(BigUint64Array.from([...warm, 0], BigInt).buffer)), null);
  }
  const zero = [3840, 0, 30720, 0, 0, 0], end = [19840, 0, 158720, 0, 0, 0];
  assert.deepEqual(requestedPerRequest({ ...row, requestedBytes: [zero, zero, end, end] }, false), { requested: 0, usable: 128 });
});

test("requested and usable bytes use the same threads and two quiet dump boundaries", () => {
  const before = [41, 531, 808, 6, 79, 96], after = [61, 861, 1208, 16, 129, 176];
  const row = { requests: 10, allocations: 20, serving: { allocations: 20 }, others: { allocations: 10 },
    requestedBytes: [before, before, after, after] };
  assert.deepEqual(requestedPerRequest(row, false), { requested: 33, usable: 40 });
  assert.deepEqual(requestedPerRequest({ ...row, allocations: 30 }, true), { requested: 38, usable: 48 });
  for (const [last, why] of [
    [[61, 862, 1208, 16, 129, 176], "bytes not a whole multiple"],
    [[61, 861, 1209, 16, 129, 176], "bytes not a whole multiple"],
    [[60, 861, 1208, 16, 129, 176], "observer and profile call totals differ"],
    [[61, 530, 1208, 16, 129, 176], "counters went backwards"],
    [[61, 761, 798, 16, 129, 176], "counters went backwards"],
    [[61, 861, 798, 16, 129, 176], "missing or invalid byte counters"],
    [[61, 861, 1128, 16, 129, 176], "invalid usable size"],
  ]) assert.equal(requestedPerRequest({ ...row, requestedBytes: [before, before, last, last] }, false), why);
  for (const last of [[62, 870, 1208, 16, 129, 176], [61, 861, 1216, 16, 129, 176]]) {
    assert.equal(requestedPerRequest({ ...row, requestedBytes: [before, before, after, last] }, false), "counters moved during a dump");
  }
  for (const cuts of [undefined, [null, null, null, null], [before, before, after], [before, before, [], []]]) {
    assert.equal(requestedPerRequest({ ...row, requestedBytes: cuts }, false), "missing or invalid byte counters");
  }
  const zero = [61, 531, 968, 6, 79, 96];
  assert.deepEqual(requestedPerRequest({ ...row, requestedBytes: [before, before, zero, zero] }, false), { requested: 0, usable: 16 });
  const missing = [61, 531, 808, 6, 79, 96];
  assert.equal(requestedPerRequest({ ...row, requestedBytes: [before, before, missing, missing] }, false), "invalid usable size");
});

// The shape of a callgrind profile written with --compress-strings=no: a caller's object and
// function, then for each function it calls the callee's object, its name, and the calls.
const profile = `# callgrind format
version: 1
part: 2
thread: 1
events: Ir
summary: 18971934

ob=/work/target/release/probe
fl=/work/crates/corten/src/app.rs
fn=corten::app::serve
16 400
cob=/usr/lib/x86_64-linux-gnu/libjemalloc.so.2
cfi=???
cfn=malloc
calls=16000 0
16 1200000
cfn=free
calls=15000 0
17 900000
cfn=realloc
calls=1000 0
18 90000

fn=core::ptr::drop_in_place
cob=/usr/lib/x86_64-linux-gnu/libjemalloc.so.2
cfn=free
calls=1020 0
20 61200
cob=/work/target/release/probe
cfn=corten::app::answer
calls=1000 0
21 5000

ob=/usr/lib/x86_64-linux-gnu/libjemalloc.so.2
fl=???
fn=realloc
cfn=malloc
calls=7 0
0 700
cfn=free'2
calls=7 0
0 500

totals: 18971934
`;

test("a profile's instructions are its totals line, read whole", () => {
  assert.equal(instructions(profile), 18_971_934);
  assert.equal(instructions("events: Ir\nsummary: 7\n\ntotals: 221809112\n"), 221_809_112);
  assert.equal(instructions("totals: 0\n"), 0);
  assert.equal(instructions("events: Ir\r\n\r\ntotals: 9007199254740991\r\n"), Number.MAX_SAFE_INTEGER);
  assert.throws(() => instructions("events: Ir\nsummary: 7\nsubtotals: 9\n"), /without a totals line/);
});

test("instructions refuse counts from incomplete, duplicated or nonterminal totals", () => {
  for (const saved of [
    "totals: 21",
    "totals: 21\nfn=still writing\n",
    "totals: 21\npart: 2\ntotals: 99\n",
    "totals: x\ntotals: 99\n",
    "totals: 21 99\n",
  ]) assert.throws(() => instructions(saved), /one complete terminal totals line/);
});

test("instructions refuse a total that would be rounded", () => {
  assert.throws(() => instructions("totals: 9007199254740993\n"), /outside the safe integer range/);
});

test("calls into the allocator are counted by function, and jemalloc's calls to itself are not", () => {
  assert.deepEqual(allocatorCalls(profile), { allocations: 17000, frees: 16020, calls: { malloc: 16000, free: 16020, realloc: 1000 } });
});

test("a function callgrind names again for a call to itself counts under its own name", () => {
  const again = "ob=/work/probe\nfn=a\ncfn=malloc'2\ncalls=3 0\n1 1\ncfn=sdallocx\ncalls=2 0\n1 1\n";
  assert.deepEqual(allocatorCalls(again), { allocations: 3, frees: 2, calls: { malloc: 3, sdallocx: 2 } });
});

test("every allocating and freeing function counts as one", () => {
  const called = (/** @type {string[]} */ names) => "ob=/work/probe\nfn=a\n" + names.map((name, at) => `cfn=${name}\ncalls=${at + 1} 0\n1 1\n`).join("");
  const found = allocatorCalls(called(["malloc", "calloc", "realloc", "posix_memalign", "aligned_alloc", "memalign", "mallocx", "rallocx", "free", "sdallocx", "dallocx"]));
  assert.equal(found.allocations, 1 + 2 + 3 + 4 + 5 + 6 + 7 + 8);
  assert.equal(found.frees, 9 + 10 + 11);
});

test("a profile with no call into the allocator counts none", () => {
  assert.deepEqual(allocatorCalls("ob=/work/probe\nfn=a\ncfn=b\ncalls=4 0\n1 1\n"), { allocations: 0, frees: 0, calls: {} });
});

test("the allocator is jemalloc's library, not a program built under a directory of that name", () => {
  const built = "ob=/work/jemalloc-kit/target/release/probe\nfn=a\ncfn=malloc\ncalls=5 0\n1 1\n";
  assert.deepEqual(allocatorCalls(built), { allocations: 5, frees: 0, calls: { malloc: 5 } });
});

test("a calls line belongs to the function named just before it, and one without is refused", () => {
  assert.throws(() => allocatorCalls("ob=/work/probe\nfn=a\ncfn=malloc\ncalls=5 0\n1 1\ncalls=5 0\n1 1\n"), /without the function called/);
});
