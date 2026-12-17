// Checks that Corten's code keeps out `unsafe` (docs/design.md#rule-no-unsafe): the workspace
// denies `unsafe_code` in its lints, every member under `crates/` and `examples/` takes them
// (`[lints] workspace = true`), and every shipped crate root (`crates/*/src/lib.rs` or `main.rs`)
// and build script under `crates/` has `#![forbid(unsafe_code)]`, which nothing in it can
// override. Run by npm run check.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/** A workspace member's manifest. @param {string} file */
const member = (file) => /^(crates|examples)\/[^/]+\/Cargo\.toml$/.test(file);
/** A shipped crate's root or build script. @param {string} file */
const shipped = (file) => /^crates\/[^/]+\/(src\/(lib|main)\.rs|build\.rs)$/.test(file);

/**
 * The lines of a manifest's table `name` (`[name]`), up to the next table header.
 * @param {string} text @param {string} name @returns {string[] | null}
 */
function table(text, name) {
  const lines = text.split(/\r?\n/);
  const at = lines.findIndex((line) => line.trim() === `[${name}]`);
  if (at < 0) return null;
  const end = lines.findIndex((line, i) => i > at && /^\s*\[/.test(line));
  return lines.slice(at + 1, end < 0 ? undefined : end).map((line) => line.replace(/#.*/, "").trim());
}

/**
 * What breaks the rule in these files: the workspace manifest (`Cargo.toml`), the members'
 * manifests and the shipped crates' roots and build scripts, each by its path from the
 * repository's root.
 * @param {{ file: string, text: string }[]} files @returns {string[]}
 */
export function problems(files) {
  const found = [];
  const workspace = files.find(({ file }) => file === "Cargo.toml");
  const level = workspace && table(workspace.text, "workspace.lints.rust")?.find((line) => /^unsafe_code\s*=/.test(line));
  if (!level || !/^unsafe_code\s*=\s*"(deny|forbid)"$/.test(level)) {
    found.push(`Cargo.toml: [workspace.lints.rust] does not set unsafe_code = "deny"`);
  }
  for (const { file, text } of files) {
    if (member(file) && !table(text, "lints")?.some((line) => /^workspace\s*=\s*true$/.test(line))) {
      found.push(`${file}: no [lints] workspace = true, so the member does not take the workspace's unsafe_code lint`);
    }
    if (shipped(file) && !/^#!\[forbid\(([^)]*,\s*)?unsafe_code\s*(,[^)]*)?\)\]\s*$/m.test(text)) {
      found.push(`${file}: no #![forbid(unsafe_code)] at the crate root`);
    }
  }
  return found;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const root = fileURLToPath(new URL("..", import.meta.url));
  const files = execFileSync("git", ["ls-files", "-z", "--", "Cargo.toml", "crates", "examples"], { cwd: root, encoding: "utf8" })
    .split("\0")
    .filter((file) => file === "Cargo.toml" || member(file) || shipped(file))
    .map((file) => ({ file, text: readFileSync(join(root, file), "utf8") }));
  const found = problems(files);
  if (found.length) {
    console.error(found.join("\n"));
    process.exit(1);
  }
  const members = files.filter(({ file }) => member(file)).length;
  const roots = files.filter(({ file }) => shipped(file)).length;
  console.log(`no-unsafe: ${members} members take the workspace lints, ${roots} crate roots and build scripts forbid unsafe_code`);
}
