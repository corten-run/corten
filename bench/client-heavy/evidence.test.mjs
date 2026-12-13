import assert from "node:assert/strict";
import test from "node:test";
import { mkdtemp, mkdir, open, readFile, realpath, truncate, writeFile, rm, symlink, link } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, isAbsolute, join, relative } from "node:path";
import { execFileSync } from "node:child_process";
import { EventEmitter } from "node:events";
import { Evidence, closeObserved, sha256 } from "./evidence.mjs";
import { options, run, serve, journey, dispatchOperation, finishRun } from "./run.mjs";
import { selectedApps } from "../workloads/registry.mjs";
import { configurationNames } from "./contract.mjs";
import { depInputs, compilerSourcePath, cargoMetadata, collectCompiler } from "./compiler.mjs";
import { vendorConfiguration } from "./build.mjs";
import { fixtureGitEnv, withFixtureGitEnv } from "../../scripts/fixture-git.mjs";
import { captureExecutable, executableBytes } from "./launch.mjs";

// All fixtures here are collector unit inputs, NOT saved native framework evidence.
async function fixture(t) {
  const root = await mkdtemp(join(tmpdir(), "client-heavy-producer-")), out = join(root, "saved");
  t.after(async () => {
    const r = relative(tmpdir(), root); assert.ok(r && !isAbsolute(r) && r !== ".." && !r.startsWith(".."));
    await rm(root, { recursive: true, force: true });
  });
  await mkdir(out);
  const write = async (path, text) => { await mkdir(dirname(join(root, path)), { recursive: true }); await writeFile(join(root, path), text); };
  const read = async (path) => JSON.parse(await readFile(join(out, path), "utf8"));
  return { root, out, write, read, evidence: new Evidence(root, out) };
}

const argv = ["remote", "--profile", "client-heavy-comparison-v1", "--out", "test"];

test("source before/after saves real bytes of the Git revision and refuses dirty inputs", async (t) => {
  const f = await fixture(t);
  await f.write(".gitignore", "saved/\n"); await f.write("bench/client-heavy/probe.mjs", "// Collector unit fixture\n");
  await f.write("Cargo.toml", "# Collector unit fixture\n");
  const git = (...args) => execFileSync("git", args, { cwd: f.root, stdio: ["ignore", "pipe", "pipe"], env: fixtureGitEnv() });
  git("init", "--quiet"); git("add", ".gitignore", "Cargo.toml", "bench/client-heavy/probe.mjs");
  await mkdir(join(f.root, "hooks"));
  git("-c", "user.name=Collector unit fixture", "-c", "user.email=unit@example.invalid", "-c", "commit.gpgsign=false",
    "-c", `core.hooksPath=${join(f.root, "hooks")}`, "commit", "--quiet", "-m", "Collector unit fixture");
  // Empty untracked hooks directory does not affect the clean observation. source() runs Git on the
  // process's environment, so it reads the fixture only without the caller's selectors.
  const source = () => withFixtureGitEnv(() => f.evidence.source());
  const before = await source();
  assert.equal(before, git("rev-parse", "HEAD").toString().trim());
  assert.equal(await source(), before);
  await withFixtureGitEnv(async () => {
    process.env.GIT_WORK_TREE = f.out;
    try { assert.throws(() => f.evidence.source(), /redirected Git checkout/); }
    finally { delete process.env.GIT_WORK_TREE; }
  });
  await f.write("bench/client-heavy/probe.mjs", "// Changed collector unit fixture\n");
  await assert.rejects(async () => source(), /dirty benchmark source/);
  for (const flag of ["assume-unchanged", "skip-worktree"]) {
    git("update-index", "--" + flag, "bench/client-heavy/probe.mjs");
    await assert.rejects(async () => source(), /hidden or unmerged benchmark source/);
    git("update-index", "--no-" + flag, "bench/client-heavy/probe.mjs");
  }
});

test("NodeSource-sized Node executable is hashed within its own bound", { timeout: 60000 }, async (t) => {
  const f = await fixture(t), source = join(await realpath(f.root), "node-image");
  const size = 150_348_872; // NodeSource 26.13.1 amd64 file size; synthetic bytes, never executed.
  const handle = await open(source, "wx");
  try {
    const tail = Buffer.from("node-size-control");
    await handle.truncate(size);
    assert.equal((await handle.write(tail, 0, tail.length, size - tail.length)).bytesWritten, tail.length);
  } finally { await handle.close(); }
  await assert.rejects(f.evidence.file(dirname(source), "node-image"), /evidence-file-limit/);
  const identity = { version: "fixture", ...await captureExecutable(f.evidence, "node", source) };
  await f.evidence.save("evidence/node.json", identity);
  const ref = identity.executable;
  assert.equal(ref.bytes, size);
  assert.match(ref.sha256, /^[0-9a-f]{64}$/);
  // Reject at stat, before allocating a buffer of the untrusted size.
  await truncate(source, executableBytes.node + 1);
  await assert.rejects(captureExecutable(f.evidence, "node", source), /evidence-file-limit/);
});

test("source readers reject link traversal, hardlinks and escape paths", async (t) => {
  const f = await fixture(t); await f.write("source.js", "// Unit fixture\n");
  await assert.rejects(f.evidence.file(f.root, "../outside"), /source-path-escape/);
  await link(join(f.root, "source.js"), join(f.root, "hard.js"));
  await assert.rejects(f.evidence.file(f.root, "hard.js"), /linked-or-nonregular-source/);
  await mkdir(join(f.root, "real"));
  await symlink(join(f.root, "real"), join(f.root, "alias"), process.platform === "win32" ? "junction" : "dir");
  await f.write("real/module.js", "// Unit fixture\n");
  await assert.rejects(f.evidence.file(f.root, "alias/module.js"), /linked-source-ancestor/);
});

test("tool receipts save stdout/stderr digests, exit status and endpoint clocks", async (t) => {
  const f = await fixture(t);
  await f.evidence.tool(process.execPath, ["-e", "process.stdout.write('unit stdout'); process.stderr.write('unit stderr'); process.exitCode=3"], "unit-tool");
  const receipt = await f.read("evidence/unit-tool.json");
  assert.equal(receipt.status, 3); assert.equal(receipt.failure, null); assert.ok(receipt.endedAt >= receipt.startedAt);
  assert.equal(receipt.stdout.sha256, sha256("unit stdout"));
  assert.equal(receipt.stderr.sha256, sha256("unit stderr"));
});

test("vendor source replacement is a saved TOML file, not shell-quoted config arguments", async (t) => {
  const f = await fixture(t), config = join(f.out, ".cargo/config.toml");
  assert.ok(vendorConfiguration.includes('[source.crates-io]\nreplace-with = "client-heavy-vendor"'));
  assert.ok(vendorConfiguration.includes('directory = "vendor"'));
  assert.equal(join(dirname(dirname(config)), "vendor"), join(f.out, "vendor"));
  if (process.platform === "win32") {
    await f.write("unit-tool.cmd", "@echo off\r\necho %*\r\n");
    const result = await f.evidence.tool(join(f.root, "unit-tool.cmd"), ["run", "--config", "saved/.cargo/config.toml", "--locked", "--offline"], "unit-batch-tool");
    assert.equal(result.receipt.status, 0); assert.match(result.stdout.toString(), /run --config saved\/\.cargo\/config\.toml --locked --offline/);
  }
});

test("positive server close observes the real close event, not just an empty failure list", async (t) => {
  const f = await fixture(t), server = await serve(f.out);
  t.after(async () => { if (!server.isClosed()) await server.close(); });
  assert.equal(server.isClosed(), false);
  const receipt = await closeObserved("server", () => server.close(), () => server.isClosed());
  assert.equal(receipt.returned, true); assert.equal(receipt.observed, true); assert.equal(receipt.failure, null);
  assert.ok(receipt.endedAt >= receipt.startedAt); await assert.rejects(fetch(server.url));
});

test("failed closure is retained without pretending an observation succeeded", async () => {
  let observed = false;
  const receipt = await closeObserved("unit", async () => { throw new Error("Unit private diagnostic"); }, () => { observed = true; });
  assert.equal(receipt.returned, false); assert.equal(receipt.observed, null); assert.equal(observed, false);
  assert.equal(receipt.failure.name, "Error"); assert.ok(!JSON.stringify(receipt).includes("Unit private diagnostic"));
});

test("unknown terminal browser closure stays unknown and cannot preserve a passing result", async (t) => {
  const f = await fixture(t), output = { selectedApps: [], cells: {}, passed: true, collection: { rankingEligible: false } };
  await finishRun(output, f.out, { browser: { async close() {} }, isInterrupted: () => false });
  assert.equal(output.terminal.resources[0].observed, null); assert.equal(output.passed, false);
  assert.equal(output.collection.rankingEligible, false);
});

for (const timeout of [false, true]) test(`journey records actual context closure and deadline abort (${timeout})`, async () => {
  const context = new EventEmitter(); let closes = 0;
  context.close = async () => { closes++; context.emit("close"); };
  context.newPage = timeout ? () => new Promise((_, reject) => context.once("close", () => reject(new Error("Unit page closed"))))
    : async () => { throw new Error("Unit page creation failure"); };
  const workload = options(argv).workload;
  const pass = await journey({ newContext: async () => context }, "http://127.0.0.1", "react", workload,
    { maxCleanupMs: 2, cleanupObservationMs: 1 }, timeout ? 5 : 100);
  assert.equal(closes, 1); assert.equal(pass.lifecycle.close.observed, true); assert.equal(pass.lifecycle.close.returned, true);
  assert.equal(pass.lifecycle.deadline.firedAt !== null, timeout); assert.equal(pass.lifecycle.deadline.aborted, timeout);
  assert.equal(pass.capture.outcome, "failed"); assert.equal(pass.readyMs, null); assert.equal(pass.actions, null);
});

test("dispatch saves actual common-clock timing endpoints even for the untimed qualification", async () => {
  const oldWindow = globalThis.window, oldDocument = globalThis.document;
  let clicks = 0;
  try {
    globalThis.window = { clientObserver: { visible: () => true, loaded: () => ({ cards: [] }),
      settle: () => new Promise((ok) => setTimeout(ok, 5)), dom: () => ({ fixture: "unit-only" }), now: () => performance.now() } };
    globalThis.document = { querySelector: () => ({ disabled: false, click: () => clicks++ }) };
    for (const measure of [false, true]) {
      const result = await dispatchOperation({ op: { kind: "clear" }, measure });
      assert.ok(result.endedAt >= result.startedAt && result.at >= result.endedAt);
      assert.equal(result.timeOrigin, performance.timeOrigin);
      assert.equal(result.elapsedMs, measure ? result.endedAt - result.startedAt : null);
    }
    assert.equal(clicks, 2);
  } finally {
    if (oldWindow === undefined) delete globalThis.window; else globalThis.window = oldWindow;
    if (oldDocument === undefined) delete globalThis.document; else globalThis.document = oldDocument;
  }
});

test("final accounting retains failed/unsupported/not-run cells and writes every app file", async (t) => {
  const f = await fixture(t), apps = selectedApps("client-heavy"), cells = {};
  cells.react = { outcome: "unsupported", reason: "unit-only", qualification: null, measurements: [], readyForMeasurement: false };
  const output = { selectedApps: apps, cells, builds: { corten: { outcome: "failed" } }, passed: false };
  await finishRun(output, f.out, { isInterrupted: () => true, signals: [{ signal: "SIGINT", at: 1, aborted: true }] });
  assert.equal(output.cells.corten.outcome, "failed"); assert.equal(output.cells.react.outcome, "unsupported");
  assert.equal(output.cells.vue.outcome, "not-run");
  for (const app of apps) assert.deepEqual(await f.read(`${app}.json`), output.cells[app]);
  assert.deepEqual(output.terminal.resources.map((r) => r.state), ["not-created", "not-created"]);
  assert.equal(output.terminal.signals[0].aborted, true);
});

test("missing Cargo saves all six outcomes and refuses output reuse", async (t) => {
  const f = await fixture(t), out = join(f.root, "run"), args = [...argv.slice(0, -1), out];
  t.mock.method(Evidence.prototype, "source", () => "a".repeat(40));
  t.mock.method(Evidence.prototype, "tool", async () => ({ receipt: { status: null } }));
  const saved = await run(args);
  assert.equal(saved.schema, "client-heavy-native/v4");
  assert.deepEqual(saved, JSON.parse(await readFile(join(out, "result.json"), "utf8")));
  assert.equal(saved.collection.rankingEligible, false);
  assert.equal(saved.readyForLoad, false);
  assert.equal(saved.passed, false);
  for (const app of selectedApps("client-heavy")) {
    assert.equal(saved.cells[app].outcome, "not-run");
    assert.equal(saved.cells[app].qualification, null);
    assert.deepEqual(saved.cells[app].measurements, []);
  }
  const before = sha256(await readFile(join(out, "result.json")));
  await assert.rejects(run(args), /EEXIST/);
  assert.equal(sha256(await readFile(join(out, "result.json"))), before);
});

test("configuration union includes overrides, flags and case variants without values", () => {
  const names = configurationNames({ CARGO_TARGET_X_LINKER: "private", RUSTDOCFLAGS: "private", node_options: "private", LD_PRELOAD: "private", OTHER_SECRET: "private" });
  assert.deepEqual(names, ["CARGO_TARGET_X_LINKER", "LD_PRELOAD", "RUSTDOCFLAGS", "node_options"]);
  assert.ok(!JSON.stringify(names).includes("private"));
});
test("actual Make dep-info closure handles escaped spaces and continuations", () => {
  assert.deepEqual(depInputs(["/target/app: /src/a\\ b.rs \\", " /src/g.rs", "/src/a\\ b.rs:", "# env-dep:UNIT=value", ""].join("\n")), ["/src/a b.rs", "/src/g.rs"]);
  assert.deepEqual(depInputs(String.raw`D:\out\client.d: D:\repo\crates\corten\src\lib.rs src\bin\client.rs`),
    ["D:/repo/crates/corten/src/lib.rs", "src/bin/client.rs"]);
  assert.throws(() => depInputs("not a rule"), /invalid-rust-dep-info/);
});

test("compiler inputs retain raw spelling while resolving relative and parent segments", () => {
  assert.equal(compilerSourcePath("/src", "bench/gen/client.rs"), "bench/gen/client.rs");
  assert.equal(compilerSourcePath("/src", "/src/crates/corten/src/../js/runtime.js"), "crates/corten/js/runtime.js");
  assert.throws(() => compilerSourcePath("/src", "../elsewhere.rs"), /escaped-rust/);
});

test("Cargo root-package dep-info resolves against its compiler working directory", () => {
  assert.equal(compilerSourcePath("/src", "src/bin/client.rs", "/src/bench/browser/gen"), "bench/browser/gen/src/bin/client.rs");
  assert.equal(compilerSourcePath("D:/src", "src/bin/client.rs", "D:/src/bench/browser/gen"), "bench/browser/gen/src/bin/client.rs");
  assert.throws(() => compilerSourcePath("/src", "../../../../escaped.rs", "/src/bench/browser/gen"), /escaped-rust/);
});

test("Cargo metadata retains launcher framing without executing or ignoring extra JSON", () => {
  const metadata = { version: 1, packages: [] }, line = JSON.stringify(metadata);
  assert.deepEqual(cargoMetadata(Buffer.from(`Queue status\n${line}\nLauncher exit 0\n`)), metadata);
  assert.throws(() => cargoMetadata(Buffer.from(`${line}\n${line}\n`)), /invalid-cargo-metadata-output/);
});

test("compiler requires fresh artifacts for the declared generator and framework sources", async (t) => {
  const f = await fixture(t), root = f.root.replaceAll("\\", "/"), gen = root + "/bench/browser/gen";
  const packages = [
    { id: "gen", manifest_path: gen + "/Cargo.toml", targets: [{ name: "client", src_path: gen + "/src/bin/client.rs" }] },
    { id: "framework", name: "corten-run", targets: [{ name: "corten", src_path: root + "/crates/corten/src/lib.rs" }] },
  ];
  const metadata = { stdout: JSON.stringify({ version: 1, resolve: { root: "gen" }, packages }) };
  const artifacts = packages.map((p) => ({ reason: "compiler-artifact", package_id: p.id, target: { ...p.targets[0] },
    fresh: false, filenames: [p.id] }));
  const check = () => collectCompiler(f.out, metadata, [...artifacts, { reason: "build-finished", success: true }]
    .map((m) => JSON.stringify(m)).join("\n"), f.root);
  await f.write("saved/.rustc_info.json", JSON.stringify({ rustc_fingerprint: 1,
    outputs: { version: { success: true, stdout: "rustc 1.100.0\nhost: fixture\nrelease: 1.100.0" } } }));
  await f.write("saved/release/deps/gen.d", "client: src/bin/client.rs");
  await assert.rejects(check(), /missing-artifact-source/);
  await f.write("saved/release/deps/corten.d", "lib: " + packages[1].targets[0].src_path.replaceAll(" ", "\\ "));
  await check();
  await f.write("saved/release/deps/external.d", "macros: ../../../../external/macros.rs");
  await assert.rejects(check(), /escaped-rust-compiler-input/);
  await f.write("saved/release/deps/external.d", "");
  artifacts[0].fresh = true;
  await assert.rejects(check(), /unexpected-compiler-artifact/);
  artifacts[0].fresh = false;
  artifacts[1].target.src_path = "other.rs";
  await assert.rejects(check(), /unexpected-compiler-artifact/);
});
