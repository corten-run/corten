// @ts-check
// The `data-on` wire format: what `on:click={js::confirm(event, dialog)}` prints and the runtime
// reads. No DOM here, so `scripts/checks/wire.mjs` checks this parser against the strings the Rust side
// writes (`crates/corten/src/script/wire.json`). Bundled into dist/corten.js.

/**
 * One handler call of a `data-on` attribute: `click:cart_line.confirm($e,@dialog,"Lamp")`, and
 * the component it belongs to when a parent passed it to a child (`..(@form/save)/form`).
 * @typedef {{ type: string, module: string, name: string, args: Arg[], home: string | null }} Binding
 * @typedef {{ kind: "@" | "*" | "#" | "=" | "^", owner: string | null, name: string } | { kind: "$e" | "$t" | "$s" | "$c", owner: string | null } | { kind: "~", control: "i" | "s" | "t" | "*", name: string } | { kind: "v", value: unknown } | { kind: "{", fields: [string, Arg][] } | { kind: "%", parts: string[] } | { kind: "f", spec: import("./format.js").Spec }} Arg
 */

/**
 * Parses `type:module.name(arg,arg) type:module.name()`, each call followed by `/home` when it
 * is a parent's on a child's element. Arguments are refs (`@rows`, every one: `*rows`, every
 * one by its `data-key`: `#rows`, every one with its `data-ref-value`: `=rows`, the one around
 * the event's target: `^rows`, another component's: `@offer-list/rows`), the browser's values
 * (`$e` event, `$t` the element with the attribute, `$s` its signal, `$c` the component's root,
 * `$c/offer-list`), a form field by its name (`~i"weight"`: the one input, select (`s`) or
 * textarea (`t`) of that name in the handler's form, or every input of it, `~*"size"`), a group of arguments (`{rows:*row,all:@all}`), a message for the handler to
 * fill in (`%["","count"," selected"]`: text and argument names alternating), a format
 * (`%{"z":"0",..}`, format.js), or JSON. A module name may have dots (`ui.combo_box`).
 * @param {string} source
 * @returns {Binding[]}
 */
export function parseOn(source) {
  /** @type {Binding[]} */
  const list = [];
  const n = source.length;
  let i = 0;
  while (i < n) {
    if (source[i] === " ") {
      i += 1;
      continue;
    }
    // The type may hold a `:` (the runtime's `corten:error`) and the module dots, never the
    // other way: the type ends at the last `:` before the module's handler.
    const open = source.indexOf("(", i);
    const dot = source.lastIndexOf(".", open);
    const colon = source.lastIndexOf(":", dot);
    if (open < 0 || dot < i || colon < i) throw new Error(`corten: data-on="${source}" is not type:module.handler(..)`);
    /** @type {Arg[]} */
    const args = [];
    const close = split(source, open + 1, ")", (part) => args.push(parseArg(part)));
    let end = source.indexOf(" ", close);
    if (end < 0) end = n;
    const home = source[close + 1] === "/" ? source.slice(close + 2, end) : null;
    list.push({ type: source.slice(i, colon), module: source.slice(colon + 1, dot), name: source.slice(dot + 1, open), args, home });
    i = end;
  }
  return list;
}

/**
 * Calls `each` with every comma-separated part of `source` from `start` to the `end` character at
 * depth 0 (strings, arrays and objects nest), and returns where that character is.
 * @param {string} source @param {number} start @param {string} end @param {(part: string) => void} each
 */
function split(source, start, end, each) {
  let depth = 0;
  let j = start;
  for (; j < source.length; j += 1) {
    const c = source[j];
    if (c === '"') {
      for (j += 1; j < source.length && source[j] !== '"'; j += 1) if (source[j] === "\\") j += 1;
    } else if (c === "[" || c === "{") depth += 1;
    else if (depth > 0 && (c === "]" || c === "}")) depth -= 1;
    else if (depth === 0 && (c === "," || c === end)) {
      if (j > start) each(source.slice(start, j));
      start = j + 1;
      if (c === end) break;
    }
  }
  return j;
}

/** @param {string} text @returns {Arg} */
function parseArg(text) {
  const c = text[0];
  if (c === "@" || c === "*" || c === "#" || c === "=" || c === "^") {
    const slash = text.indexOf("/");
    return slash < 0 ? { kind: c, owner: null, name: text.slice(1) } : { kind: c, owner: text.slice(1, slash), name: text.slice(slash + 1) };
  }
  if (c === "~") return { kind: c, control: /** @type {"i" | "s" | "t" | "*"} */ (text[1]), name: JSON.parse(text.slice(2)) };
  if (c === "$") {
    const kind = /** @type {"$e" | "$t" | "$s" | "$c"} */ (text.slice(0, 2));
    return { kind, owner: text[2] === "/" ? text.slice(3) : null };
  }
  // A group's keys are bare names; a JSON object's are quoted.
  if (c === "{" && text[1] !== '"' && text[1] !== "}") {
    /** @type {[string, Arg][]} */
    const fields = [];
    split(text, 1, "}", (part) => {
      const colon = part.indexOf(":");
      fields.push([part.slice(0, colon), parseArg(part.slice(colon + 1))]);
    });
    return { kind: "{", fields };
  }
  if (c === "%") return text[1] === "[" ? { kind: "%", parts: JSON.parse(text.slice(1)) } : { kind: "f", spec: JSON.parse(text.slice(1)) };
  return { kind: "v", value: JSON.parse(text) };
}
