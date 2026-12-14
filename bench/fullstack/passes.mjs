/**
 * The median of a phase's passes and their range, or null when none has the number. The median of
 * an even count (a pass with no files leaves one) is the lower middle one, a value a pass measured.
 * @param {(number | null | undefined)[]} values one per pass
 * @returns {{ median: number, min: number, max: number } | null}
 */
export function spread(values) {
  const ok = values.filter((v) => typeof v === "number" && Number.isFinite(v)).sort((a, b) => a - b);
  if (!ok.length) return null;
  return { median: ok[Math.floor((ok.length - 1) / 2)], min: ok[0], max: ok[ok.length - 1] };
}
