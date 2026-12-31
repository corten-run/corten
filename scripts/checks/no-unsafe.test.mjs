import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { RECORD, check, metadataOf, recorded } from "./no-unsafe.mjs";

/** @typedef {import("./no-unsafe.mjs").Metadata} Metadata */

// What `cargo metadata --format-version 1 --no-deps` gave for this workspace, its root written
// `/repo` and its test targets left out.
const RECORDED = /** @type {Metadata} */ (JSON.parse(readFileSync(new URL("./no-unsafe.metadata.json", import.meta.url), "utf8")));

const FORBIDS = "//! A crate.\n\n#![forbid(unsafe_code)]\n\nmod a;\n";
const DENIES = FORBIDS.replace("forbid", "deny");

/** A path from `/repo`. @param {string} path */
const local = (path) => path.replace(/^\/repo\//, "");

/**
 * The check over `metadata`, each root `FORBIDS` unless `changes` gives its text (null: missing).
 * @param {Record<string, string | null>} changes @param {Metadata} metadata
 */
function run(changes = {}, metadata = RECORDED) {
  /** @type {Map<string, string | null>} */
  const files = new Map();
  for (const { targets } of metadata.packages) {
    for (const { src_path } of targets) files.set(local(src_path), FORBIDS);
  }
  for (const [path, text] of Object.entries(changes)) files.set(path, text);
  return check(metadata, (path) => files.get(path) ?? null);
}
const problems = (/** @type {Record<string, string | null>} */ changes = {}, /** @type {Metadata} */ metadata = RECORDED) => run(changes, metadata).problems;
/** `RECORDED` with its packages changed by `edit`. @param {(packages: Metadata["packages"]) => Metadata["packages"]} edit */
const edited = (edit) => {
  const copy = /** @type {Metadata} */ (structuredClone(RECORDED));
  copy.packages = edit(copy.packages);
  copy.workspace_members = copy.packages.map(({ id }) => id);
  return copy;
};

test("the recorded workspace passes: 15 members, and the 8 library, proc-macro, binary and build-script roots under crates/", () => {
  assert.deepEqual(run(), { problems: [], members: 15, roots: 8 });
});

test("each kind of root under crates/ without #![forbid(unsafe_code)] fails; one with it in a list passes", () => {
  const roots = [
    ["crates/corten/src/lib.rs", "corten-run's lib target corten"],
    ["crates/corten-macros/src/lib.rs", "corten-macros's proc-macro target corten_macros"],
    ["crates/corten-cli/src/main.rs", "corten-cli's bin target corten"],
    ["crates/corten-cli/build.rs", "corten-cli's custom-build target build-script-build"],
  ];
  for (const [path, what] of roots) {
    assert.deepEqual(problems({ [path]: DENIES }), [`${path}: no #![forbid(unsafe_code)] at the root of ${what}`]);
    assert.equal(problems({ [path]: FORBIDS.replace("#!", "// #!") }).length, 1);
  }
  assert.deepEqual(problems({ "crates/corten/src/lib.rs": FORBIDS.replace("unsafe_code", "missing_docs, unsafe_code") }), []);
  assert.deepEqual(problems({ "crates/corten/src/lib.rs": null }), ["crates/corten/src/lib.rs: the root of corten-run's lib target corten is missing"]);
});

test("an example's roots need no forbid", () => {
  assert.deepEqual(problems({ "examples/watchlist/src/main.rs": DENIES, "examples/card-market/build.rs": DENIES }), []);
});

test("roots come from Cargo's targets: a src/bin binary, a cdylib library at another path and a custom-build target at another path are each checked", () => {
  const more = edited((packages) =>
    packages.map((p) =>
      p.name !== "corten-ui"
        ? p
        : {
            ...p,
            targets: [
              { kind: ["cdylib", "rlib"], name: "corten_ui", src_path: "/repo/crates/corten-ui/src/core.rs" },
              { kind: ["bin"], name: "extra", src_path: "/repo/crates/corten-ui/src/bin/extra.rs" },
              { kind: ["custom-build"], name: "build-script-gen", src_path: "/repo/crates/corten-ui/gen.rs" },
            ],
          },
    ),
  );
  assert.deepEqual(run({}, more).roots, 10);
  assert.deepEqual(problems({ "crates/corten-ui/src/bin/extra.rs": DENIES }, more), [
    "crates/corten-ui/src/bin/extra.rs: no #![forbid(unsafe_code)] at the root of corten-ui's bin target extra",
  ]);
  assert.deepEqual(problems({ "crates/corten-ui/gen.rs": DENIES, "crates/corten-ui/src/core.rs": DENIES }, more), [
    "crates/corten-ui/src/core.rs: no #![forbid(unsafe_code)] at the root of corten-ui's cdylib+rlib target corten_ui",
    "crates/corten-ui/gen.rs: no #![forbid(unsafe_code)] at the root of corten-ui's custom-build target build-script-gen",
  ]);
});

test("a member under crates/ with no root target, no member under crates/, and a member with no package fail", () => {
  const rootless = edited((packages) => packages.map((p) => (p.name === "corten-ui" ? { ...p, targets: [{ kind: ["example"], name: "demo", src_path: "/repo/crates/corten-ui/examples/demo.rs" }] } : p)));
  assert.deepEqual(problems({}, rootless), ["crates/corten-ui/Cargo.toml: corten-ui has no library, binary or build-script target"]);
  const examples = edited((packages) => packages.filter(({ manifest_path }) => manifest_path.startsWith("/repo/examples/")));
  assert.deepEqual(problems({}, examples), ["cargo metadata: no member under crates/, so no shipped crate is checked"]);
  const orphan = /** @type {Metadata} */ ({ ...RECORDED, workspace_members: [...RECORDED.workspace_members, "path+file:///repo/crates/gone#0.1.0"] });
  assert.deepEqual(problems({}, orphan), ["cargo metadata: a workspace member has no package"]);
});

test("a target of a kind the check does not know fails, in any member", () => {
  const later = edited((packages) =>
    packages.map((p) => (p.name === "watchlist" ? { ...p, targets: [...p.targets, { kind: ["wasm-component"], name: "w", src_path: "/repo/examples/watchlist/src/w.rs" }] } : p)),
  );
  assert.deepEqual(problems({}, later), ["examples/watchlist/Cargo.toml: watchlist's target w is of a kind this check does not know (wasm-component)"]);
});

test("the recorded metadata is still what cargo metadata gives for this workspace", (t) => {
  const root = fileURLToPath(new URL("../..", import.meta.url));
  const live = metadataOf(root);
  if (live.failure?.startsWith("cargo is not installed")) {
    t.skip("cargo is not installed, so the fixture is not compared with the live workspace");
    return;
  }
  assert.equal(live.failure, null);
  const now = recorded(/** @type {Metadata} */ (live.metadata));
  /** Its members and their targets, in order of name. @param {Metadata} m */
  const shape = (m) => [...m.packages].sort((a, b) => a.name.localeCompare(b.name)).map(({ name, manifest_path, targets }) => ({ name, manifest_path, targets }));
  assert.deepEqual(shape(RECORDED), shape(now), `scripts/checks/no-unsafe.metadata.json no longer matches the workspace; write it again with \`${RECORD}\``);
});