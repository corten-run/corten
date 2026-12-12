// stats.mjs: the statistic of a placement run and the words its readings are reported in
// (CONTRIBUTING.md, Pull requests, item 2: the placement plan's third and fourth points and the
// paragraph after the fifth). Nothing here reads a file.
//
// A comparison is K placements; a placement is R recorded pairs of turns, A and B. Per pair the
// change is B / A - 1 in a measure per request, and A / B - 1 with the labels swapped. A
// placement's statistic is the median of its R changes. Across the K placements the reading is
// the median of the K medians and its one-sided 95% upper bound, the j-th smallest of them, j the
// smallest rank with P(Binomial(K, 1/2) >= j) <= 5%; the lower bound is the (K + 1 - j)-th.

/** The no-regression margin a workload read across placements is held to: +1%, no floor. */
export const MARGIN = 0.01;
export const PR_MARGIN = 0.02;
export const marginLabel = (threshold) => `+${100 * threshold}%`;

export const median = (xs) => {
  const s = [...xs].sort((a, b) => a - b);
  const m = s.length >> 1;
  return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2;
};

/** The smallest rank j with P(Binomial(n, 1/2) >= j) <= alpha; n + 1 when no rank of n has it. */
export const upperRank = (n, alpha = 0.05) => {
  const pmf = [];
  let logc = 0;
  for (let i = 0; i <= n; i++) {
    if (i > 0) logc += Math.log(n - i + 1) - Math.log(i);
    pmf.push(Math.exp(logc - n * Math.LN2));
  }
  let tail = 0;
  for (let k = n; k >= 0; k--) {
    if (tail + pmf[k] > alpha) return k + 1;
    tail += pmf[k];
  }
  return 0;
};

export const pct = (x) => (x >= 0 ? "+" : "") + (100 * x).toFixed(2) + "%";

/** A rank as it is written: 1st, 42nd, 59th; "-" for none. */
export const ord = (n) => (n == null ? "-" : `${n}${n % 100 >= 11 && n % 100 <= 13 ? "th" : ["th", "st", "nd", "rd"][n % 10] ?? "th"}`);

export const sd = (xs) => {
  if (xs.length < 2) return NaN;
  const m = xs.reduce((s, x) => s + x, 0) / xs.length;
  return Math.sqrt(xs.reduce((s, x) => s + (x - m) ** 2, 0) / (xs.length - 1));
};

/** One placement's statistic in one measure: a and b are its R per-request values, pair by pair. */
export function placement(a, b) {
  const changes = a.map((x, i) => b[i] / x - 1), swapped = a.map((x, i) => x / b[i] - 1);
  return { a: median(a), b: median(b), median: median(changes), swapped: median(swapped), min: Math.min(...changes), max: Math.max(...changes) };
}

/** Four placements' worth of per-request costs, [A, B] per placement, in repetition order. */
export function block(costs) {
  const R = costs[0]?.[0].length;
  if (costs.length !== 4 || !R || costs.some(([a, b]) => a.length !== R || b.length !== R)) throw new Error("a block needs four placements with all their pairs");
  const means = [0, 1].map((side) => Array.from({ length: R }, (_, i) => costs.reduce((s, p) => s + p[side][i], 0) / 4));
  return placement(...means);
}

// Leave each placement out when predicting its median from its ordered phase cell. Compare
// squared errors to predicting from the other placements regardless of phase. A small cell
// cannot qualify: a predictor based on one placement would merely repeat its noise.
export function phaseEffect(placements) {
  const cells = Array.from({ length: 16 }, () => []);
  for (const { a, b, median } of placements) cells[a / 16 * 4 + b / 16].push(median);
  const counts = cells.map((xs) => xs.length);
  let explained = null;
  if (counts.every((n) => n >= 3) && placements.some((p) => p.median !== placements[0].median)) {
    const sum = placements.reduce((s, p) => s + p.median, 0);
    let baseline = 0, error = 0;
    for (const xs of cells) {
      const total = xs.reduce((s, x) => s + x, 0);
      for (const x of xs) {
        baseline += (x - (sum - x) / (placements.length - 1)) ** 2;
        error += (x - (total - x) / (xs.length - 1)) ** 2;
      }
    }
    if (baseline > 0) explained = 1 - error / baseline;
  }
  return { counts, explained, followsPhase: explained !== null && explained >= 0.5 };
}

/** Across observations: the K placement or block medians of one measure. No bound with fewer than 5. */
export function across(medians) {
  const K = medians.length, s = [...medians].sort((x, y) => x - y), j = upperRank(K);
  const has = K >= 5 && j >= 1 && j <= K;
  return {
    K,
    rank: has ? j : null,
    lowerRank: has ? K + 1 - j : null,
    median: K ? median(medians) : NaN,
    bound: has ? s[j - 1] : null,
    lower: has ? s[K - j] : null,
    min: K ? s[0] : NaN,
    max: K ? s[K - 1] : NaN,
    sd: sd(medians),
  };
}

/**
 * An A/A as the fourth point reads it: `recorded` and `swapped` are across() of its placement
 * medians as recorded and with its lists' labels swapped, or null where it has no bound.
 */
export function resolution(recorded, swapped, threshold = MARGIN) {
  if (!recorded || !swapped || recorded.bound == null || swapped.bound == null) return "no bound";
  return recorded.bound < threshold && swapped.bound < threshold ? "resolved" : "not resolved";
}

/** The margin's reading of a change on a workload, given its A/A's resolution. */
export function margin(change, aa, threshold = MARGIN) {
  if (!change || change.bound == null) return "no bound: does not pass";
  if (aa === "no bound") return "the A/A has no bound: does not pass";
  if (aa !== "resolved") return "not resolved: does not pass";
  return `${change.bound < threshold ? "meets" : "misses"} ${marginLabel(threshold)}`;
}

/**
 * The benefit side, for a workload whose plan declares a smallest worthwhile reduction (a
 * fraction, 0.01 for 1%): the change's upper bound at or below minus the reduction, and the
 * A/A's lower bound above minus the reduction in both readings, with the A/A resolved.
 */
export function win(change, recorded, swapped, reduction, threshold = MARGIN) {
  if (!change || change.bound == null) return "no bound: no win";
  const aa = resolution(recorded, swapped, threshold);
  if (aa !== "resolved") return `${aa === "no bound" ? "the A/A has no bound" : "not resolved"}: no win`;
  if (!(recorded.lower > -reduction && swapped.lower > -reduction)) return "the A/A's lower bound is not above minus the reduction: no win";
  return change.bound <= -reduction ? "reduction established" : "reduction not established";
}

function fixedThreshold(values, rank, operator, threshold) {
  // For a lower bound above a threshold, count from the high end instead.
  const need = operator === ">" ? values.length + 1 - rank : rank;
  const against = values.length + 1 - need;
  let yes = 0;
  for (const [i, v] of values.entries()) {
    if (operator === ">" ? v > threshold : operator === "<=" ? v <= threshold : v < threshold) yes++;
    const turn = i + 1;
    if (yes >= need || turn - yes >= against) return { rank, operator, threshold, turn, holds: yes >= need };
  }
}

/** Shadow the threshold decisions, using the complete paired medians in execution order. */
export function shadowCurtailment(placements, { rank, lowerRank, readsMargin, reduction, threshold = MARGIN }) {
  if (placements.some((p) => !p.every(Number.isFinite))) return null;
  const read = (side, rank, op, t) => fixedThreshold(placements.map((p) => p[side]), rank, op, t);
  const checks = {
    aaRecordedMargin: read(0, rank, "<", threshold),
    aaSwappedMargin: read(1, rank, "<", threshold),
  };
  if (readsMargin) checks.changeMargin = read(2, rank, "<", threshold);
  if (reduction != null) {
    checks.aaRecordedReduction = read(0, lowerRank, ">", -reduction);
    checks.aaSwappedReduction = read(1, lowerRank, ">", -reduction);
    checks.changeReduction = read(2, rank, "<=", -reduction);
  }

  const both = (a, b) => {
    const failures = [a, b].filter((x) => !x.holds);
    return failures.length ? { holds: false, turn: Math.min(...failures.map((x) => x.turn)) }
      : { holds: true, turn: Math.max(a.turn, b.turn) };
  };
  const aa = both(checks.aaRecordedMargin, checks.aaSwappedMargin);
  const outcomes = { resolution: aa.turn };
  // Preserve the verdict's reason as well as pass/miss: an unresolved A/A takes
  // precedence over a margin miss or a failure of either reduction condition.
  if (readsMargin) outcomes.margin = aa.holds ? Math.max(aa.turn, checks.changeMargin.turn) : aa.turn;
  if (reduction != null) {
    const lower = both(checks.aaRecordedReduction, checks.aaSwappedReduction);
    outcomes.reduction = aa.holds ? Math.max(aa.turn, lower.turn, lower.holds ? checks.changeReduction.turn : 0) : aa.turn;
  }
  const settledAt = Math.max(...Object.values(outcomes));
  for (const check of Object.values(checks)) check.verdictSettled = check.turn >= settledAt;
  return { settledAt, outcomes, checks };
}
