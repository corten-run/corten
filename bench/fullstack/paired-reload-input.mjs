// The smallest common edit on the two real home pages. The untimed first edit
// makes both headings literals before any timed save, without changing the titles.
export const heading = "Popular items";
export const fixturePath = "examples/card-market/fixtures/smoke.json";
export const pair = Object.freeze([
  Object.freeze({
    app: "corten", path: "examples/card-market/src/app.rs",
    anchor: "<h1>{t.home_title()}</h1>", literal: '"',
  }),
  Object.freeze({
    app: "nextjs", path: "bench/fullstack/apps/nextjs/app/page.tsx",
    anchor: `<h1>${heading}</h1>`, literal: "",
  }),
]);

/** @param {typeof pair[number]} input @param {Buffer} original */
export function headingEdit(input, original) {
  const anchor = Buffer.from(input.anchor);
  const at = original.indexOf(anchor);
  if (at < 0 || original.indexOf(anchor, at + anchor.length) !== -1) {
    throw new Error(`${input.app} needs exactly one original home heading`);
  }
  const before = original.subarray(0, at);
  const after = original.subarray(at + anchor.length);
  return (/** @type {string} */ next) => {
    if (!/^[A-Za-z0-9 -]+$/.test(next)) throw new Error("The sample heading must be plain ASCII text");
    const literal = input.literal;
    return Buffer.concat([before, Buffer.from(`<h1>${literal}${next}${literal}</h1>`), after]);
  };
}

/** @param {number} round One-based index. Reverse the starting app in the next round. */
export function pairOrder(round) {
  return round % 2 === 1 ? pair : [...pair].reverse();
}
