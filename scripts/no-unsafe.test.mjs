import { test } from "node:test";
import assert from "node:assert/strict";
import { problems } from "./no-unsafe.mjs";

const workspace = { file: "Cargo.toml", text: '[workspace]\nmembers = ["crates/*"]\n\n[workspace.lints.rust]\nunsafe_code = "deny"\n' };
const manifest = (/** @type {string} */ file, /** @type {string} */ lints = "\n[lints]\nworkspace = true\n") => ({
  file,
  text: `[package]\nname = "x"\n\n[dependencies]\nbytes = "1"\n${lints}`,
});
const root = (/** @type {string} */ file, /** @type {string} */ attr = "#![forbid(unsafe_code)]\n") => ({ file, text: `//! A crate.\n\n${attr}\nmod a;\n` });
const good = [
  workspace,
  manifest("crates/a/Cargo.toml"),
  manifest("examples/b/Cargo.toml"),
  root("crates/a/src/lib.rs"),
  root("crates/c/src/main.rs"),
  root("crates/c/build.rs"),
];

test("a workspace whose members take its lints and whose crate roots forbid unsafe_code passes", () => {
  assert.deepEqual(problems(good), []);
});

test("a member without [lints] workspace = true fails, also with the key in another table", () => {
  const without = good.map((f) => (f.file === "examples/b/Cargo.toml" ? manifest(f.file, "\n[features]\nworkspace = true\n") : f));
  assert.deepEqual(problems(without), ["examples/b/Cargo.toml: no [lints] workspace = true, so the member does not take the workspace's unsafe_code lint"]);
  const off = good.map((f) => (f.file === "crates/a/Cargo.toml" ? manifest(f.file, "\n[lints]\nworkspace = false\n") : f));
  assert.equal(problems(off).length, 1);
});

test("a lib.rs, main.rs or build.rs without #![forbid(unsafe_code)] fails; one with it in a list passes", () => {
  for (const file of ["crates/a/src/lib.rs", "crates/c/src/main.rs", "crates/c/build.rs"]) {
    const missing = good.map((f) => (f.file === file ? root(file, "#![deny(unsafe_code)]\n") : f));
    assert.deepEqual(problems(missing), [`${file}: no #![forbid(unsafe_code)] at the crate root`]);
    const commented = good.map((f) => (f.file === file ? root(file, "// #![forbid(unsafe_code)]\n") : f));
    assert.equal(problems(commented).length, 1);
  }
  const listed = good.map((f) => (f.file === "crates/a/src/lib.rs" ? root(f.file, "#![forbid(missing_docs, unsafe_code)]\n") : f));
  assert.deepEqual(problems(listed), []);
});

test("a workspace that does not deny unsafe_code fails", () => {
  const allowed = { file: "Cargo.toml", text: workspace.text.replace('"deny"', '"allow"') };
  assert.equal(problems([allowed, ...good.slice(1)]).length, 1);
  assert.equal(problems(good.slice(1)).length, 1);
});
