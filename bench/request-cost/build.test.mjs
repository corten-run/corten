// node --test bench/request-cost/build.test.mjs
// build.sh with a stand-in for cargo on PATH: what it refuses before it makes anything, and what
// it leaves when a build fails or resolves a version the commit's lock file does not have. Needs
// sh, git and a checkout, and is skipped without them; no test here compiles the probe.
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const kit = dirname(fileURLToPath(import.meta.url));
const git = (/** @type {string[]} */ ...args) => spawnSync("git", args, { cwd: kit, encoding: "utf8" });
const checkout = spawnSync("sh", ["-c", "git rev-parse --show-toplevel"], { cwd: kit }).status === 0;
const skip = !checkout && "needs sh, git and a checkout";
// The stand-in cargo is a shell script on PATH, and build.sh's own tools are a Linux host's.
const builds = checkout && process.platform === "linux";
const skipBuilds = !builds && "needs Linux, sh, git and a checkout";

/**
 * A directory outside the checkout, and `build(directory, asked)`: build.sh for HEAD with a
 * cargo that builds nothing. In the probe's copy it writes a file where the binary would be and
 * adds to the lock file, as cargo does, the probe's own package and those `STAND_IN_ADDS` names
 * ("name version name version"); with `STAND_IN_FAILS` it fails as a build that does not compile.
 */
function standIn() {
  const outside = mkdtempSync(join(tmpdir(), "request-cost-build-"));
  mkdirSync(join(outside, "bin"));
  const cargo = [
    "#!/bin/sh",
    '[ "$1 $2" = "build --release" ] && [ -f Cargo.toml ] && [ -f Cargo.lock ] && [ -d ../work/crates/corten ] || exit 64',
    'mkdir -p "$CARGO_TARGET_DIR/release"',
    'echo "$*" >> "$CARGO_TARGET_DIR/cargo-args"',
    '[ -z "${STAND_IN_FAILS:-}" ] || exit 101',
    'if [ "$*" = "build --release --features own-http1 --message-format=json" ] || [ "$*" = "build --release --features own-http1,strict-pipelining --message-format=json" ]; then',
    '  if [ "${STAND_IN_RESULT:-}" = "" ] || [ "$STAND_IN_RESULT" = plain-success ] || [ "$STAND_IN_RESULT" = json-success ]; then',
    '    if [ "$STAND_IN_RESULT" = plain-success ]; then echo "a macro wrote to stdout"; fi',
    `    echo '{"reason":"build-finished","success":true}'`,
    '    if [ "$STAND_IN_RESULT" = plain-success ]; then echo "another plain line"; fi',
    `    if [ "$STAND_IN_RESULT" = json-success ]; then echo '{"reason":"cache-report","value":1}'; fi`,
    '  else',
    `    if [ "$STAND_IN_RESULT" = json-failure ]; then echo '{"reason":"cache-report","value":1}'; fi`,
    '    if [ "$STAND_IN_RESULT" = plain-failure ]; then echo "an unstructured diagnostic"; fi',
    '    if [ "$STAND_IN_RESULT" = malformed ]; then printf "{\\n"; fi',
    `    sites=$(awk '$0 == "    Ok((app.own_http1(own), own))" { print NR }' src/main.rs)`,
    `    site=$(printf '%s\\n' "$sites" | head -n 1)`,
    `    receiver='corten::App<M>'`,
    `    wording='in the current scope'`,
    `    case "$STAND_IN_RESULT" in`,
    `      wrong-receiver) receiver='OtherApp' ;;`,
    `      wrong-site) site=$(printf '%s\\n' "$sites" | tail -n 1) ;;`,
    `      wrong-wording) wording='in this scope' ;;`,
    `    esac`,
    `    printf '{"reason":"compiler-message","target":{"name":"probe","src_path":"src/main.rs"},"message":{"level":"error","code":{"code":"E0599"},"message":"no method named \`own_http1\` found for struct \`%s\` %s","spans":[{"is_primary":true,"file_name":"src/main.rs","line_start":%s,"line_end":%s,"text":[{"text":"    Ok((app.own_http1(own), own))","highlight_start":13,"highlight_end":22}]}]}}\\n' "$receiver" "$wording" "$site" "$site"`,
    `    if [ "$STAND_IN_RESULT" = extra ]; then echo '{"reason":"compiler-message","target":{"name":"probe","src_path":"src/main.rs"},"message":{"level":"error","code":{"code":"E0308"},"message":"mismatched types","spans":[]}}'; fi`,
    `    if [ "$STAND_IN_RESULT" != incomplete ]; then echo '{"reason":"build-finished","success":false}'; fi`,
    '    if [ "$STAND_IN_RESULT" = other-status ]; then exit 2; fi',
    '    exit 101',
    '  fi',
    'elif [ "${STAND_IN_RESULT:-}" = missing-and-retry-fails ]; then exit 101; fi',
    'printf "#!/bin/sh\\n# a probe built in %s\\n" "$(pwd)" > "$CARGO_TARGET_DIR/release/probe"',
    `printf '%s\\n' 'case "$*" in' '  "0 detect-mode") echo "\${STAND_IN_DEFAULT:-without}" ;;' '  "0 check-mode") if [ "\${STAND_IN_BAD_MODE:-}" = "\${PROBE_OWN_HTTP1:-off}" ]; then echo unknown; elif [ "\${PROBE_OWN_HTTP1:-off}" = 1 ]; then echo native; else echo "\${STAND_IN_DEFAULT:-without}"; fi ;;' '  "0 check-mode --strict-pipelining") [ "\${PROBE_OWN_HTTP1:-off}" = 1 ] && [ -z "\${STAND_IN_BAD_STRICT:-}" ] ;;' '  *) exit 64 ;;' 'esac' >> "$CARGO_TARGET_DIR/release/probe"`,
    'chmod +x "$CARGO_TARGET_DIR/release/probe"',
    "printf '\\n[[package]]\\nname = \"%s\"\\nversion = \"%s\"\\n' request-cost-probe 0.0.0 ${STAND_IN_ADDS:-} >> Cargo.lock",
    "",
  ].join("\n");
  writeFileSync(join(outside, "bin", "cargo"), cargo);
  chmodSync(join(outside, "bin", "cargo"), 0o755);
  const env = { ...process.env, PATH: `${join(outside, "bin")}${delimiter}${process.env.PATH}` };
  const build = (/** @type {string} */ directory, /** @type {Record<string, string>} */ asked = {}, /** @type {string[]} */ ...options) =>
    spawnSync("sh", [join(kit, "build.sh"), "HEAD", directory, ...options], { cwd: kit, env: { ...env, ...asked }, encoding: "utf8" });
  const cost = (/** @type {string} */ directory) =>
    spawnSync("sh", [join(kit, "build-cost.sh"), "HEAD", directory], { cwd: kit, env, encoding: "utf8" });
  return { outside, build, cost, remove: () => rmSync(outside, { recursive: true, force: true }) };
}

test("the probe's page markup keeps its source positions, which are in the page's id", () => {
  const source = readFileSync(join(kit, "probe", "src", "main.rs"), "utf8");
  const positions = source.split("\n").flatMap((line, index) => {
    const column = line.indexOf("html! {");
    return column < 0 ? [] : [[index + 1, column + 1]];
  });
  // Preserve main's markup positions for both builds, including the screen control.
  assert.deepEqual(positions, [[76, 5], [98, 14], [131, 24]]);
});

test("build.sh refuses a directory inside the checkout before it makes or removes anything", { skip }, () => {
  for (const inside of ["not-made", "probe/not-made/deeper"]) {
    const built = spawnSync("sh", ["build.sh", "HEAD", inside], { cwd: kit, encoding: "utf8" });
    assert.equal(built.status, 2, built.stderr);
    assert.match(built.stderr, /is inside the checkout/);
    assert.ok(!existsSync(join(kit, inside.split("/")[0] === "probe" ? "probe/not-made" : "not-made")), `${inside} was made`);
  }
  assert.ok(existsSync(join(kit, "probe", "Cargo.toml")));
});

test("build.sh refuses a directory inside any git repository, whose probe/ it would replace", { skip: skipBuilds }, () => {
  const stand = standIn();
  try {
    const other = join(stand.outside, "other");
    mkdirSync(join(other, "probe"), { recursive: true });
    writeFileSync(join(other, "probe", "kept"), "another checkout's own");
    assert.equal(spawnSync("git", ["init", "-q", other]).status, 0);
    for (const inside of [other, join(other, "not-made", "deeper")]) {
      const built = stand.build(inside);
      assert.equal(built.status, 2, built.stderr);
      assert.match(built.stderr, /is inside a git repository/);
    }
    assert.ok(existsSync(join(other, "probe", "kept")));
    assert.ok(!existsSync(join(other, "not-made")) && !existsSync(join(other, "work")));
  } finally {
    stand.remove();
  }
});

test("build.sh refuses a directory under a .git entry that git itself does not read as a repository", { skip: skipBuilds }, () => {
  const stand = standIn();
  try {
    // As a repository owned by another user is to git: `rev-parse --git-dir` fails in both.
    for (const [name, entry] of /** @type {const} */ ([["emptied", "directory"], ["linked", "file"]])) {
      const other = join(stand.outside, name);
      mkdirSync(join(other, "probe"), { recursive: true });
      writeFileSync(join(other, "probe", "kept"), "another checkout's own");
      if (entry === "directory") mkdirSync(join(other, ".git"));
      else writeFileSync(join(other, ".git"), "gitdir: /nowhere\n");
      assert.notEqual(spawnSync("git", ["-C", other, "rev-parse", "--git-dir"]).status, 0, "git reads it as a repository");
      for (const inside of [other, join(other, "not-made", "deeper")]) {
        const built = stand.build(inside);
        assert.equal(built.status, 2, built.stderr);
        assert.match(built.stderr, /is inside a git repository/);
      }
      assert.ok(existsSync(join(other, "probe", "kept")));
      assert.ok(!existsSync(join(other, "not-made")) && !existsSync(join(other, "work")));
    }
  } finally {
    stand.remove();
  }
});

test("build.sh leaves the probe built against the commit's tree at bin/<commit>, and none when a later build of it fails", { skip: skipBuilds }, () => {
  const stand = standIn();
  try {
    const directory = join(stand.outside, "built");
    const commit = git("rev-parse", "HEAD").stdout.trim();
    const built = stand.build(directory);
    assert.equal(built.status, 0, built.stderr);
    assert.equal(built.stdout, `built ${directory}/bin/${commit} (with own-http1)\n`);
    assert.equal(readFileSync(join(directory, "bin", `${commit}.own-http1`), "utf8"), "with\n");
    assert.match(readFileSync(join(directory, "bin", commit), "utf8"), /^# a probe built in .*\/built\/probe$/m);
    // The commit's tree beside the probe's copy, which has the commit's lock file.
    assert.ok(existsSync(join(directory, "work", "crates", "corten", "Cargo.toml")));
    assert.ok(readFileSync(join(directory, "probe", "Cargo.lock"), "utf8").startsWith(git("show", "HEAD:Cargo.lock").stdout));
    const failed = stand.build(directory, { STAND_IN_FAILS: "1" });
    assert.equal(failed.status, 101, failed.stderr);
    assert.deepEqual([existsSync(join(directory, "bin", commit)), existsSync(join(directory, "bin", `${commit}.own-http1`))], [false, false], "the earlier build's binary or record was left");
    const wrongMode = stand.build(directory, { STAND_IN_BAD_MODE: "1" });
    assert.equal(wrongMode.status, 1, wrongMode.stderr);
    assert.ok(!existsSync(join(directory, "bin", commit)) && !existsSync(join(directory, "bin", `${commit}.own-http1`)));
  } finally {
    stand.remove();
  }
});

test("build.sh builds the probe with its own-http1 feature for a commit whose Corten has App::own_http1, and without it for one that has not", { skip: skipBuilds }, () => {
  const stand = standIn();
  try {
    // A repository of the kit's build.sh and probe and of a Corten that is a file or two, with
    // the method and then without it, as a commit from before it was added has it.
    const repository = join(stand.outside, "repository");
    const app = join(repository, "crates", "corten", "src", "app.rs");
    mkdirSync(dirname(app), { recursive: true });
    const probe = join(repository, "bench", "request-cost", "probe");
    mkdirSync(join(probe, "src"), { recursive: true });
    mkdirSync(join(repository, "docs"));
    for (const file of ["build.sh", "build-output.mjs"]) copyFileSync(join(kit, file), join(repository, "bench", "request-cost", file));
    copyFileSync(join(kit, "probe", "Cargo.toml"), join(probe, "Cargo.toml"));
    // The guarded call can move; an identical call line elsewhere still cannot cause fallback.
    const source = readFileSync(join(kit, "probe", "src", "main.rs"), "utf8");
    writeFileSync(join(probe, "src", "main.rs"), `\n${source}\nfn other(app: App, own: bool) -> Result<(App, bool), Box<dyn std::error::Error>> {\n    Ok((app.own_http1(own), own))\n}\n`);
    for (const file of ["Cargo.toml", "Cargo.lock", "README.md", "docs/design.md", "crates/corten/Cargo.toml"]) writeFileSync(join(repository, file), "");
    const inRepository = (/** @type {string[]} */ ...args) => spawnSync("git", ["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", "-c", "commit.gpgsign=false", ...args], { cwd: repository, encoding: "utf8" });
    assert.equal(inRepository("init", "-q").status, 0);
    const commit = (/** @type {string} */ source) => {
      writeFileSync(app, source);
      assert.equal(inRepository("add", "-A").status, 0);
      assert.equal(inRepository("commit", "-q", "-m", "a commit").status, 0);
      return inRepository("rev-parse", "HEAD").stdout.trim();
    };
    // The earlier search's false negative (formatting) and false positive (a comment).
    const has = commit("impl App {\n    pub fn own_http1 (self, enabled: bool) -> Self { self }\n}\n");
    const lacks = commit("// pub fn own_http1(self, enabled: bool) -> Self was proposed here\n");
    const directory = join(stand.outside, "built");
    const attempts = join(directory, "target", "cargo-args");
    const enabled = "build --release --features own-http1 --message-format=json\n";
    const build = (/** @type {string} */ at, /** @type {string} */ result) => {
      rmSync(attempts, { force: true });
      return spawnSync("sh", [join(repository, "bench", "request-cost", "build.sh"), at, directory], { cwd: repository, env: { ...process.env, STAND_IN_RESULT: result, PATH: `${join(stand.outside, "bin")}${delimiter}${process.env.PATH}` }, encoding: "utf8" });
    };
    for (const [at, result, record, calls] of /** @type {const} */ ([[has, "", "with", enabled], [has, "plain-success", "with", enabled], [has, "json-success", "with", enabled], [lacks, "missing", "without", `${enabled}build --release\n`]])) {
      const built = build(at, result);
      assert.equal(built.status, 0, built.stderr);
      assert.ok(built.stdout.endsWith(`built ${directory}/bin/${at} (${record} own-http1)\n`), built.stdout);
      assert.equal(readFileSync(attempts, "utf8"), calls);
      assert.equal(readFileSync(join(directory, "bin", `${at}.own-http1`), "utf8"), `${record}\n`);
      assert.ok(existsSync(join(directory, "bin", at)));
    }
    for (const result of ["extra", "incomplete", "other-status", "missing-and-retry-fails", "wrong-receiver", "wrong-site", "wrong-wording", "plain-failure", "json-failure", "malformed"]) {
      const built = build(lacks, result);
      assert.equal(built.status, result === "other-status" ? 2 : 101, result);
      assert.equal(readFileSync(attempts, "utf8"), result === "missing-and-retry-fails" ? `${enabled}build --release\n` : enabled, result);
      assert.ok(!existsSync(join(directory, "bin", lacks)) && !existsSync(join(directory, "bin", `${lacks}.own-http1`)), result);
    }
  } finally {
    stand.remove();
  }
});

test("a missing selector requires positive native wire proof, including in strict mode", { skip: skipBuilds }, () => {
  const stand = standIn();
  try {
    const directory = join(stand.outside, "built");
    const commit = git("rev-parse", "HEAD").stdout.trim();
    const binary = join(directory, "bin", commit);
    const requested = { STAND_IN_RESULT: "missing", STAND_IN_DEFAULT: "native" };
    for (const extra of [[], ["--strict-pipelining"]]) {
      const built = stand.build(directory, requested, ...extra);
      assert.equal(built.status, 0, built.stderr);
      assert.equal(readFileSync(`${binary}${extra.length ? "-strict" : ""}.own-http1`, "utf8"), "native\n");
    }
    assert.match(readFileSync(join(directory, "target", "cargo-args"), "utf8"), /--features native-http1,strict-pipelining/);
    for (const mode of ["off", "1"]) {
      const refused = stand.build(directory, { ...requested, STAND_IN_BAD_MODE: mode });
      assert.equal(refused.status, 1, refused.stderr);
      assert.match(refused.stderr, /expected native connection proof, got unknown/);
      assert.ok(!existsSync(binary) && !existsSync(`${binary}.own-http1`));
    }
    for (const bad of ["unknown", ""]) {
      const refused = stand.build(directory, { ...requested, STAND_IN_DEFAULT: bad || "without" }, "--strict-pipelining");
      assert.notEqual(refused.status, 0);
      assert.ok(!existsSync(`${binary}-strict`));
    }
  } finally {
    stand.remove();
  }
});

test("a strict build uses its own files, checks behavior, and never retries without the feature", { skip: skipBuilds }, () => {
  const stand = standIn();
  try {
    const directory = join(stand.outside, "built");
    const commit = git("rev-parse", "HEAD").stdout.trim();
    const stock = join(directory, "bin", commit);
    const strict = `${stock}-strict`;
    const attempts = join(directory, "target", "cargo-args");
    const option = "--strict-pipelining";
    const enabled = "build --release --features own-http1,strict-pipelining --message-format=json\n";
    const invalid = stand.build(directory, {}, "--unknown");
    assert.equal(invalid.status, 2, invalid.stderr);
    assert.match(invalid.stderr, /usage: .*\[--strict-pipelining\]/);
    assert.equal(existsSync(directory), false);
    assert.equal(stand.build(directory).status, 0);
    const standardBytes = readFileSync(stock);
    rmSync(attempts);
    const built = stand.build(directory, {}, option);
    assert.equal(built.status, 0, built.stderr);
    assert.equal(built.stdout, `built ${strict} (with own-http1)\n`);
    assert.equal(readFileSync(attempts, "utf8"), enabled);
    assert.equal(readFileSync(`${strict}.own-http1`, "utf8"), "with\n");
    assert.ok(existsSync(strict));

    for (const [setting, value, status] of /** @type {const} */ ([["STAND_IN_BAD_STRICT", "1", 1], ["STAND_IN_RESULT", "extra", 101]])) {
      rmSync(attempts);
      const failed = stand.build(directory, { [setting]: value }, option);
      assert.equal(failed.status, status, failed.stderr);
      if (status === 101) assert.match(failed.stderr, /App::strict_pipelining.*not retrying/);
      assert.equal(readFileSync(attempts, "utf8"), enabled);
      assert.ok(!existsSync(strict) && !existsSync(`${strict}.own-http1`));
      assert.deepEqual(readFileSync(stock), standardBytes);
      assert.equal(readFileSync(`${stock}.own-http1`, "utf8"), "with\n");
    }
  } finally {
    stand.remove();
  }
});

test("build.sh fails, and leaves no binary, when the build's lock file has a version the commit's has not", { skip: skipBuilds }, () => {
  const stand = standIn();
  try {
    const directory = join(stand.outside, "built");
    const commit = git("rev-parse", "HEAD").stdout.trim();
    const [, name, version] = /** @type {RegExpExecArray} */ (/^name = "(.+)"\nversion = "(.+)"$/m.exec(git("show", "HEAD:Cargo.lock").stdout));
    // A crate the commit's lock file has, at its version, is none.
    const same = stand.build(directory, { STAND_IN_ADDS: `${name} ${version}` });
    assert.equal(same.status, 0, same.stderr);
    // Another crate, another version of one it has, and a crate named as the probe's own begins.
    for (const adds of ["not-in-the-lock 1.2.3", `${name} 999.0.0`, "request-cost-probe-too 0.0.0"]) {
      const built = stand.build(directory, { STAND_IN_ADDS: adds });
      assert.equal(built.status, 1, `${adds}: ${built.stderr}`);
      assert.ok(built.stderr.includes(`built with versions the commit's Cargo.lock does not have:\n${adds}\n`), built.stderr);
      assert.ok(!existsSync(join(directory, "bin", commit)), `${adds}: a binary was left`);
    }
  } finally {
    stand.remove();
  }
});

test("build-cost.sh prints a cold build's seconds and the binary's bytes, and refuses a directory that has a target", { skip: skipBuilds }, () => {
  const stand = standIn();
  try {
    const directory = join(stand.outside, "cold");
    const built = stand.cost(directory);
    assert.equal(built.status, 0, built.stderr);
    const commit = git("rev-parse", "HEAD").stdout.trim();
    const { seconds, ...rest } = JSON.parse(built.stdout);
    assert.deepEqual(rest, { kind: "build", commit, bytes: readFileSync(join(directory, "bin", commit)).length });
    assert.ok(Number.isInteger(seconds) && seconds >= 0, built.stdout);
    assert.equal(built.stdout.split("\n").length, 2, "one line, and build.sh's own on stderr");
    assert.match(built.stderr, /^built /m);
    // The first build left a target: a second in the same directory would not be cold.
    const again = stand.cost(directory);
    assert.equal(again.status, 2, again.stderr);
    assert.match(again.stderr, /target exists: a cold build starts without one/);
    assert.equal(again.stdout, "");
    assert.ok(existsSync(join(directory, "bin", commit)), "the refusal removed the binary");
  } finally {
    stand.remove();
  }
});