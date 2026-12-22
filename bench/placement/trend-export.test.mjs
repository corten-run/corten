import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { appendFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { gunzipSync, gzipSync } from "node:zlib";

const kit = dirname(fileURLToPath(import.meta.url));
const fixture = JSON.parse(readFileSync(join(kit, "trend/export-fixture.json")));
const name = "trend-2026-01-02", asset = name + ".tar.gz";
const digest = b => createHash("sha256").update(b).digest("hex");
const extract = (dir, file) => {
  const result = spawnSync("tar", ["-xzf", file], { cwd: dir, encoding: "utf8" });
  assert.equal(result.status, 0, result.stderr);
};

function setup(t, extra = {}) {
  const dir = mkdtempSync(join(tmpdir(), "trend-export-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  for (const [path, data] of Object.entries({
    ...fixture, "run/check-plain/maps/base.map.gz": gzipSync("/root/example/run/map\n"),
    "run/plain-pilot/results/run-id": Buffer.from([0, 255]), ...extra,
  })) {
    const file = join(dir, "original", path);
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, data);
  }
  const cli = (...args) => spawnSync(process.execPath, [join(kit, "trend-export.mjs"), ...args], { cwd: dir, encoding: "utf8" });
  const bundle = cli("--bundle", "original", "private");
  assert.equal(bundle.status, 0, bundle.stderr);
  extract(dir, "private/host.tar.gz");
  const run = (out = "out") => cli("host", out, "--date", "2026-01-02");
  const get = path => readFileSync(join(dir, path), "utf8");
  const refuse = pattern => {
    const result = run();
    assert.equal(result.status, 1);
    assert.match(result.stderr, pattern);
    assert.ok(!existsSync(join(dir, "out")));
  };
  return { dir, get, run, refuse };
}

test("bundle retains bin receipts; export screens both trees and binds the archive to the tag", t => {
  const { dir, get, run } = setup(t);
  const present = p => existsSync(join(dir, p));
  assert.ok(!present("host/run/check-plain/bin/base"));
  assert.ok(!present("host/run/check-plain/target-base"));
  const result = run();
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /gh release create[^]*SHA-256 against[^]*git add -f[^]*git tag -a[^]*git push/);
  const git = "out/git/" + name + "/";
  assert.equal(get(git + "run/check-plain/bin/layout/base-p1.txt"), "layout\n");
  assert.equal(get(git + "run/check-plain/bin/record-base.json"), "{}\n");
  assert.match(get(git + "run/check-plain/build-base.env"), /\[evidence directory\].*\n.*\[checkout\]/);
  assert.match(get(git + "setup.out"), /\[mirror removed\]/);
  assert.equal(get(git + "run/plain-pilot/results/host.txt"), "runs as [account removed]\n");
  const omissions = get(git + "omitted.tsv");
  // A replacement keeps no original digest that would confirm a guess at what was masked.
  assert.match(omissions, /\n-\t-\tsetup\.out\tprivacy: original replaced/);
  assert.ok(!omissions.includes(digest(Buffer.from("Hit:1 https://mirror.example.test/debian\n"))));
  for (const path of ["drive.sh", "run/plain-pilot/results/run-id", "run/check-plain/work/README.md", "run/check-plain/probe/src/main.rs",
    "run/check-plain/bin/base", "run/check-plain/target-base/"]) {
    assert.ok(omissions.includes("\t" + path + "\t"));
    assert.ok(!present("out/export/" + name + "/" + path));
  }
  const hash = digest(readFileSync(join(dir, "out", asset)));
  const tar = gunzipSync(readFileSync(join(dir, "out", asset)));
  const paths = [];
  for (let i = 0; i < tar.length && tar[i];) {
    const field = (at, length) => tar.toString("ascii", i + at, i + at + length).split("\0")[0];
    paths.push(field(345, 155) + "/" + field(0, 100));
    for (const at of [108, 116, 136]) assert.equal(parseInt(field(at, at === 136 ? 12 : 8), 8), 0);
    i += 512 * (1 + Math.ceil(parseInt(field(124, 12), 8) / 512));
  }
  assert.ok(paths.length > 10);
  assert.deepEqual(paths, [...paths].sort());
  for (const draft of [git + "README.md", "out/tag-message.txt", "out/release-body.txt"]) assert.ok(get(draft).includes(hash));
  assert.match(get(git + "README.md"), /placement-trend\/5.*\n/);
  assert.match(get(git + "README.md"), /not read/);
  extract(dir, "out/" + asset);
  const archived = path => readFileSync(join(dir, name, path));
  assert.equal(archived("run/plain-pilot/results/raw-plain.log").toString(), "http://[address removed]:18080/\n");
  assert.equal(gunzipSync(archived("run/check-plain/maps/base.map.gz")).toString(), "[evidence directory]/run/map\n");
  const outside = get(git + "outside.tsv").trimEnd().split("\n").slice(1);
  assert.equal(outside.length, 4);
  for (const row of outside) {
    const [hash, size, path] = row.split("\t");
    assert.equal(digest(archived(path)), hash);
    assert.equal(archived(path).length, Number(size));
    assert.ok(!present(git + path));
  }
  for (const line of get(git + "files.sha256").trimEnd().split("\n")) {
    const [hash, path] = line.split("  ");
    assert.equal(digest(archived(path)), hash);
    if (present(git + path)) assert.equal(digest(readFileSync(join(dir, git, path))), hash);
  }
  assert.equal(run("second").status, 0);
  assert.equal(digest(readFileSync(join(dir, "second", asset))), hash);
  assert.notEqual(run().status, 0);
  assert.ok(present(git + "README.md"));
});

for (const value of ["192.0.2.1", "2001:db8::1", "connect to 2001:db8::1: refused", "<p>2001:db8::1</p>", "[2001:db8::1]:443",
  "/home/operator/run", "user=operator", "host=private", "LOGNAME=operator", "SUDO_USER=operator", "mirror.example.test",
  "C:\\Users\\operator", "\\\\server\\share", "operator@example.test", "runs as operator", '"/root"', "%2Fhome%2Foperator",
  "API_TOKEN=abc", "Authorization: Bearer abc", "02:42:ac:11:00:02", "02-42-ac-11-00-02", "peer:2001:db8::1",
  "ip_2001:db8::1", "%2Froot%2Fexample%2Frun"]) {
  test("a retained answer cannot be rewritten: " + value, t => {
    setup(t, { "run/check-plain/compare/answers/B.body": value }).refuse(/unscreened/);
  });
}

test("a successful substitution cannot hide a second, unknown path in a compressed map", t => {
  setup(t, { "run/check-plain/maps/base.map.gz": gzipSync("127.0.0.1 /tmp/private") }).refuse(/unscreened local path/);
});

test("the .local linker suffix is not permission to expose a hostname", t => {
  setup(t, { "run/plain-pilot/results/run.log": "connected to secret.local" }).refuse(/unscreened account or host/);
});

test("an unrecognized operator file does not become a Git receipt", t => {
  setup(t, { "launch.sh": "operator only" }).refuse(/unexpected top-level file/);
});

// Files the kit writes only when a run goes wrong or differs: an expected answer difference
// (plan.mjs, copied into results/), a side the kit refuses (build.sh) and a draft issue past
// the threshold (trend.mjs). Each is a receipt, not an operator's note.
for (const path of ["run/plain-gated/plan/expect.txt", "run/plain-gated/results/plan/expect.txt",
  "run/previous-head/plain-gated/plan/expect.txt", "run/plain-gated/bin/refused.txt", "run/issue.md"]) {
  test("a receipt the kit writes when a run differs or stops is exported: " + path, t => {
    const { get, run } = setup(t, { [path]: "3c3\n< vary: a\n---\n> vary: b\n" });
    const result = run();
    assert.equal(result.status, 0, result.stderr);
    assert.equal(get("out/git/" + name + "/" + path), "3c3\n< vary: a\n---\n> vary: b\n");
  });
}

// build.sh's second pad, taken with no plan setting when a side has .text aligned beyond 16
// bytes, and run.sh's copies of it into results/.
for (const path of ["run/plain-gated/bin/second-pads.txt", "run/plain-gated/results/second-pads.txt",
  "run/plain-gated/bin/layout/base-p320-map.txt", "run/plain-gated/results/layout/head-p320-map.txt",
  "run/plain-gated/maps/placements.sha256", "run/plain-gated/results/maps/placements.sha256"]) {
  test("a second pad's receipt is exported: " + path, t => {
    const { get, run } = setup(t, { [path]: "base-p320: first pad 320, second pad 16\n" });
    const result = run();
    assert.equal(result.status, 0, result.stderr);
    assert.equal(get("out/git/" + name + "/" + path), "base-p320: first pad 320, second pad 16\n");
  });
}

test("a second pad's placement map is kept with the archive: run/plain-gated/maps/base-p320.map.gz", t => {
  const path = "run/plain-gated/maps/base-p320.map.gz";
  const { get, run } = setup(t, { [path]: gzipSync("base-p320 map\n") });
  const result = run();
  assert.equal(result.status, 0, result.stderr);
  assert.ok(get("out/git/" + name + "/outside.tsv").includes("\t" + path + "\n"));
});

// The names are matched whole: a near miss is an unknown file.
for (const path of ["run/issues.md", "run/plain-gated/bin/refused-head.txt", "run/plain-gated/plan/expectx.txt",
  "run/plain-gated/bin/second-pad.txt", "run/plain-gated/maps/base-p320.map", "run/plain-gated/maps/plan.sha256"]) {
  test("a near miss of a kit receipt's name refuses: " + path, t => {
    setup(t, { [path]: "nothing private\n" }).refuse(/unexpected run file/);
  });
}

test("an unrecognized file under run/ refuses, however plain its text", t => {
  setup(t, { "run/plain-pilot/notes.txt": "nothing private\n" }).refuse(/unexpected run file/);
});

test("the run's own directory refuses wherever it is and whatever its top-level name", t => {
  const env = "CARGO_TARGET_DIR=/data/operator/run/check-plain/target-base\nPLACEMENT_KIT=/data/kit/bench/placement\n";
  const { refuse } = setup(t, { "run/check-plain/build-base.env": env,
    "run/plain-pilot/results/report.json": '{"dir":"/data/operator/run/plain-pilot"}\n',
    "run/check-plain/maps/base.map.gz": gzipSync("/data/operator/run/map\n") });
  refuse(/unscreened machine-local path/);
});

test("quoted public routes in plans and Rust paths in logs are not host data", t => {
  const { run } = setup(t, {
    "run/check-plain/plan/plan.json": '{"path":"/private","also":"/home"}\n',
    "run/plain-pilot/results/run.log": "at core::panicking::panic and std::fmt::write, a:b\n",
    "run/check-plain/maps/head.map": "corten_feed::{closure} corten_feed::* __A0::* ctrl_c::{closure}\n",
  });
  const result = run();
  assert.equal(result.status, 0, result.stderr);
});

test("a wrapper withheld for a local path keeps no digest of it", t => {
  const { get, run } = setup(t, { "drive.sh": "cd /root/example\n" });
  assert.equal(run().status, 0);
  assert.match(get("out/git/" + name + "/omitted.tsv"), /\n-\t-\tdrive\.sh\toperator wrapper[^\n]*machine-local path\n/);
});

test("a source file's Rust path after a generic is not an address", t => {
  const { run } = setup(t, { "run/check-plain/work/src/lib.rs": "fn f<T>() { Vec::<T>::new(); <T>::a(); }\n" });
  const result = run();
  assert.equal(result.status, 0, result.stderr);
});

for (const source of ["crates/corten/src/tests/mcp_apps.rs", "crates/corten/src/tests/time.rs"]) {
  test("a listed test that names a loopback address is withheld, not refused: " + source, t => {
    const path = "run/check-plain/work/" + source, loopback = [127, 0, 0, 1].join(".");
    const { dir, get, run } = setup(t, { [path]: `bind("${loopback}:0")\n` });
    const result = run();
    assert.equal(result.status, 0, result.stderr);
    assert.ok(get("out/git/" + name + "/omitted.tsv").includes("\t" + path + "\tprivacy: source excluded by listed path\n"));
    assert.ok(!existsSync(join(dir, "out/export/" + name + "/" + path)));
  });
}

test("an unlisted source file that serves on loopback is exported as it is", t => {
  const path = "run/check-plain/work/crates/corten/tests/other.rs", text = `bind("${[127, 0, 0, 1].join(".")}:0")\n`;
  const { get, run } = setup(t, { [path]: text });
  const result = run();
  assert.equal(result.status, 0, result.stderr);
  assert.equal(get("out/export/" + name + "/" + path), text);
});

for (const [label, bytes, tail, reason] of [
  ["another address", [203, 0, 113, 7], ":0", /unscreened address/],
  ["another loopback address", [127, 0, 0, 2], ":0", /unscreened address/],
  ["an address that starts as loopback does", [127, 0, 0, 10], ":0", /unscreened address/],
  ["an address that ends as loopback does", [1127, 0, 0, 1], ":0", /unscreened address/],
  ["a longer dotted number", [127, 0, 0, 1, 5], ":0", /unscreened address/],
  ["a host account after loopback", [127, 0, 0, 1], "@mail.example.com", /unscreened account or host/],
]) {
  test(label + " in an unlisted source file still refuses", t => {
    setup(t, { "run/check-plain/work/crates/corten/tests/other.rs": `bind("${bytes.join(".")}${tail}")\n` }).refuse(reason);
  });
}

test("loopback in a receipt that is not edited still refuses", t => {
  setup(t, { "run/plain-pilot/results/report.md": [127, 0, 0, 1].join(".") + "\n" }).refuse(/unscreened address/);
});

test("a UTF-16 receipt is withheld as opaque, not read as text", t => {
  const { get, run } = setup(t, { "run/plain-pilot/results/report.md": Buffer.from("\ufeff/home/operator", "utf16le") });
  const result = run();
  assert.equal(result.status, 0, result.stderr);
  assert.match(get("out/git/" + name + "/omitted.tsv"), /\trun\/plain-pilot\/results\/report\.md\topaque binary file\n/);
});

test("missing, changed, extra and duplicate transfer entries refuse", t => {
  const { dir, get, refuse } = setup(t);
  const path = "host/run/check-plain/bin/record-base.json", file = join(dir, path), saved = get(path);
  rmSync(file);
  refuse(/missing transfer file/);
  writeFileSync(file, "[]\n");
  refuse(/digest or size mismatch/);
  writeFileSync(file, saved);
  const extra = join(dir, "host", "extra");
  writeFileSync(extra, "");
  refuse(/unlisted transfer file/);
  rmSync(extra);
  const manifest = join(dir, "host/host-manifest.tsv"), original = get("host/host-manifest.tsv");
  appendFileSync(manifest, digest("") + "\t0\t../outside.o\n");
  refuse(/unsafe evidence path/);
  writeFileSync(manifest, original + original);
  refuse(/duplicate manifest path/);
});
