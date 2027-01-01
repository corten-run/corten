import { test } from "node:test";
import assert from "node:assert/strict";
import { premises, problems } from "./choices.mjs";

const head = "# Design\n\n## Choices\n\n1. measured: a number.\n2. platform: a browser.\n3. value: a value.\n\n";
const tail = "\n## Rules\n\n1. **Not a Choice.** No trailer.\n";
const later = "Revisit when: a browser ships the feature this choice works around.";
const checked = "Last checked: 2026-11-06, probed in Chromium 156; 2026-10-21, one run at `e8bc9236`.";
const choice = (/** @type {string} */ stands, revisit = later, last = checked) =>
  `Why.\nMore of why.\n\nStands on: ${stands}\n\n${revisit}\n\n${last}\n`;
const today = "2026-11-06";
const path = "docs/design/001-one.md";
const title = '<a id="choice-one"></a>**First.**';
const row = `1. ${title} [Choice 1](design/001-one.md)\n`;
const page = (/** @type {string} */ body) => `# ${title}\n\n[Back to the design index](../design.md#choices)\n\n${body}`;
const valid = page(choice("platform (an engine)."));
const found = (/** @type {string} */ body) =>
  problems(head + row + tail, new Map([[path, page(body)]]), today).problems.join("\n");

test("a Choice with all three paragraphs and listed kinds passes", () => {
  assert.equal(found(choice("measured, one run (a count; it held); platform (a\n   browser); value (Values 2).")), "");
});

test("the index repeats each file's number, title, link and anchors in order", () => {
  const second = row.replaceAll("one", "two").replaceAll("First", "Second").replaceAll("1", "2");
  const files = new Map([[path, valid], ["docs/design/002-two.md", valid.replace("choice-one", "choice-two").replace("First", "Second")]]);
  const check = (/** @type {string} */ rows) => problems(head + rows + tail, files, today);
  assert.deepEqual(check(row + second), { count: 2, problems: [] });
  assert.equal(check(second + row).problems.filter((p) => /in order/.test(p)).length, 2);
  assert.match(check(row).problems.join(), /not in the Choice index/);
  assert.match(check(row + "2. Plain.\n").problems.join(), /expected a numbered Choice/);
  assert.match(check(row.replace("**First", " **First")).problems.join(), /immediately before/);
  for (const bad of ["First", "Choice 1", "001-one"]) {
    assert.match(check(row.replace(bad, "wrong") + second).problems.join(), /do not match/);
  }
  assert.match(check(row.replace("001-one", "01-one") + second).problems.join(), /do not match/);
  assert.match(check(row.replace(".md)", ".md#choice-one)") + second).problems.join(), /redundant Choice fragment/);
  files.delete(path);
  assert.match(check(row + second).problems.join(), /missing/);
});

test("the backward link and secondary anchors must survive", () => {
  const extra = '<a id="detail"></a>';
  const check = (/** @type {string} */ text, index = row) =>
    problems(head + index + tail, new Map([[path, text]]), today).problems.join();
  assert.match(check(valid.replace("#choices", "#rules")), /link back/);
  assert.match(check(valid.replace("choice-one", "choice-two")), /do not match/);
  const detailed = valid.replace("Why.", extra + "Why.");
  assert.match(check(detailed), /do not match/);
  assert.equal(check(detailed, row.replace(" [", ` ${extra} [`)), "");
  assert.match(check(detailed.replace(extra, extra + extra)), /duplicate anchor/);
});

test("a Choice missing any of the three paragraphs, or with them out of order, fails", () => {
  assert.match(found("Why.\n"), /does not end with/);
  assert.match(found("Why.\n\n   Stands on: measured (a count).\n"), /does not end with/);
  const unchecked = `Why.\n\n   Stands on: measured (a count).\n\n   ${later}\n`;
  assert.match(found(unchecked), /does not end with/);
  const swapped = `Why.\n\n   ${later}\n\n   Stands on: measured (a count).\n\n   ${checked}\n`;
  assert.match(found(swapped), /does not end with/);
  const early = `Why.\n\n   Stands on: measured (a count).\n\n   ${checked}\n\n   ${later}\n`;
  assert.match(found(early), /does not end with/);
});

test("each Last checked entry starts with a real date no later than today and names a commit or versions", () => {
  const last = (/** @type {string} */ line) => found(choice("measured (a count).", later, line));
  assert.equal(last("Last checked: 2026-11-06, Firefox 157 and WebKit 27.2; 2026-11-04, hyper 1.12.0."), "");
  assert.equal(last("Last checked: 2026-11-05, round r15 (median of 10) on `ec10c8fb1f2d`."), "");
  assert.equal(last("Last checked: 2026-11-01, as the pilot reported (`chase-sets/chase-sets@162ed0c298`)."), "");
  assert.match(last("Last checked: 2026-11-01, at `chase-sets@162ed0c298`."), /no commit/);
  assert.match(last("Last checked: recently, at `e8bc9236`."), /does not start with a date/);
  assert.match(last("Last checked: 2026-02-30, at `e8bc9236`."), /does not exist/);
  assert.match(last("Last checked: 2026-11-07, at `e8bc9236`."), /after today/);
  assert.match(last("Last checked: 2026-11-06, read again."), /no commit/);
  assert.match(last("Last checked: 2026-11-06, median 57.5 to 53.8 us."), /no commit/);
  assert.equal(last("Last checked: 2026-11-06, OpenAPI 3.1.1."), "");
  assert.match(last("Last checked: 2026-11-06, at e8bc9236."), /no commit/);
  assert.match(last("Last checked: 2026-11-06, at `e8bc9236`; read again."), /does not start with a date/);
  assert.match(last("Last checked: 2026-11-06 (at `e8bc9236`; 2026-11-05, Chromium 156."), /unbalanced/);
  assert.match(last("Last checked: 2026-11-06, at `e8bc9236`;; 2026-11-05, Chromium 156."), /empty one/);
  assert.match(last("Last checked: ."), /no entry/);
});

test("a Stands on with no premise, or a Revisit when with no condition, fails", () => {
  assert.match(found(choice(".")), /names no premise/);
  assert.match(found(choice("measured (a count).", "Revisit when: no")), /names no condition/);
});

test("a kind the section does not list, or a premise that says nothing, fails", () => {
  assert.match(found(choice("hunch (it feels right).")), /kind "hunch"/);
  assert.match(found(choice("measured.")), /does not say what it is/);
  assert.match(found(choice("measured ( ).")), /does not say what it is/);
  assert.match(found(choice("measured x (y).")), /does not say what it is/);
});

test("unbalanced parentheses, an open code span or a missing semicolon cannot hide a premise", () => {
  assert.match(found(choice("measured (x) `; hunch (y).")), /unbalanced/);
  assert.match(found(choice("measured (x), hunch (y).")), /does not say what it is/);
  assert.match(found(choice("measured (x) and value (y); platform (z).")), /does not say what it is/);
  assert.match(found(choice("measured (x; hunch (y).")), /unbalanced/);
  assert.match(found(choice("measured x); hunch (y).")), /unbalanced/);
});

test("the values come last, and there may be more than one", () => {
  assert.match(found(choice("value (Values 1); measured (a count).")), /values come last/);
  assert.equal(found(choice("measured (x); value (Values 1); value (Values 2).")), "");
});

test("an empty premise, or a second pair of paragraphs, fails", () => {
  assert.match(found(choice("measured (x);; platform (y).")), /empty one/);
  const twice = `Why.\n\n   ${checked}\n\n   More.\n\n   Stands on: measured (x).\n\n   ${later}\n\n   ${checked}\n`;
  assert.match(found(twice), /more than one/);
  const pair = `Why.\n\n   Stands on: measured (x).\n\n   ${later}\n\n   More.\n\n   Stands on: measured (x).\n\n   ${later}\n\n   ${checked}\n`;
  assert.match(found(pair), /more than one/);
});

test("a premise's semicolons inside parentheses do not split it", () => {
  assert.deepEqual(premises("bet (a; b); measured (c)."), ["bet (a; b)", "measured (c)"]);
  assert.equal(premises("bet (a"), null);
  assert.deepEqual(premises("platform (`f(` is a call; ok)."), ["platform (`f(` is a call; ok)"]);
});
