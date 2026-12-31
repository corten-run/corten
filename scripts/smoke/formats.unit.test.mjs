// What a script can pass a format (crates/corten/js/format.js) that the server never writes, so no
// case in crates/corten/src/i18n/cases.tsv has it: scripts/checks/format.mjs checks those.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { formatter } from "../../crates/corten/js/format.js";

const specs = readFileSync(new URL("../../crates/corten/src/i18n/specs.tsv", import.meta.url), "utf8").split("\n").map((line) => line.split("\t"));
/** The format the server sends a page. @param {string} key @param {string} [locale] */
const spec = (key, locale = "en") => JSON.parse(/** @type {string[]} */ (specs.find(([tag, what]) => tag === locale && what === key))[2]);

const at = "2026-03-22T15:04:05.000Z";
/** Hours and minutes, and the offset. */
const clock = { z: "0", f: [["h", 23, 1], ["", ":"], ["mm"], ["", " "], ["Z"]], u: "UTC", g: ["+\u0001", "-\u0001", "+\u0001:\u0003", "-\u0001:\u0003"] };

test("an offset of 0 is UTC, whatever offset the format has", () => {
  const time = formatter({ ...clock, o: -18000 });
  assert.equal(time(at), "10:04 -5");
  assert.equal(time(at, { offset: 0 }), "15:04 UTC");
});

test("an offset's minutes have two digits", () => {
  assert.equal(formatter(clock)(at, { offset: 3900 }), "16:09 +1:05");
});

test("what is no date or number is written as it was given", () => {
  assert.equal(formatter(clock)("soon"), "soon");
  for (const key of ["number", "percent 0", "change 2"])
    for (const text of ["", "-", "many", "1,000"]) assert.equal(formatter(spec(key))(text), text, `${key} of ${JSON.stringify(text)}`);
  assert.equal(formatter(spec("number"))(NaN), "NaN");
});

test("a number's leading zeros are not written", () => {
  assert.equal(formatter(spec("number"))("0012"), "12");
  assert.equal(formatter(spec("number"))("000"), "0");
  assert.equal(formatter(spec("number"))("0001234.50"), "1,234.50");
  assert.equal(formatter(spec("number"))(".5"), "0.5");
});

test("a year has its last two digits, before year 0 too", () => {
  const year = formatter({ z: "0", f: [["yy"]] });
  assert.equal(year("2005-06-01T00:00:00Z"), "05");
  // The year -5: 95 as crates/corten/src/i18n/format.rs writes it (`rem_euclid`).
  assert.equal(year("-000005-06-01T00:00:00Z"), "95");
});

test("a plural message without a count takes its other form", () => {
  // In French 0 is "one", so no count is not taken for 0.
  const cards = formatter({ ...spec("number", "fr"), c: spec("plural", "fr").c, m: [null, ["one"], null, null, ["many"], ["other"]] });
  assert.equal(cards({}), "other");
  assert.equal(cards({ count: 0 }), "one");
});

test("an amount of -0 is negative, as the server's -0.00", () => {
  assert.equal(formatter(spec("money USD"))(-0), formatter(spec("money USD"))(-0.4));
  assert.equal(formatter(spec("money USD"))(-0), "-$0.00");
});
