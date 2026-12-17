// Checks that Corten's code keeps out `unsafe` (docs/design.md#rule-no-unsafe): the workspace
// denies `unsafe_code` in its lints; every member its `members` globs name takes them
// (`[lints] workspace = true`); and every member under `crates/`, the shipped crates, has a root
// (`src/lib.rs`, `src/main.rs`, or the `[lib]` or `[[bin]]` path it gives), and each of its roots
// (those, `src/bin/*.rs`, `src/bin/*/main.rs`) and its build script (`build.rs`, or the `build`
// path it gives) has `#![forbid(unsafe_code)]`, which nothing in it can override. Manifests are
// read by lines, as Cargo writes them here: a table header on a line of its own and one key a
// line. What it does not understand (a member glob of another form, a path that names no tracked
// file) is a failure, never a skip. Run by npm run check.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/** `line` without its comment: a `#` outside a quoted string and what follows. @param {string} line */
function uncomment(line) {
  let quote = "";
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (quote) {
      if (c === "\\" && quote === '"') i++;
      else if (c === quote) quote = "";
    } else if (c === '"' || c === "'") quote = c;
    else if (c === "#") return line.slice(0, i);
  }
  return line;
}

/** A value as written, a string unquoted (`"a"` or `'a'`) and anything else as it stands. @param {string} value */
const unquote = (value) => /^"([^"\\]*)"$|^'([^']*)'$/.exec(value)?.slice(1).find((s) => s !== undefined) ?? value;

/**
 * The tables of a manifest, by header (`lib`, `[bin]` for each `[[bin]]`), each as its keys'
 * values, strings unquoted and arrays as written.
 * @param {string} text @returns {{ name: string, keys: Map<string, string> }[]}
 */
function tables(text) {
  /** @type {{ name: string, keys: Map<string, string> }[]} */
  const found = [{ name: "", keys: new Map() }];
  let open = /** @type {{ key: string, value: string } | null} */ (null);
  for (const raw of text.split(/\r?\n/)) {
    const line = uncomment(raw).trim();
    const current = /** @type {{ name: string, keys: Map<string, string> }} */ (found.at(-1));
    // An array over several lines (`members = [`, ..., `]`) is gathered into one value.
    if (open) {
      open.value += ` ${line}`;
      if (line.includes("]")) {
        current.keys.set(open.key, open.value);
        open = null;
      }
      continue;
    }
    const header = /^\[(\[)?([^\]]+)\]\]?$/.exec(line);
    if (header) {
      found.push({ name: header[1] ? `[${header[2].trim()}]` : header[2].trim(), keys: new Map() });
      continue;
    }
    const pair = /^([A-Za-z0-9_.-]+)\s*=\s*(.*)$/.exec(line);
    if (!pair) continue;
    const value = pair[2].trim();
    if (value.startsWith("[") && !value.includes("]")) open = { key: pair[1], value };
    else current.keys.set(pair[1], unquote(value));
  }
  return found;
}

/**
 * The strings of an array written as one value (`["a", 'b']`), or null when it is not an array of
 * strings alone. @param {string} value @returns {string[] | null}
 */
function strings(value) {
  const inner = /^\[(.*)\]$/.exec(value.trim())?.[1]?.trim();
  if (inner === undefined) return null;
  const items = [...inner.matchAll(/\s*("[^"\\]*"|'[^']*')\s*(,|$)/g)];
  if (items.map(([whole]) => whole).join("") !== inner) return null;
  return items.map(([, item]) => unquote(/** @type {string} */ (item)));
}

/** A path as a manifest gives it, relative to its directory, without a leading `./`. @param {string} path */
const relative = (path) => path.replace(/^(\.\/)+/, "");

/** Whether `text` has `#![forbid(unsafe_code)]` on a line of its own. @param {string} text */
const forbids = (text) => /^#!\[forbid\(([^)]*,\s*)?unsafe_code\s*(,[^)]*)?\)\]\s*$/m.test(text);

/** A member glob this check reads: a directory, or one whose last part is `*`, with no `.` or `..` part. */
const GLOB = /^(?!.*(^|\/)\.\.?(\/|$))[A-Za-z0-9_.-]+(\/[A-Za-z0-9_.-]+)*(\/\*)?$/;

/**
 * What breaks the rule in a repository whose tracked files are `paths`, each read by `read`, and
 * how many members and crate roots and build scripts it read.
 * @param {string[]} paths @param {(path: string) => string} read
 * @returns {{ problems: string[], members: number, roots: number }}
 */
export function check(paths, read) {
  const found = [];
  let checked = 0;
  const tracked = new Set(paths);
  const workspace = tracked.has("Cargo.toml") ? tables(read("Cargo.toml")) : [];
  const level = workspace.find(({ name }) => name === "workspace.lints.rust")?.keys.get("unsafe_code");
  if (level !== "deny" && level !== "forbid") found.push(`Cargo.toml: [workspace.lints.rust] does not set unsafe_code = "deny"`);
  const listed = workspace.find(({ name }) => name === "workspace")?.keys.get("members");
  const globs = listed === undefined ? [] : strings(listed);
  if (globs === null) found.push(`Cargo.toml: [workspace] members is not an array of strings this check reads (${listed})`);
  else if (globs.length === 0) found.push("Cargo.toml: [workspace] names no members");
  const manifests = paths.filter((path) => path.endsWith("/Cargo.toml")).map((path) => path.slice(0, -"/Cargo.toml".length));
  /** @type {Set<string>} */
  const members = new Set();
  for (const glob of globs ?? []) {
    if (!GLOB.test(glob)) {
      found.push(`Cargo.toml: member glob "${glob}" is neither a directory nor <dir>/*, so this check cannot read it`);
      continue;
    }
    const matched = glob.endsWith("/*")
      ? manifests.filter((dir) => dir.startsWith(glob.slice(0, -1)) && /^[^/]+$/.test(dir.slice(glob.length - 1)))
      : manifests.filter((dir) => dir === glob);
    if (matched.length === 0) found.push(`Cargo.toml: member glob "${glob}" matches no tracked Cargo.toml`);
    for (const dir of matched) members.add(dir);
  }
  const sorted = [...members].sort();
  if (globs !== null && !sorted.some((dir) => dir.startsWith("crates/"))) found.push("Cargo.toml: no member under crates/, so no shipped crate is checked");
  for (const dir of sorted) {
    const manifest = tables(read(`${dir}/Cargo.toml`));
    // `lints`, `lib`, `bin` or `package` as a dotted key or inline table, which `tables` does not read.
    const unread = [...manifest[0].keys.keys()].filter((key) => /^(lints|lib|bin|package)(\.|$)/.test(key));
    if (unread.length) found.push(`${dir}/Cargo.toml: ${unread.join(", ")} written as a dotted key or inline table, which this check does not read; write it as a table`);
    const lints = manifest.find(({ name }) => name === "lints");
    if (lints?.keys.get("workspace") !== "true") {
      found.push(`${dir}/Cargo.toml: no [lints] workspace = true, so the member does not take the workspace's unsafe_code lint`);
    }
    if (!dir.startsWith("crates/")) continue;
    const given = (/** @type {string} */ name) =>
      manifest.filter((t) => t.name === name).flatMap((t) => (t.keys.has("path") ? [relative(/** @type {string} */ (t.keys.get("path")))] : []));
    const lib = given("lib");
    const bins = given("[bin]");
    for (const path of [...lib, ...bins]) {
      if (!tracked.has(`${dir}/${path}`)) found.push(`${dir}/Cargo.toml: the [lib] or [[bin]] path "${path}" names no tracked file`);
    }
    const roots = [
      ...lib,
      ...bins,
      ...(lib.length ? [] : ["src/lib.rs"]).filter((p) => tracked.has(`${dir}/${p}`)),
      ...["src/main.rs"].filter((p) => tracked.has(`${dir}/${p}`)),
      ...paths.filter((p) => p.startsWith(`${dir}/`)).map((p) => p.slice(dir.length + 1)).filter((p) => /^src\/bin\/([^/]+\.rs|[^/]+\/main\.rs)$/.test(p)),
    ].filter((p, i, all) => all.indexOf(p) === i && tracked.has(`${dir}/${p}`));
    if (lib.length + bins.length === 0 && roots.length === 0) found.push(`${dir}: no crate root (src/lib.rs, src/main.rs, or a [lib] or [[bin]] path)`);
    const build = manifest.find(({ name }) => name === "package")?.keys.get("build");
    const scripts = build === undefined || build === "true" ? (tracked.has(`${dir}/build.rs`) ? ["build.rs"] : []) : build === "false" ? [] : [relative(build)];
    for (const file of scripts) {
      if (!tracked.has(`${dir}/${file}`)) found.push(`${dir}/Cargo.toml: the build path "${file}" names no tracked file`);
    }
    for (const file of [...roots, ...scripts.filter((file) => tracked.has(`${dir}/${file}`))]) {
      checked++;
      if (!forbids(read(`${dir}/${file}`))) found.push(`${dir}/${file}: no #![forbid(unsafe_code)] at the crate root`);
    }
  }
  return { problems: found, members: sorted.length, roots: checked };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const root = fileURLToPath(new URL("..", import.meta.url));
  const paths = execFileSync("git", ["ls-files", "-z"], { cwd: root, encoding: "utf8" }).split("\0").filter(Boolean);
  const { problems, members, roots } = check(paths, (path) => readFileSync(join(root, path), "utf8"));
  if (problems.length) {
    console.error(problems.join("\n"));
    process.exit(1);
  }
  console.log(`no-unsafe: the workspace denies unsafe_code, ${members} members take its lints, ${roots} crate roots and build scripts forbid it`);
}
