// The statistic and its bounds on hand-worked cases, and the sizing check against the figures the
// placement sizing kit recorded (docs/design.md#choice-placement-runs, "How many placements").
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { boundedScanNormal, boundedScanSmoothed, failRateNormal, failRateSmoothed, gauss, rng } from "./model.mjs";
import { DRAWS, eligibility, failing, LIMIT, SEED, sizeByRule } from "./pilot.mjs";
import { shuffled } from "./schedule.mjs";
import { readPilot } from "./size.mjs";
import { across, block, margin, MARGIN, median, ord, pct, phaseEffect, placement, resolution, shadowCurtailment, upperRank, win } from "./stats.mjs";
import { blobs } from "./tags.mjs";

const near = (got, want, what) => assert.ok(Math.abs(got - want) < 1e-12, `${what ?? ""} ${got} is not ${want}`);

test("the bound's rank is the smallest j with P(Binomial(K, 1/2) >= j) <= 5%", () => {
  // Item 2's own: the 20th of 30, the 59th of 100.
  assert.equal(upperRank(30), 20);
  assert.equal(upperRank(100), 59);
  // K = 5: P(>= 5) = 1/32 = 3.1%, P(>= 4) = 6/32: the 5th. K = 4: P(>= 4) = 1/16 = 6.25%: none.
  assert.equal(upperRank(5), 5);
  assert.equal(upperRank(4), 5);
  // K = 8: P(>= 7) = 9/256 = 3.5%, P(>= 6) = 37/256 = 14.5%: the 7th.
  assert.equal(upperRank(8), 7);
  // The exact tail, summed with whole numbers, for every K the pads allow.
  for (let K = 5; K <= 254; K++) {
    let c = 1n, tail = 0n, j = K + 1;
    const total = 1n << BigInt(K), terms = [];
    for (let i = 0; i <= K; i++) { terms.push(c); c = (c * BigInt(K - i)) / BigInt(i + 1); }
    for (let k = K; k >= 0; k--) { if ((tail + terms[k]) * 20n > total) break; tail += terms[k]; j = k; }
    assert.equal(upperRank(K), j, `K = ${K}`);
  }
});

test("a placement's statistic is the median of its pairs' changes, B / A - 1", () => {
  const p = placement([100, 100, 100, 200], [101, 99, 104, 206]);
  // Changes +1%, -1%, +4%, +3%: median +2%. Swapped: -0.990%, +1.010%, -3.846%, -2.913%.
  near(p.median, 0.02);
  near(p.swapped, (100 / 101 - 1 + (200 / 206 - 1)) / 2);
  near(p.min, -0.01);
  near(p.max, 0.04);
  assert.equal(median([3, 1, 2]), 2);
  assert.equal(median([4, 1, 2, 3]), 2.5);
});

test("a block averages each side's four costs by repetition before either ratio and then takes the medians", () => {
  const costs = [
    [[100, 200, 400], [200, 100, 800]],
    [[300, 300, 300], [300, 300, 300]],
    [[100, 100, 100], [100, 100, 100]],
    [[500, 400, 200], [500, 400, 200]],
  ];
  const b = block(costs);
  assert.deepEqual([b.a, b.b], [250, 275]);
  near(b.median, 0.1); near(b.swapped, 1000 / 1100 - 1);
  near(b.min, -0.1); near(b.max, 0.4);
  assert.throws(() => block(costs.slice(0, 3)), /four placements/);
  costs[3][1].pop();
  assert.throws(() => block(costs), /all their pairs/);
});

test("the phase diagnostic predicts held-out placements and rejects sparse or uninformative cells", () => {
  const phases = [0, 16, 32, 48];
  const sample = (delta) => phases.flatMap((a) => phases.flatMap((b) => [-0.001, 0, 0.001].map((e) => ({ a, b, median: delta(a, b, e) }))));
  const follows = phaseEffect(sample((a, b, e) => (b - a) / 800 + e));
  assert.equal(follows.followsPhase, true);
  assert.ok(follows.explained > 0.99);
  assert.deepEqual(follows.counts, Array(16).fill(3));
  assert.equal(phaseEffect(sample((a, b, e) => e)).followsPhase, false);
  assert.equal(phaseEffect(sample(() => 0.013)).explained, null);
  assert.equal(phaseEffect(sample((a, b, e) => (b - a) / 800 + e).slice(1)).explained, null);
});

test("across placements: the median of the medians, the j-th smallest and the (K + 1 - j)-th", () => {
  // Thirty medians, -15 to +14 in thousandths: the 20th smallest is +4, the 11th is -5.
  const thirty = Array.from({ length: 30 }, (_, i) => (i - 15) / 1000).reverse();
  const a = across(thirty);
  assert.deepEqual([a.K, a.rank, a.lowerRank], [30, 20, 11]);
  near(a.bound, 0.004);
  near(a.lower, -0.005);
  near(a.median, -0.0005);
  near(a.min, -0.015);
  near(a.max, 0.014);
  // Five: the bound is the largest and the lower bound the smallest.
  const five = across([0.002, -0.001, 0.012, 0.0, 0.003]);
  assert.deepEqual([five.rank, five.lowerRank, five.bound, five.lower, five.median], [5, 1, 0.012, -0.001, 0.002]);
  // Four placements have no rank, so no bound.
  const four = across([0.001, 0.002, 0.003, 0.004]);
  assert.deepEqual([four.rank, four.bound, four.lower], [null, null, null]);
  assert.equal(pct(0.012), "+1.20%");
  assert.equal(pct(-0.0005), "-0.05%");
  assert.deepEqual([1, 2, 3, 4, 11, 12, 13, 21, 42, 59, 101, 111].map(ord), ["1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st", "42nd", "59th", "101st", "111th"]);
});

test("an A/A resolves when both readings' bounds are under +1%; either at or above it does not", () => {
  const b = (bound, lower = -0.002) => ({ bound, lower });
  assert.equal(MARGIN, 0.01);
  assert.equal(resolution(b(0.004), b(0.006)), "resolved");
  assert.equal(resolution(b(0.004), b(0.01)), "not resolved");
  assert.equal(resolution(b(0.0100001), b(0.001)), "not resolved");
  assert.equal(resolution(b(null), b(0.001)), "no bound");
  assert.equal(resolution(null, b(0.001)), "no bound");
});

test("the margin: under +1% with a resolved A/A meets it; nothing else passes", () => {
  assert.equal(margin({ bound: 0.0099 }, "resolved"), "meets +1%");
  assert.equal(margin({ bound: 0.01 }, "resolved"), "misses +1%");
  assert.equal(margin({ bound: -0.05 }, "not resolved"), "not resolved: does not pass");
  assert.equal(margin({ bound: -0.05 }, "no bound"), "the A/A has no bound: does not pass");
  assert.equal(margin({ bound: null }, "resolved"), "no bound: does not pass");
});

test("the fixed PR margin is strict in the change and both A/A directions", () => {
  const b = (bound) => ({ bound, lower: -0.002 });
  assert.equal(resolution(b(0.0199), b(0.0199), 0.02), "resolved");
  assert.equal(resolution(b(0.02), b(0.0199), 0.02), "not resolved");
  assert.equal(resolution(b(0.0199), b(0.02), 0.02), "not resolved");
  assert.equal(resolution(b(0.0199), null, 0.02), "no bound");
  assert.equal(resolution(b(0.0199), b(null), 0.02), "no bound");
  assert.equal(margin(b(0.0199), "resolved", 0.02), "meets +2%");
  assert.equal(margin(b(0.02), "resolved", 0.02), "misses +2%");
  assert.equal(win(b(-0.02), b(0.0199), b(0.0199), 0.02, 0.02), "reduction established");
  assert.equal(win(b(-0.02), b(0.0199), b(0.02), 0.02, 0.02), "not resolved: no win");
});

test("a win needs the change's bound at or below minus the reduction and the A/A's lower bound above it in both readings", () => {
  const aa = (bound, lower) => ({ bound, lower });
  assert.equal(win({ bound: -0.02 }, aa(0.003, -0.004), aa(0.004, -0.003), 0.02), "reduction established");
  assert.equal(win({ bound: -0.019 }, aa(0.003, -0.004), aa(0.004, -0.003), 0.02), "reduction not established");
  assert.equal(win({ bound: -0.03 }, aa(0.003, -0.02), aa(0.004, -0.003), 0.02), "the A/A's lower bound is not above minus the reduction: no win");
  assert.equal(win({ bound: -0.03 }, aa(0.003, -0.004), aa(0.004, -0.021), 0.02), "the A/A's lower bound is not above minus the reduction: no win");
  assert.equal(win({ bound: -0.03 }, aa(0.012, -0.004), aa(0.004, -0.003), 0.02), "not resolved: no win");
  assert.equal(win({ bound: -0.03 }, aa(null, null), aa(0.004, -0.003), 0.02), "the A/A has no bound: no win");
  assert.equal(win({ bound: null }, aa(0.003, -0.004), aa(0.004, -0.003), 0.02), "no bound: no win");
});

test("shadow curtailment reproduces archived gates' stopping points and verdicts", () => {
  // Sign-only fixtures in paired execution order from these retained campaign reports:
  // - scope-lines-slice / json, be189f59-786c-4275-befa-4dcbd2289c52:
  //   [#3006 Keep each scope's compiled response lines in wire order](https://github.com/corten-run/corten/pull/3006).
  // - idle-answer-buffer / large, 8bb9b0c4-7d3c-44fd-8f49-35079f417706:
  //   [#3007 Share the initial answer buffer while connections are idle](https://github.com/corten-run/corten/pull/3007).
  // - choice78-get / get, f4eccd25-8088-4692-bdcf-b0472e744d46:
  //   [#2959 Serve every HTTP/1 connection with Corten's own connection and drop hyper as a runtime dependency](https://github.com/corten-run/corten/pull/2959),
  //   with the [deferred gate's placement evidence](https://github.com/corten-run/corten/issues/2846#issuecomment-7523893731).
  // All three reduction tests hold at every placement in the last gate; the representative
  // medians below preserve those signs too.
  for (const [K, rank, reduction, signs, turns, settledAt, wantMargin, wantWin] of [
    [35, 23, null, ["11101110010110111111101110011111111", "11111101111111101111111111110111100", "11111111111111110111111111111111111"],
      [31, 25, 24], 31, "meets +1%", null],
    [28, 19, null, ["0111001110001010111111001011", "1111111101110101011011111110", "1110111110100111111111110111"],
      [24, 24, 23], 24, "not resolved: does not pass", null],
    [42, 27, 0.03, ["111111111111111110111010101110011111110101", "101111000100010011111111111111101011111111", "1".repeat(42)],
      [33, 38, 27, 27, 27, 27], 38, "meets +1%", "reduction established"],
  ]) {
    assert.ok(signs.every((s) => s.length === K));
    const values = Array.from({ length: K }, (_, i) => signs.map((s, side) => s[i] === "1" ? side === 2 && reduction ? -0.08 : 0 : 0.02));
    const [a, b, c] = signs.map((_, side) => across(values.map((p) => p[side])));
    assert.equal(c.rank, rank);
    const shadow = shadowCurtailment(values, { rank, lowerRank: c.lowerRank, readsMargin: true, reduction });
    assert.equal(shadow.settledAt, settledAt);
    assert.deepEqual(Object.values(shadow.checks).map((x) => x.turn), turns);
    assert.deepEqual(Object.values(shadow.checks).map((x) => x.holds), reduction ? [true, true, true, true, true, true] : [K !== 28, true, true]);
    assert.equal(margin(c, resolution(a, b)), wantMargin);
    if (reduction) assert.equal(win(c, a, b, reduction), wantWin);
  }
});

test("shadow curtailment handles equality and preserves which condition blocked a win", () => {
  const settings = { rank: 7, lowerRank: 2, readsMargin: false, reduction: 0.005 };
  const r = settings.reduction;
  const winning = Array.from({ length: 8 }, () => [0, 0, -r]);
  const won = shadowCurtailment(winning, settings);
  assert.deepEqual(won.outcomes, { resolution: 7, reduction: 7 });
  assert.equal(won.checks.changeMargin, undefined);
  assert.equal(won.checks.changeReduction.holds, true, "a change at the reduction meets it");

  const lowerMiss = winning.map((p, i) => [i < 2 ? -r : p[0], p[1], i === 0 || i === 7 ? 0 : p[2]]);
  const miss = shadowCurtailment(lowerMiss, settings);
  assert.deepEqual(miss.outcomes, { resolution: 7, reduction: 7 });
  assert.deepEqual(miss.checks.aaRecordedReduction, { rank: 2, operator: ">", threshold: -r, turn: 2, holds: false, verdictSettled: false });
  assert.equal(miss.checks.changeReduction.turn, 8, "the change test is not needed once the lower bound fails");

  const unresolved = winning.map((p, i) => [i < 2 ? MARGIN : p[0], p[1], p[2]]);
  const blocked = shadowCurtailment(unresolved, settings);
  assert.deepEqual(blocked.outcomes, { resolution: 2, reduction: 2 });
  assert.deepEqual(blocked.checks.aaRecordedMargin, { rank: 7, operator: "<", threshold: MARGIN, turn: 2, holds: false, verdictSettled: true });
  assert.equal(blocked.checks.aaSwappedMargin.turn, 7);
  assert.equal(shadowCurtailment([[Infinity, 0, 0], ...winning.slice(1)], settings), null);
});

test("an unresolved swapped A/A fixes the shadow margin even if the last change can flip its check", () => {
  const settings = { rank: 7, lowerRank: 2, readsMargin: true, reduction: null };
  for (const last of [0, MARGIN]) {
    const values = Array.from({ length: 8 }, (_, i) => [0, i < 2 ? MARGIN : 0, i === 0 ? MARGIN : i === 7 ? last : 0]);
    const shadow = shadowCurtailment(values, settings);
    assert.deepEqual(shadow.outcomes, { resolution: 2, margin: 2 });
    assert.equal(shadow.settledAt, 2);
    assert.deepEqual(shadow.checks.aaSwappedMargin, { rank: 7, operator: "<", threshold: MARGIN, turn: 2, holds: false, verdictSettled: true });
    assert.equal(shadow.checks.aaRecordedMargin.holds, true);
    assert.deepEqual(shadow.checks.changeMargin, { rank: 7, operator: "<", threshold: MARGIN, turn: 8, holds: last === 0, verdictSettled: true });
  }
});

test("the last placement can flip either A/A lower-bound test or the change's reduction test", () => {
  const reduction = 0.005, settings = { rank: 7, lowerRank: 2, readsMargin: false, reduction };
  const names = ["aaRecordedReduction", "aaSwappedReduction", "changeReduction"];
  for (const [side, name] of names.entries()) {
    const aa = side < 2, passing = aa ? 0 : -reduction, failing = aa ? -reduction : 0;
    for (const holds of [false, true]) {
      const values = Array.from({ length: 8 }, (_, i) => {
        const p = [0, 0, -reduction];
        p[side] = i === 0 || (i === 7 && !holds) ? failing : passing;
        return p;
      });
      const shadow = shadowCurtailment(values, settings);
      assert.deepEqual(shadow.outcomes, { resolution: 7, reduction: 8 }, name);
      assert.equal(shadow.settledAt, 8, name);
      assert.deepEqual(shadow.checks[name], { rank: aa ? 2 : 7, operator: aa ? ">" : "<=", threshold: -reduction, turn: 8, holds, verdictSettled: true }, name);
      for (const other of names.filter((n) => n !== name)) {
        assert.deepEqual([shadow.checks[other].turn, shadow.checks[other].holds], [7, true], other);
      }
      const [a, b, c] = values[0].map((_, i) => across(values.map((p) => p[i])));
      assert.equal(win(c, a, b, reduction), holds ? "reduction established"
        : aa ? "the A/A's lower bound is not above minus the reduction: no win" : "reduction not established", name);
    }
  }
});

test("eligibility: complete, no drift over the run's order, zero inside the interval", () => {
  // Medians that rise through the run are not alike over time.
  const rising = Array.from({ length: 40 }, (_, i) => (i - 20) / 2000 + (i % 3) / 10000);
  const r = eligibility({ complete: true, medians: rising });
  assert.equal(r.spearmanOk, false);
  assert.equal(r.eligible, false);
  // The same values in steps of 17 places: no trend, but each is tied to the one before it.
  const stepped = eligibility({ complete: true, medians: rising.map((_, i) => rising[(i * 17) % 40]) });
  assert.deepEqual([stepped.lag1Ok, stepped.spearmanOk, stepped.eligible], [false, true, false]);
  // The same values in a shuffled order, centred on zero.
  const mixed = shuffled(40, rng(3)).map((i) => rising[i - 1]);
  const m = eligibility({ complete: true, medians: mixed });
  assert.deepEqual([m.lag1Ok, m.spearmanOk, m.zero.inside, m.eligible], [true, true, true, true]);
  assert.deepEqual(m.zero.ranks, [15, 26]);
  assert.equal(eligibility({ complete: false, medians: mixed }).eligible, false);
  // All of them above zero: zero is outside the interval.
  const off = eligibility({ complete: true, medians: mixed.map((x) => x + 0.02) });
  assert.deepEqual([off.zero.inside, off.eligible], [false, false]);
  // The normal model is kept unless a test rejects normality at 5%: forty normal draws keep
  // both models, and the same draws skewed keep the smoothed resample alone.
  const u = rng(5), bell = Array.from({ length: 40 }, () => 0.005 * gauss(u));
  assert.deepEqual(eligibility({ complete: true, medians: bell }).models, ["normal", "smoothed"]);
  assert.deepEqual(eligibility({ complete: true, medians: bell.map((x) => Math.exp(400 * x) / 100) }).models, ["smoothed"]);
});

test("reused placement draws preserve the two bounded model counts for every tested width", () => {
  const draws = 1000, seed = 7103, limit = 50;
  const pilot = Array.from({ length: 30 }, (_, i) => [(i - 14.5) / 1300, (i - 14.5) / -1500]);
  for (const [scan, reference] of [
    [boundedScanNormal(0.008, draws, seed, limit), (K) => failRateNormal(K, 0.008, draws, seed, limit)],
    [boundedScanSmoothed(pilot, draws, seed, limit), (K) => {
      const { bandwidth, ...reading } = failRateSmoothed(pilot, K, draws, seed, limit);
      return reading;
    }],
  ]) {
    const rates = [];
    for (const K of [5, 12, 50, 21, 254, 12]) {
      const actual = scan(K);
      assert.deepEqual(actual, reference(K));
      rates.push(actual.rate);
    }
    assert.ok(rates.includes((limit + 1) / draws));
    assert.ok(rates.some((rate) => rate <= limit / draws));
  }
});

test("a model can read the fixed PR margin without changing the default or bounded result", () => {
  const pairs = [[-0.02, 0.021], [-0.01, 0.011], [0, 0], [0.01, -0.009], [0.02, -0.019]];
  for (const measure of [
    (stop, threshold) => failRateNormal(8, 0.02, 1000, 1983, stop, threshold),
    (stop, threshold) => failRateSmoothed(pairs, 8, 1000, 1983, stop, threshold),
  ]) {
    assert.deepEqual(measure(), measure(undefined, 0.01));
    assert.ok(measure(undefined, 0.02).rate < measure().rate);
    assert.equal(measure(Infinity, 0.02).rate, measure(1000, 0.02).rate);
  }
  assert.deepEqual(boundedScanNormal(0.02, 1000, 1983, 1000, 0.02)(8), failRateNormal(8, 0.02, 1000, 1983, 1000, 0.02));
  const { bandwidth, ...bounded } = failRateSmoothed(pairs, 8, 1000, 1983, 1000, 0.02);
  assert.ok(bandwidth > 0);
  assert.deepEqual(boundedScanSmoothed(pairs, 1000, 1983, 1000, 0.02)(8), bounded);
});

test("a bounded scan that exhausts its cache still reads the rest at the original seed", () => {
  const draws = 17000, seed = 149, limit = 850;
  const scan = boundedScanNormal(0.002, draws, seed, limit);
  // 17,000 * 254 > 4 MiB; this small spread does not stop the failing-count scan early.
  assert.deepEqual(scan(254), failRateNormal(254, 0.002, draws, seed, limit));
  assert.deepEqual(scan(5), failRateNormal(5, 0.002, draws, seed, limit));
});

// The fourth run's A/A (tag evidence/placement-sizing-1999, results/aa-old, 100 placements of 8
// pairs), read by the sizing kit's own readPilot from the files as the tag keeps them.
test("the sizing check gives the counts the Choice quotes from the fourth run's A/A", () => {
  const files = blobs("evidence/placement-sizing-1999", "placement-sizing-1999/results/aa-old", (p) => /^p\d+\/(counts-old\.csv|placement\.txt)$/.test(p));
  assert.equal(files.size, 200);
  const dir = mkdtempSync(join(tmpdir(), "placement-sizing-"));
  let placements;
  try {
    for (const [p, b] of files) { mkdirSync(dirname(join(dir, p)), { recursive: true }); writeFileSync(join(dir, p), b); }
    placements = readPilot(dir, { legacy: true });
  } finally { rmSync(dir, { recursive: true, force: true }); }
  assert.equal(placements.length, 100);
  assert.ok(placements.every((p) => p.changes.length === 8));
  const pilot = placements.map((p) => [median(p.changes), median(p.swapped)]);
  // In run order (each placement.txt's seq), as eligibility reads them.
  const seq = (name) => Number(/^seq (\d+)$/m.exec(files.get(`${name}/placement.txt`).toString("utf8"))[1]);
  const inOrder = placements.map((p, i) => ({ seq: seq(p.name), median: pilot[i][0] })).sort((a, b) => a.seq - b.seq).map((x) => x.median);
  const e = eligibility({ complete: true, medians: inOrder });
  assert.equal(e.eligible, true);
  assert.equal((100 * e.sd).toFixed(2), "2.05");
  assert.deepEqual(e.zero.ranks, [42, 59]);
  // Normality is rejected, so the smoothed resample alone is kept.
  assert.deepEqual(e.models, ["smoothed"]);
  assert.deepEqual([DRAWS, SEED, LIMIT], [200000, 1983, 10000]);
  // "the normal model fails in 9,037 of 200,000 draws at 91 (the 54th of 91) and 10,823 at 92
  // (the 55th), and the smoothed resample in 9,996 at 69 and 12,134 at 70."
  assert.deepEqual(failing(pilot, ["normal"], 91), [{ model: "normal", failing: 9037, rank: 54 }]);
  assert.deepEqual(failing(pilot, ["normal"], 92), [{ model: "normal", failing: 10823, rank: 55 }]);
  // Admission stops a model when the count cannot pass, but keeps the exact count on a pass.
  for (const [model, k, count] of [["normal", 91, 9037], ["normal", 92, LIMIT + 1], ["smoothed", 69, 9996], ["smoothed", 70, LIMIT + 1]]) {
    const [bounded] = failing(pilot, [model], k, LIMIT);
    assert.deepEqual(bounded, { model, failing: count, rank: upperRank(k) });
  }
  // The rule over those two K's: 69 passes; a larger K, 70, does not.
  const s = sizeByRule(pilot, e.models, { from: 69, to: 70 });
  assert.equal(s.K, 69);
  assert.deepEqual(s.at, [{ model: "smoothed", failing: 9996, rank: 42 }]);
  const none = sizeByRule(pilot, e.models, { from: 70, to: 70 });
  assert.equal(none.K, null);
  assert.deepEqual(none.tried, [{ K: 70, counts: [{ model: "smoothed", failing: 12134, rank: 43 }] }]);
  // Use the admission path across enough draws to exceed its cache and still accept the
  // first passing width, with its exact historical failure count.
  const bounded = sizeByRule(pilot, e.models, { from: 68, to: 70, stopAfter: LIMIT });
  assert.equal(bounded.K, 69);
  assert.deepEqual(bounded.tried, [
    { K: 68, counts: [{ model: "smoothed", failing: LIMIT + 1, rank: upperRank(68) }] },
    { K: 69, counts: [{ model: "smoothed", failing: 9996, rank: 42 }] },
  ]);
  // Under each model kept: at 69 the smoothed resample passes and the normal model does not, so
  // were both kept 69 would not be a K. Each K tried is handed on as the scan goes.
  const seen = [], both = sizeByRule(pilot, ["normal", "smoothed"], { from: 69, to: 69, each: (t) => seen.push(t.K) });
  assert.deepEqual(both.tried[0].counts.map((c) => c.failing <= LIMIT), [false, true]);
  assert.equal(both.K, null);
  assert.deepEqual(seen, [69]);
});
