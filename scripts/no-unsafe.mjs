// Checks that Corten's code keeps out `unsafe` (docs/design.md#rule-no-unsafe): the workspace
// denies `unsafe_code` in its lints; every member its `members` globs name takes them
// (`[lints] workspace = true`); and every member under `crates/`, the shipped crates, has a root
// (`src/lib.rs`, `src/main.rs`, or the `[lib]` or `[[bin]]` path it gives), and each of its roots
// (those, `src/bin/*.rs`, `src/bin/*/main.rs`) and its build script (`build.rs`, or the `build`
// path it gives) has `#![forbid(unsafe_code)]`, which nothing in it can override. Manifests are
// read by lines, as Cargo writes them here: a table header on a line of its own and one key a
// line. Run by npm run check.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/**
 * The tables of a manifest, by header (`lib`, `[bin]` for each `[[bin]]`), each as its keys'
 * values, strings unquoted.
 * @param {string} text @returns {{ name: string, keys: Map<string, string> }[]}
 */
function tables(text) {
  /** @type {{ name: string, keys: Map<string, string> }[]} */
  const found = [{ name: "", keys: new Map() }];
  let open = /** @type {{ key: string, value: string } | null} */ (null);
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.replace(/^\s+|\s+#[^"]*$|^#.*$/g, "").trimEnd();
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
    else current.keys.set(pair[1], value.replace(/^"(.*)"$/, "$1"));
  }
  return found;
}

/** The strings in a TOML array written as one value. @param {string | undefined} value */
const strings = (value) => [...(value ?? "").matchAll(/"([^"]*)"/g)].map(([, s]) => s);

/** Whether `text` has `#![forbid(unsafe_code)]` on a line of its own. @param {string} text */
const forbids = (text) => /^#!\[forbid\(([^)]*,\s*)?unsafe_code\s*(,[^)]*)?\)\]\s*$/m.test(text);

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
  const globs = strings(workspace.find(({ name }) => name === "workspace")?.keys.get("members"));
  if (globs.length === 0) found.push("Cargo.toml: [workspace] names no members");
  // A glob here is a directory, or one whose last part is `*`: what the workspace's are.
  const members = [...new Set(paths.flatMap((path) => {
    const dir = path.replace(/\/Cargo\.toml$/, "");
    if (dir === path) return [];
    const under = (/** @type {string} */ glob) => glob.endsWith("/*") && dir.startsWith(glob.slice(0, -1)) && /^[^/]+$/.test(dir.slice(glob.length - 1));
    return globs.some((glob) => glob === dir || under(glob)) ? [dir] : [];
  }))].sort();
  for (const dir of members) {
    const manifest = tables(read(`${dir}/Cargo.toml`));
    const lints = manifest.find(({ name }) => name === "lints");
    if (lints?.keys.get("workspace") !== "true") {
      found.push(`${dir}/Cargo.toml: no [lints] workspace = true, so the member does not take the workspace's unsafe_code lint`);
    }
    if (!dir.startsWith("crates/")) continue;
    const given = (/** @type {string} */ name) => manifest.filter((t) => t.name === name).map((t) => t.keys.get("path")).filter((p) => p !== undefined);
    const lib = given("lib");
    const bins = given("[bin]");
    const roots = [
      ...(lib.length ? lib : ["src/lib.rs"]),
      ...bins,
      "src/main.rs",
      ...paths.filter((p) => p.startsWith(`${dir}/`)).map((p) => p.slice(dir.length + 1)).filter((p) => /^src\/bin\/([^/]+\.rs|[^/]+\/main\.rs)$/.test(p)),
    ].filter((p, i, all) => all.indexOf(p) === i && tracked.has(`${dir}/${p}`));
    if (roots.length === 0) found.push(`${dir}: no crate root (src/lib.rs, src/main.rs, or a [lib] or [[bin]] path)`);
    const build = manifest.find(({ name }) => name === "package")?.keys.get("build");
    const scripts = build && build !== "true" && build !== "false" ? [build] : tracked.has(`${dir}/build.rs`) && build !== "false" ? ["build.rs"] : [];
    for (const file of [...roots, ...scripts]) {
      const path = `${dir}/${file}`;
      if (!tracked.has(path)) found.push(`${path}: the build script the manifest names is not there`);
      else if ((checked++, !forbids(read(path)))) found.push(`${path}: no #![forbid(unsafe_code)] at the crate root`);
    }
  }
  return { problems: found, members: members.length, roots: checked };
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
