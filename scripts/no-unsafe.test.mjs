import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { check, metadataOf } from "./no-unsafe.mjs";

/** @typedef {import("./no-unsafe.mjs").Metadata} Metadata */

// What `cargo metadata --format-version 1 --no-deps` gave for this workspace, its root written
// `/repo` and its test targets left out.
const RECORDED = /** @type {Metadata} */ (JSON.parse(readFileSync(new URL("./no-unsafe.metadata.json", import.meta.url), "utf8")));

const WORKSPACE = '[workspace]\nmembers = ["crates/*", "examples/*"]\n\n# The rule.\n[workspace.lints.rust]\nunsafe_code = "deny"\n';
const MANIFEST = '[package]\nname = "x"\n\n[dependencies]\nbytes = "1"\n\n[lints]\nworkspace = true\n';
const FORBIDS = "//! A crate.\n\n#![forbid(unsafe_code)]\n\nmod a;\n";
const DENIES = FORBIDS.replace("forbid", "deny");

/** A path from `/repo`. @param {string} path */
const local = (path) => path.replace(/^\/repo\//, "");

/**
 * The check over `metadata`, each manifest `MANIFEST` and each root `FORBIDS` unless `changes`
 * gives its text (null: missing).
 * @param {Record<string, string | null>} changes @param {Metadata} metadata
 */
function run(changes = {}, metadata = RECORDED) {
  /** @type {Map<string, string | null>} */
  const files = new Map([["Cargo.toml", WORKSPACE]]);
  for (const { manifest_path, targets } of metadata.packages) {
    files.set(local(manifest_path), MANIFEST);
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

test("an example's roots need no forbid; its manifest still takes the workspace lints", () => {
  assert.deepEqual(problems({ "examples/watchlist/src/main.rs": DENIES, "examples/card-market/build.rs": DENIES }), []);
  assert.equal(problems({ "examples/watchlist/Cargo.toml": MANIFEST.replace("[lints]\nworkspace = true\n", "") }).length, 1);
});

test("roots come from Cargo: a src/bin binary, a [lib] path, a quoted build path and a cdylib are each checked", () => {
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

test("a member's lints in any form but [lints] then workspace = true fails", () => {
  const forms = [
    "",
    "[lints]\nworkspace = false\n",
    "lints.workspace = true\n",
    "lints . workspace = true\n",
    "lints = { workspace = true }\n",
    '"lints" = { workspace = true }\n',
    '["lints"]\nworkspace = true\n',
    "[ lints ]\nworkspace = true\n",
    "[lints]\n\"workspace\" = true\n",
    "[lints]\nworkspace = true\n\n[lints.rust]\nunsafe_code = \"allow\"\n",
    'description = """\n[lints]\nworkspace = true\n"""\n',
    "[lints]\n'''\n'''\nworkspace = true\n",
  ];
  const head = MANIFEST.replace("[lints]\nworkspace = true\n", "");
  for (const form of forms) {
    const found = problems({ "crates/corten-feed/Cargo.toml": head + form });
    assert.deepEqual(found, [
      "crates/corten-feed/Cargo.toml: not [lints] then workspace = true on the next line, the one form this check reads, so corten-feed may not take the workspace's unsafe_code lint",
    ], JSON.stringify(form));
  }
  assert.deepEqual(problems({ "crates/corten-feed/Cargo.toml": head + "# the workspace's lints\n[lints]\n# all of them\nworkspace = true\n" }), []);
});

test("the workspace's lints in any form but [workspace.lints.rust] then unsafe_code = \"deny\" fail", () => {
  const forms = [
    WORKSPACE.replace('"deny"', '"allow"'),
    WORKSPACE.replace('unsafe_code = "deny"\n', ""),
    WORKSPACE.replace('unsafe_code = "deny"', "unsafe_code = 'deny'"),
    WORKSPACE.replace("[workspace.lints.rust]", '["workspace".lints.rust]'),
    WORKSPACE.replace("[workspace.lints.rust]\n", "").replace("unsafe_code", "workspace . lints . rust . unsafe_code"),
    WORKSPACE + '\n[workspace.lints.rust.unsafe_code]\nlevel = "allow"\n',
    WORKSPACE.replace("[workspace.lints.rust]", 'x = """\n[workspace.lints.rust]'),
    WORKSPACE + 'unsafe-code = { level = "allow", priority = 1 }\n',
    WORKSPACE.replace('unsafe_code = "deny"\n', 'unsafe_code = "deny"\nUnsafe_Code = "allow"\n'),
  ];
  for (const text of forms) {
    assert.deepEqual(problems({ "Cargo.toml": text }), [
      'Cargo.toml: not [workspace.lints.rust] then unsafe_code = "deny" on the next line, the one form this check reads',
    ], JSON.stringify(text));
  }
});

test("a target of a kind the check does not know fails, in any member", () => {
  const later = edited((packages) =>
    packages.map((p) => (p.name === "watchlist" ? { ...p, targets: [...p.targets, { kind: ["wasm-component"], name: "w", src_path: "/repo/examples/watchlist/src/w.rs" }] } : p)),
  );
  assert.deepEqual(problems({}, later), ["examples/watchlist/Cargo.toml: watchlist's target w is of a kind this check does not know (wasm-component)"]);
});

test("the recorded metadata is still what cargo metadata gives for this workspace", (t) => {
  const root = fileURLToPath(new URL("..", import.meta.url));
  const live = metadataOf(root);
  if (live.failure?.startsWith("cargo is not installed")) {
    t.skip("cargo is not installed, so the fixture is not compared with the live workspace");
    return;
  }
  assert.equal(live.failure, null);
  const live_ = /** @type {Metadata} */ (live.metadata);
  /** Each member's name and its non-test targets, paths from the root. @param {Metadata} m @param {(p: string) => string} at */
  const shape = (m, at) =>
    m.packages
      .filter(({ id }) => m.workspace_members.includes(id))
      .map((p) => ({
        name: p.name,
        manifest: at(p.manifest_path),
        targets: p.targets.filter(({ kind }) => !kind.includes("test")).map((x) => ({ kind: x.kind, name: x.name, src: at(x.src_path) })),
      }))
      .sort((a, b) => a.name.localeCompare(b.name));
  const fromRoot = (/** @type {string} */ base) => (/** @type {string} */ path) => path.slice(base.length).replaceAll("\\", "/").replace(/^\//, "");
  assert.deepEqual(shape(RECORDED, fromRoot(RECORDED.workspace_root)), shape(live_, fromRoot(live_.workspace_root)));
});
