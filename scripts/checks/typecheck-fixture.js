// @ts-check
// Not served or run: `npm run check` type-checks it to prove the script seams are strict.
// Every @ts-expect-error line must be an error, or tsc fails ("Unused '@ts-expect-error'").
// Handler parameters need nothing here: the Rust markup's calls are checked against each
// handler's JSDoc when the crate compiles. What crosses into scripts as JSON or as an event is
// declared from the Rust types in examples/*/types/app.d.ts.
import { keep, patch, subscribe } from "corten";
import { shortcut } from "corten/keys";
import { read, ReadError } from "corten/read";
import { field } from "../../crates/corten/js/field.js";
import { InventoryRow, ListingLine, PickedRow, rows, view } from "corten/views";
import { call as callTool, shown } from "corten/host";
// @ts-expect-error noUncheckedSideEffectImports: an import run only for its effects names a module that exists.
import "./no-such-module.js";
// @ts-expect-error The unreleased prototype name is not a second public API.
import { show } from "corten/views";
// @ts-expect-error The runtime takes a module's exports from the line Corten appends; it exports no hook for it.
import { register } from "corten";

/** @typedef {import("../../examples/watchlist/types/app").Stock} Stock Generated from the Rust struct. */
/** @typedef {import("../../examples/seller-desk/types/app").Level} Level Generated from the Rust struct. */
/** @import { FeedUrl } from "corten" */

/** @import { as, AsReference } from "../../crates/corten/src/type_tests/types/contextual-name" */

/** @param {as} named @param {AsReference} union */
export function contextualSchemaName(named, union) {
  // @ts-expect-error An interface named `as` still has the field type generated from Rust.
  named.amount.trim();
  return named.amount.toFixed() + (typeof union === "number" ? union.toFixed() : union.amount.toFixed());
}

/** @param {import("corten").TrustedHTML} html @param {import("corten").TrustedPolicy} policy @param {AbortSignal} signal */
export async function patchHTML(html, policy, signal) {
  await patch(html);
  await patch(html, signal);
  await patch(policy.createHTML("<p id=\"status\">Updated</p>"));
  // @ts-expect-error Pages require TrustedHTML: a script's string is refused by the browser.
  await patch("<p id=\"status\">Updated</p>");
}

/** @param {AbortSignal} signal @param {FeedUrl<Stock>} stocks */
export function connect(signal, stocks) {
  const s = keep(() => ({ ticks: 0 }));
  s.ticks += 1;
  // @ts-expect-error State has only what its init returns.
  s.tick;
  // @ts-expect-error keep() finds the component itself: it takes no element.
  keep(document.body, () => ({ ticks: 0 }));
  subscribe(stocks, { snapshot() {}, patch() {} }, { signal });
  // @ts-expect-error subscribe() returns nothing to stop it with; pass a signal.
  subscribe(stocks, { snapshot() {}, patch() {} })();
}

/** @param {KeyboardEvent} event @param {MouseEvent} click @param {HTMLElement} screen */
export function keys(event, click, screen) {
  const key = shortcut(event, screen);
  // @ts-expect-error The key is null when it belongs to something else: compare it, do not read it.
  key.length;
  // @ts-expect-error A shortcut is a key: a click is not one.
  shortcut(click);
  return key === "Control+s" || shortcut(event) === "p";
}

// A form field reaches its handler as the control its form draws, of the kind the compiler matched
// to the handler's parameter (`js::weigh(f.weight)`, for an `HTMLInputElement`, writes
// `~i"weight"`; the `compile_fail` doctests on `FieldName` hold the call). The field module gives
// each kind that parameter's type, and never the field's name.
/** @param {Element} el */
export function weigh(el) {
  /** @type {HTMLInputElement | null} */ const weight = field(el, { control: "i", name: "weight" });
  /** @type {HTMLInputElement[] | null} */ const sizes = field(el, { control: "*", name: "size" });
  // @ts-expect-error A select's field is given as its HTMLSelectElement, not as an input.
  /** @type {HTMLInputElement | null} */ const service = field(el, { control: "s", name: "service" });
  // @ts-expect-error A field is given as its control, not as its name.
  /** @type {string | null} */ const named = field(el, { control: "i", name: "weight" });
  // @ts-expect-error A field's kind is one of i, s, t and *: a checkbox is an input.
  field(el, { control: "c", name: "gift" });
  return [weight, sizes, service, named];
}

// The values a ref's elements give (`ref={row.with(cents)}`): the call is checked against the
// parameter's value type when the crate compiles, and the script reads each value from the map,
// as the number the markup gave, never by an attribute's name.
/** @param {HTMLTableSectionElement} body @param {Map<HTMLTableRowElement, number>} rows */
export function sortRows(body, rows) {
  body.append(...Array.from(rows).sort(([, a], [, b]) => a - b).map(([row]) => row));
  // @ts-expect-error A value is the number the markup gave, not text to convert.
  for (const [, cents] of rows) cents.trim();
}

// The handler's parameter names the feed's rows (the route's rows = Stock, checked when the crate
// compiles), and subscribe() takes them from it.
/** @param {FeedUrl<Stock>} stocks @param {FeedUrl<Level>} levels @param {string} url */
export function follow(stocks, levels, url) {
  subscribe(stocks, {
    snapshot: (rows, seq, epoch) => {
      rows.map((row) => row.name);
      // The generation is a string: a seq is only comparable within one.
      // @ts-expect-error
      epoch.toFixed();
      return seq.toFixed() + epoch.length;
    },
    patch: (changes) => {
      for (const change of changes) {
        // @ts-expect-error A removal carries no value; the row type flows into patches.
        change.value.name;
        if (change.op === "upsert") change.value.price_cents.toFixed();
      }
    },
  });
  subscribe(levels, {
    /** @param {Level[]} rows */
    snapshot: (rows) => rows.map((row) => row.qty),
    patch: () => {},
  });
  // @ts-expect-error A Level feed's rows are not Stock rows.
  subscribe(levels, {
    /** @param {Stock[]} rows */
    snapshot: (rows) => rows.map((row) => row.name),
    patch: () => {},
  });
  // @ts-expect-error A plain string names no rows: the URL comes from a FeedUrl<Row> parameter.
  subscribe(url, { snapshot() {}, patch() {} });
  // @ts-expect-error Nor does a written one.
  subscribe("/feed/stocks", { snapshot() {}, patch() {} });
}

// The handler's parameter names the screen's data (the route's data = Reading, checked with its
// get handler when the crate compiles), and read() takes it from it.
/** @typedef {import("../../examples/watchlist/types/app").Reading} Reading Generated from the Rust struct. */
/** @import { ScreenUrl } from "corten/read" */
/** @param {ScreenUrl<Reading>} reading @param {FeedUrl<Stock>} stocks @param {string} url @param {AbortSignal} signal */
export async function readScreen(reading, stocks, url, signal) {
  const data = await read(reading, { signal });
  data.rows.map((row) => row.trim());
  // @ts-expect-error The data is the route's type: a field it lacks does not compile.
  data.title;
  // @ts-expect-error Nor does a field read as another type.
  data.name.toFixed();
  // @ts-expect-error A plain string names no data: the URL comes from a ScreenUrl<Data> parameter.
  await read(url);
  // @ts-expect-error Nor does a written one.
  await read("/smoke/reading");
  // @ts-expect-error A feed's URL is not a screen's: it names rows, not a screen's data.
  await read(stocks);
  // @ts-expect-error read() takes its signal in an options object, as subscribe() does.
  await read(reading, signal);
  try {
    await read(reading);
  } catch (error) {
    // @ts-expect-error What a read rejects with is unknown until the script narrows it.
    error.status;
    if (error instanceof ReadError) {
      /** @type {boolean} */
      const redirected = error.redirected;
      // @ts-expect-error A ReadError's fields are what the answer was, read only.
      error.status = 200;
      return error.status === 404 || redirected;
    }
  }
  return false;
}

/** @import { Message } from "corten" */

/** @param {HTMLOutputElement} out @param {Message<"count">} label */
export function selected(out, label) {
  out.textContent = label({ count: 3 });
  // @ts-expect-error A message is filled in with the arguments its type names.
  out.textContent = label({ total: 3 });
  // @ts-expect-error Each of them.
  out.textContent = label({});
}

/** @import { CortenError, CortenNotice } from "corten" */

/** @param {CortenError} failed @param {CortenNotice} notice @param {HTMLOutputElement} out */
export function heard(failed, notice, out) {
  out.textContent = `${failed.detail.status} ${notice.detail.message}`;
  // @ts-expect-error The runtime's failure has a status, not a code.
  out.title = failed.detail.code;
  // @ts-expect-error A notice is text.
  out.value = notice.detail.message * 2;
}

/** @import { DeckAnswered } from "corten/events" */

// An event's field of a Rust enum (examples/deck-builder's SaveOutcome) is the enum's names, so a
// branch on a name it lacks, as a rename on the server would leave one, fails rather than never matching.
/** @param {DeckAnswered} answer */
export function answeredAs(answer) {
  // @ts-expect-error This comparison appears to be unintentional: "saved" is not a SaveOutcome.
  if (answer.outcome === "saved") return 0;
  return answer.outcome === "Saved" ? answer.version : 0;
}

/** @import { NumberFormat, MoneyFormat, DateFormat, PercentFormat } from "corten" */

/** @param {HTMLOutputElement} out @param {NumberFormat} count @param {MoneyFormat} price @param {DateFormat} when @param {PercentFormat} rate */
export function formatted(out, count, price, when, rate) {
  out.textContent = `${count(1234)} ${count("21.5")} ${price(123450)} ${when(Date.now())} ${when(new Date())} ${rate(0.029)} ${rate("0.029")}`;
  // @ts-expect-error A ratio, not a date.
  rate(new Date());
  // @ts-expect-error An amount is an integer of minor units, not its text.
  price("12.50");
  // @ts-expect-error A date's format takes a date, not an object.
  when({ at: 0 });
  // At another offset, in seconds east: the browser's at that instant.
  out.title = when(Date.now(), { offset: -new Date().getTimezoneOffset() * 60 });
  // @ts-expect-error An offset is seconds east, not a zone's name.
  when(Date.now(), { offset: "America/Chicago" });
  // @ts-expect-error Mapped directly, each date's index would be taken as its offset.
  [Date.now()].map(when);
}

/** A view without key={..}, as #[component(view)] declares one: `fill` and its holes, no `key`. */
class Cell {
  /** @param {Element} el */
  constructor(el) {
    this.el = el;
  }
  get ladder() {
    return Number(this.el.getAttribute("data-ladder"));
  }
  /** @param {Element} el @param {{ ladder: number }} data */
  static fill(el, data) {
    el.setAttribute("data-ladder", String(data.ladder));
  }
}

// A script reads, removes and reorders rows of a view without a key; only a key finds or makes one.
/** @param {import("corten/views").Holds<Cell, HTMLUListElement>} cells */
export function ladders(cells) {
  const list = rows(cells, Cell);
  list.swap(0, 1);
  list.at(-1)?.ladder.toFixed();
  // @ts-expect-error at() gives none past the end of the rows, as an array's at() does.
  list.at(0).ladder;
  // @ts-expect-error get() finds a row by its key: the view has none.
  list.get("a");
  // @ts-expect-error replace() keeps rows by their key: the view has none.
  list.replace([{ ladder: 1 }]);
  // @ts-expect-error A clone would keep what the view's markup shows outside its holes.
  list.push([{ ladder: 1 }]);
  return [...list].map((cell) => cell.ladder);
}

// A #[local] property (PickedRow's `selected`, crates/corten/src/types.rs) lives on the row's
// element: a script reads and writes it on a row, and a row's data refuses it.
/** @param {import("corten/views").Holds<PickedRow, HTMLUListElement>} list @param {import("corten/views").Holds<PickedRow, HTMLTemplateElement>} template */
export function picked(list, template) {
  const picks = rows(list, PickedRow, template);
  picks.replace([{ id: 1, label: "a" }]);
  const first = picks.get("1");
  if (first) first.selected = !first.selected;
  // @ts-expect-error A #[local] property is not in a row's data: fill leaves it alone.
  picks.push([{ id: 2, label: "b", selected: true }]);
  // @ts-expect-error Nor in fill's.
  PickedRow.fill(list, { id: 3, label: "c", selected: false });
  // Nor in data built apart from the call (a model array, a .map() result), whose field would
  // otherwise be dropped without a word.
  const models = [{ id: 4, label: "d", selected: true }];
  // @ts-expect-error A model array that carries it does not pass.
  picks.replace(models);
  // @ts-expect-error Nor a .map() result.
  picks.push(models.map(({ id, label, selected }) => ({ id, label, selected })));
}

// A row is its component's: its holes and their types, the element that holds it and the template
// it is cloned from.
/**
 * @param {import("corten/views").Holds<ListingLine, HTMLTableSectionElement>} body
 * @param {import("corten/views").Holds<ListingLine, HTMLTemplateElement>} template
 * @param {import("corten/views").Holds<PickedRow, HTMLUListElement>} picks @param {HTMLTableSectionElement} plain
 */
export function listed(body, template, picks, plain) {
  const lines = rows(body, ListingLine, template);
  const line = lines.get("1");
  if (line) {
    line.price = "$2.00";
    // @ts-expect-error A view has its component's holes: this is a typo of price.
    line.prise = "$2.00";
    // @ts-expect-error A hole keeps its Rust type: price is text.
    line.price = 2;
  }
  lines.push([{ id: "1", seller: "Ada", condition: "NM", price: "$2.00" }]);
  // @ts-expect-error A new row's data has every hole: condition is missing.
  lines.push([{ id: "1", seller: "Ada", price: "$2.00" }]);
  // @ts-expect-error And nothing but its holes, so not a ref.
  lines.push([{ id: "1", seller: "Ada", condition: "NM", price: "$2.00", remove: null }]);
  // @ts-expect-error Another view's data does not have these holes.
  lines.push([{ id: "1", label: "a" }]);
  // @ts-expect-error The element holds listings, not picked rows.
  rows(body, PickedRow);
  // @ts-expect-error An element typed only as an element does not say which view its rows are.
  rows(plain, ListingLine);
  // @ts-expect-error The template's row is a listing, not a picked row.
  rows(picks, PickedRow, template);
}

// InventoryRow's key is also shown outside its holes, so only the server makes its rows.
/** @param {import("corten/views").Holds<InventoryRow, HTMLTableSectionElement>} body */
export function inventory(body) {
  const stock = rows(body, InventoryRow);
  stock.get("a")?.el.remove();
  const data = { name: "Lamp", set: "One", condition: "NM", qty: 1, sold_out: false };
  InventoryRow.fill(body, data);
  // @ts-expect-error A script cannot make such a row.
  stock.push([data]);
  // @ts-expect-error Nor replace the rows.
  stock.replace([data]);
}

/** @param {Element} host @param {import("corten/views").Holds<Cell, HTMLTemplateElement>} template @param {HTMLTemplateElement} plain */
export function branch(host, template, plain) {
  view(host, Cell, template).ladder.toFixed();
  // @ts-expect-error The template is checked against the generated view it holds.
  view(host, Cell, plain);
  class Other {
    /** @param {Element} el */
    constructor(el) { this.el = el; }
    get label() { return this.el.textContent; }
  }
  // @ts-expect-error A template holding a different view is not a Cell template.
  view(host, Other, template);
}

// The checks beyond strict (docs/guide/scripts.md, What the compiler checks).
/** @param {string[]} names @param {Record<string, number>} counts @param {"a" | "b"} kind */
export function beyondStrict(names, counts, kind) {
  const [first] = names;
  // @ts-expect-error noUncheckedIndexedAccess: an array may not reach the index read.
  names[0].length;
  // @ts-expect-error noUncheckedIndexedAccess: a record may not have the key read.
  counts.sold.toFixed();
  let n = (first?.length ?? 0) + (counts.sold ?? 0);
  switch (kind) {
    // @ts-expect-error noFallthroughCasesInSwitch: a case that runs into the next one is a mistake.
    case "a":
      n += 1;
    case "b":
      n += 2;
  }
  return n;
  // @ts-expect-error allowUnreachableCode: code after a return never runs.
  n += 3;
}

// corten/host types a tool's name, arguments and output from the server's own types: the `Tools`
// interface corten::types writes (Types::tools, examples/card-market/types/app.d.ts).
export async function hostTools() {
  // @ts-expect-error The server has no tool of that name.
  await callTool("items.gone", { id: "item_9" });
  // @ts-expect-error The tool's input reads its id as a string.
  await callTool("items.get", { id: 9 });
  // @ts-expect-error The tool's input requires each field it reads.
  await callTool("alerts.create", { id: "item_9", email: "a@b.c" });
  const set = await callTool("alerts.create", { id: "item_9", email: "a@b.c", target_price: "4.50" });
  // @ts-expect-error The tool's output has no such field.
  set.sent;
  shown("items.get", {
    // @ts-expect-error The result is the tool's output, an item, which has no such field.
    result: (item) => item.name.trim(),
    // @ts-expect-error A failed call is told the error's text, not the tool's output.
    failed: (/** @type {{ title: string }} */ item) => item.title,
  });
  // @ts-expect-error A view is shown for a tool of the server's.
  shown("items.gone", {});
}
