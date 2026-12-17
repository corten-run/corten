import { test } from "node:test";
import assert from "node:assert/strict";
import { check } from "./no-unsafe.mjs";

const WORKSPACE = '[workspace]\nmembers = [\n  "crates/*",\n  "examples/*", # the apps\n]\n\n[workspace.lints.rust]\nunsafe_code = "deny"\n';
const manifest = (/** @type {string} */ extra = "", /** @type {string} */ lints = "\n[lints]\nworkspace = true\n") =>
  `[package]\nname = "x"\n${extra}\n[dependencies]\nbytes = "1"\n${lints}`;
const FORBIDS = "//! A crate.\n\n#![forbid(unsafe_code)]\n\nmod a;\n";
const DENIES = "//! A crate.\n\n#![deny(unsafe_code)]\n\nmod a;\n";

/** The repository `good` with `changes` made (a file's text, or `null` to remove it). @param {Record<string, string | null>} changes */
const repo = (changes = {}) => {
  /** @type {Record<string, string | null>} */
  const files = {
    "Cargo.toml": WORKSPACE,
    "crates/a/Cargo.toml": manifest(),
    "crates/a/src/lib.rs": FORBIDS,
    "crates/c/Cargo.toml": manifest(),
    "crates/c/src/main.rs": FORBIDS,
    "crates/c/build.rs": FORBIDS,
    "examples/b/Cargo.toml": manifest(),
    "examples/b/src/main.rs": "fn main() {}\n",
    "bench/d/Cargo.toml": manifest("", ""),
    ...changes,
  };
  const present = Object.entries(files).filter(([, text]) => text !== null);
  const texts = new Map(/** @type {[string, string][]} */ (present));
  return check([...texts.keys()], (path) => /** @type {string} */ (texts.get(path)));
};
const problems = (/** @type {Record<string, string | null>} */ changes = {}) => repo(changes).problems;

test("a workspace whose members take its lints and whose crate roots forbid unsafe_code passes", () => {
  assert.deepEqual(repo(), { problems: [], members: 3, roots: 3 });
});

test("members come from the workspace's globs: one outside them is not checked, one inside is", () => {
  assert.deepEqual(problems({ "Cargo.toml": WORKSPACE.replace('  "examples/*", # the apps\n', "") }), []);
  assert.deepEqual(problems({ "Cargo.toml": WORKSPACE.replace('"examples/*"', '"examples/*", "bench/d"') }), [
    "bench/d/Cargo.toml: no [lints] workspace = true, so the member does not take the workspace's unsafe_code lint",
  ]);
});

test("a member without [lints] workspace = true fails, also with the key in another table", () => {
  assert.deepEqual(problems({ "examples/b/Cargo.toml": manifest("", "\n[features]\nworkspace = true\n") }), [
    "examples/b/Cargo.toml: no [lints] workspace = true, so the member does not take the workspace's unsafe_code lint",
  ]);
  assert.equal(problems({ "crates/a/Cargo.toml": manifest("", "\n[lints]\nworkspace = false\n") }).length, 1);
});

test("a lib.rs, main.rs or build.rs without #![forbid(unsafe_code)] fails; one with it in a list passes", () => {
  for (const file of ["crates/a/src/lib.rs", "crates/c/src/main.rs", "crates/c/build.rs"]) {
    assert.deepEqual(problems({ [file]: DENIES }), [`${file}: no #![forbid(unsafe_code)] at the crate root`]);
    assert.equal(problems({ [file]: FORBIDS.replace("#!", "// #!") }).length, 1);
  }
  assert.deepEqual(problems({ "crates/a/src/lib.rs": FORBIDS.replace("unsafe_code", "missing_docs, unsafe_code") }), []);
});

test("a crate with both lib.rs and main.rs needs the forbid in each", () => {
  assert.deepEqual(problems({ "crates/a/src/main.rs": FORBIDS }), []);
  assert.deepEqual(problems({ "crates/a/src/main.rs": DENIES }), ["crates/a/src/main.rs: no #![forbid(unsafe_code)] at the crate root"]);
  assert.equal(repo({ "crates/a/src/main.rs": FORBIDS }).roots, 4);
});

test("a crate under crates/ with no root fails; an example needs none", () => {
  assert.deepEqual(problems({ "crates/a/src/lib.rs": null, "crates/a/src/other.rs": FORBIDS }), [
    "crates/a: no crate root (src/lib.rs, src/main.rs, or a [lib] or [[bin]] path)",
  ]);
  assert.deepEqual(problems({ "examples/b/src/main.rs": null }), []);
});

test("a [lib] or [[bin]] path is the root it names", () => {
  const lib = manifest("\n[lib]\npath = \"src/core.rs\"\n");
  assert.deepEqual(problems({ "crates/a/Cargo.toml": lib, "crates/a/src/lib.rs": null, "crates/a/src/core.rs": FORBIDS }), []);
  assert.deepEqual(problems({ "crates/a/Cargo.toml": lib, "crates/a/src/lib.rs": null, "crates/a/src/core.rs": DENIES }), [
    "crates/a/src/core.rs: no #![forbid(unsafe_code)] at the crate root",
  ]);
  const bin = manifest("\n[[bin]]\nname = \"tool\"\npath = \"tool.rs\"\n");
  assert.deepEqual(problems({ "crates/a/Cargo.toml": bin, "crates/a/src/lib.rs": null, "crates/a/tool.rs": DENIES }), [
    "crates/a/tool.rs: no #![forbid(unsafe_code)] at the crate root",
  ]);
});

test("every src/bin file needs the forbid", () => {
  assert.deepEqual(problems({ "crates/c/src/bin/extra.rs": FORBIDS, "crates/c/src/bin/more/main.rs": FORBIDS }), []);
  assert.deepEqual(problems({ "crates/c/src/bin/extra.rs": DENIES }), ["crates/c/src/bin/extra.rs: no #![forbid(unsafe_code)] at the crate root"]);
  assert.deepEqual(problems({ "crates/c/src/bin/more/main.rs": DENIES }), ["crates/c/src/bin/more/main.rs: no #![forbid(unsafe_code)] at the crate root"]);
});

test("a build path the manifest gives needs the forbid; build = false needs none", () => {
  const named = manifest('build = "scripts/gen.rs"\n');
  assert.deepEqual(problems({ "crates/a/Cargo.toml": named, "crates/a/scripts/gen.rs": FORBIDS }), []);
  assert.deepEqual(problems({ "crates/a/Cargo.toml": named, "crates/a/scripts/gen.rs": DENIES }), [
    "crates/a/scripts/gen.rs: no #![forbid(unsafe_code)] at the crate root",
  ]);
  assert.deepEqual(problems({ "crates/c/Cargo.toml": manifest("build = false\n"), "crates/c/build.rs": DENIES }), []);
});

test("a workspace that does not deny unsafe_code fails", () => {
  assert.deepEqual(problems({ "Cargo.toml": WORKSPACE.replace('"deny"', '"allow"') }), ['Cargo.toml: [workspace.lints.rust] does not set unsafe_code = "deny"']);
  assert.equal(problems({ "Cargo.toml": WORKSPACE.replace('unsafe_code = "deny"\n', "") }).length, 1);
});

test("a member glob of another form than a directory or <dir>/* fails, never passing with no members", () => {
  for (const glob of ["crates/corten*", "crates/**", "./crates/*", "crates/*/", "../crates/*", "crates/?"]) {
    const found = problems({ "Cargo.toml": WORKSPACE.replace('"crates/*"', JSON.stringify(glob)) });
    assert.ok(found.includes(`Cargo.toml: member glob "${glob}" is neither a directory nor <dir>/*, so this check cannot read it`), `${glob}: ${found}`);
    assert.ok(found.includes("Cargo.toml: no member under crates/, so no shipped crate is checked"), `${glob}: ${found}`);
  }
});

test("a member glob that matches no tracked manifest fails, and so does a workspace with no member under crates/", () => {
  assert.deepEqual(problems({ "Cargo.toml": WORKSPACE.replace('"examples/*"', '"examples/*", "tools/*"') }), [
    'Cargo.toml: member glob "tools/*" matches no tracked Cargo.toml',
  ]);
  assert.deepEqual(problems({ "Cargo.toml": WORKSPACE.replace('"crates/*",\n', "") }), ["Cargo.toml: no member under crates/, so no shipped crate is checked"]);
  assert.deepEqual(problems({ "Cargo.toml": WORKSPACE.replace(/members = \[[^\]]*\]/, 'members = ["crates/*", crates]') }), [
    'Cargo.toml: [workspace] members is not an array of strings this check reads (["crates/*", crates])',
  ]);
});

test("a [lib] or [[bin]] path that names no tracked file fails", () => {
  assert.deepEqual(problems({ "crates/a/Cargo.toml": manifest('\n[lib]\npath = "src/gone.rs"\n') }), [
    'crates/a/Cargo.toml: the [lib] or [[bin]] path "src/gone.rs" names no tracked file',
  ]);
  assert.deepEqual(problems({ "crates/c/Cargo.toml": manifest('\n[[bin]]\nname = "c"\npath = "src/gone.rs"\n') }), [
    'crates/c/Cargo.toml: the [lib] or [[bin]] path "src/gone.rs" names no tracked file',
  ]);
});

test("a path in single quotes, with a leading ./ or a comment after it, is read as Cargo reads it", () => {
  for (const written of ["'src/core.rs'", '"./src/core.rs"', '"src/core.rs" # the root', "'./src/core.rs' # the root"]) {
    const lib = manifest(`\n[lib]\npath = ${written}\n`);
    assert.deepEqual(problems({ "crates/a/Cargo.toml": lib, "crates/a/src/lib.rs": null, "crates/a/src/core.rs": FORBIDS }), [], written);
    assert.deepEqual(problems({ "crates/a/Cargo.toml": lib, "crates/a/src/lib.rs": null, "crates/a/src/core.rs": DENIES }), [
      "crates/a/src/core.rs: no #![forbid(unsafe_code)] at the crate root",
    ], written);
  }
  const build = manifest("build = './gen.rs' # generated\n");
  assert.deepEqual(problems({ "crates/a/Cargo.toml": build, "crates/a/gen.rs": DENIES }), ["crates/a/gen.rs: no #![forbid(unsafe_code)] at the crate root"]);
  assert.deepEqual(problems({ "crates/a/Cargo.toml": build }), ['crates/a/Cargo.toml: the build path "gen.rs" names no tracked file']);
});
test("lints, lib, bin or package as a dotted key or inline table fails rather than being skipped", () => {
  for (const line of ["lints.workspace = true", "lints = { workspace = true }", 'lib.path = "src/core.rs"', 'bin = [{ name = "c", path = "c.rs" }]', 'package.build = "gen.rs"']) {
    const found = problems({ "crates/a/Cargo.toml": `${line}\n${manifest()}` });
    const key = /** @type {string} */ (/^[a-z.]+/.exec(line.replace(/ =.*/, ""))?.[0]);
    assert.ok(found.includes(`crates/a/Cargo.toml: ${key} written as a dotted key or inline table, which this check does not read; write it as a table`), `${line}: ${found}`);
  }
});
