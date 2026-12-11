import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fleetPlan, remoteFiles, reservation, supervisorBootstrap, upstreamImages } from "./cloud-contract.mjs";
import { controllerState } from "./cloud-options.mjs";
import { remoteFiles as uploadedFiles } from "./cloud-remote.mjs";
import { groupNames } from "./registry.mjs";
import { guardianSha256, savedGuardianSource } from "./cloud-control-runtime.mjs";

const previousGuardianSha256 = "bef1442e38eac8fa4b65d503a7d334ca2a005559a44e8cd49801cbf6a25e0924";

const state = reservation({ round: "r21", commit: "a".repeat(40), token: "0123456789abcdef" });
function savedBootstrap(offlineHandoff = false, stagedPlacement = true) {
  const round = "r154", commit = "c62fc7b4d52fe0e558af66f7786aad887e4120b7", group = "mixed-production";
  const token = "a123456789abcdef", createdAt = "2026-11-26T00:00:00.000Z";
  const provider = { accountId: "user:account", context: "context" };
  const single = { group, indexSha256: "0".repeat(64), checkout: "/local/controller", ...(offlineHandoff ? { offlineHandoff } : {}) };
  const tokens = stagedPlacement ? { [group]: token }
    : Object.fromEntries(groupNames.map((name, i) => [name, name === group ? token : String(i + 1).padStart(16, "0")]));
  const fleet = fleetPlan({ round, commit, token: state.token, tokens, provider, sshKey: "1" }, createdAt, undefined,
    { stagedPlacement, ...(stagedPlacement ? { single } : {}) });
  return { ...reservation({ round, commit, token, group, fleet }, createdAt), provider, fullGroupQualified: false,
    benchPackage: true, gitSource: true, trixieUpstream: true, skipHostChromium: true, quietBootstrap: "prelogin",
    control: { schema: "benchmark-control-ledger/v1", helperSha256: previousGuardianSha256, ledger: [], sealed: [],
      ...(offlineHandoff ? {} : { monitor: { schema: "benchmark-supervised-control/v1", id: "2".repeat(32), phase: "pending" } }) } };
}

const aptStage = "bootstrap_stage=package-prerequisites\n";
const packageInstall = "timeout 900 apt-get install -y -qq gnupg curl ca-certificates build-essential\n";
const oldIndexUpdate = "timeout 900 apt-get update -qq\n";
const initialUpdate = (job) => job.slice(job.indexOf(aptStage) + aptStage.length, job.indexOf(packageInstall));

test("the uploaded Noble job verifies the effective security mirror before update", {
  skip: process.platform !== "linux" || !existsSync("/usr/bin/apt-get"),
}, async (t) => {
  const old = "http://security.ubuntu.com/ubuntu/";
  const mirror = "https://azure.archive.ubuntu.com/ubuntu/";
  const archive = "http://archive.ubuntu.com/ubuntu/";
  const suites = ["noble", "noble-updates", "noble-backports"];
  const stanza = (uri, suite) => `Types: deb\nURIs: ${uri}\nSuites: ${suite}\nComponents: main universe restricted multiverse\nSigned-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg\n`;
  for (const mode of ["standard", "already selected", "conflicting source", "combined suites", "missing source", "unsafe stanza"]) await t.test(mode, (t) => {
    const cwd = mkdtempSync(join(tmpdir(), "bootstrap-apt-source-"));
    t.after(() => rmSync(cwd, { recursive: true, force: true }));
    mkdirSync(join(cwd, "parts"));
    const sources = join(cwd, "parts", "ubuntu.sources");
    const regular = stanza(archive, suites.join(" "));
    const security = mode === "missing source" ? "" : stanza(mode === "already selected" ? mirror : old,
      mode === "combined suites" ? "noble-security noble" : "noble-security");
    const source = regular + "\n# security updates\n" + security + (mode === "unsafe stanza" ? "Trusted: yes\n" : "");
    writeFileSync(sources, source);
    if (mode === "conflicting source") writeFileSync(join(cwd, "parts", "old.list"),
      `deb [signed-by=/usr/share/keyrings/ubuntu-archive-keyring.gpg] ${old} noble-security main\n`);
    const config = join(cwd, "apt.conf");
    writeFileSync(config, `Dir::Etc::sourcelist "/dev/null";\nDir::Etc::sourceparts "${join(cwd, "parts")}";\n`);
    // Only the source probe uses real APT. Never let this fixture download or install.
    writeFileSync(join(cwd, "apt-get"), String.raw`#!/bin/bash
set -eu
if [[ "$*" == "--print-uris update" ]]; then
  /usr/bin/apt-get "$@" > targets
  cat targets
else
  test "$*" = "-o Acquire::http::Timeout=10 -o Acquire::https::Timeout=10 -o Acquire::Retries=0 update -qq --error-on=any"
  echo update >> updates
fi
`, { mode: 0o700 });
    const saved = { ...savedBootstrap(), boundedBootstrapApt: true, nobleSecurityMirror: true };
    const command = initialUpdate(uploadedFiles(saved)["job.sh"]).replace("/etc/apt/sources.list.d/ubuntu.sources", sources);
    const run = spawnSync("/bin/bash", ["--norc", "-Eeuo", "pipefail", "-c", command], {
      cwd, env: { PATH: cwd + ":/usr/bin:/bin", APT_CONFIG: config }, encoding: "utf8", timeout: 10_000,
    });
    assert.ifError(run.error);
    const accepts = mode === "standard" || mode === "already selected";
    assert.equal(run.status, accepts ? 0 : 1, run.stderr);
    assert.match(accepts ? run.stdout : run.stderr, new RegExp(`^bootstrap: step=apt-security-source outcome=${accepts ? "ok" : "failed"}$`, "m"));
    assert.equal(existsSync(join(cwd, "updates")), accepts, "only the verified target can reach update");
    if (["missing source", "combined suites", "unsafe stanza"].includes(mode)) {
      assert.equal(readFileSync(sources, "utf8"), source);
      assert.equal(existsSync(join(cwd, "targets")), false);
      return;
    }
    assert.equal(readFileSync(sources, "utf8"), source.replace(old, mirror), "only the security URI may change");
    const targets = readFileSync(join(cwd, "targets"), "utf8");
    const resolved = [...targets.matchAll(/^'([^']+\/InRelease)'/gm)].map((match) => match[1]).sort();
    const expected = [...suites.map((suite) => archive + "dists/" + suite + "/InRelease"), mirror + "dists/noble-security/InRelease"];
    if (mode === "conflicting source") expected.push(old + "dists/noble-security/InRelease");
    assert.deepEqual(resolved, expected.sort());
    if (accepts) assert.equal(readFileSync(join(cwd, "updates"), "utf8"), "update\n");
  });
});

test("the shipped older guardian regenerates exact bytes and a fresh guardian has a distinct binding", () => {
  const old = savedBootstrap(), fresh = { ...old, control: { ...old.control, helperSha256: guardianSha256 } };
  assert.equal(createHash("sha256").update(savedGuardianSource(previousGuardianSha256)).digest("hex"), previousGuardianSha256);
  assert.notEqual(guardianSha256, previousGuardianSha256);
  assert.notEqual(uploadedFiles(old)["job.sh"], uploadedFiles(fresh)["job.sh"]);
  assert.notEqual(uploadedFiles(old)["pack.sh"], uploadedFiles(fresh)["pack.sh"]);
  assert.equal(uploadedFiles(old)[old.unit], uploadedFiles(fresh)[old.unit]);
  assert.throws(() => uploadedFiles({ ...old, control: { ...old.control, helperSha256: "1".repeat(64) } }), /unknown saved control source/);
});

test("the saved APT marker changes only the first update, not unmarked job, packer or unit bytes", () => {
  // Synthetic monitored and offline reservations generated at 0cd9e3bea before adding the marker.
  const pinned = [
    ["974a4e45543896e233f617427868232e11e4b4c5c9439f2261e87c1c9f7c76ef", "b35625e84f7bb2d7f6b54d09fcce1ea75a5256499093f29760839316b29acf0b", "e7c96e6a7ba149d0e36ca533614835b48c6455f29d1e6ec43ab70ad75804253f"],
    ["7cc97e65ef866d322199c5ebf97b2716fd5c869f51ec817186743946ee0e205c", "4dfee0d9f2e6d3ddf9a27f186d8b57b5910a51d59ff4af0abe8f4e7741efa65e", "8f720a01d90c302ee53118d0de4b0354cfd06cafb67f184e1ecf072d46232404"],
  ];
  for (const offlineHandoff of [false, true]) {
    const saved = savedBootstrap(offlineHandoff), legacy = uploadedFiles(saved);
    const marked = JSON.parse(JSON.stringify({ ...saved, boundedBootstrapApt: true }));
    const files = uploadedFiles(controllerState(marked, marked.round));
    assert.deepEqual(Object.values(legacy).map((bytes) => createHash("sha256").update(bytes).digest("hex")), pinned[Number(offlineHandoff)]);
    assert.equal(legacy["job.sh"].split("\n")[101], oldIndexUpdate.trimEnd());
    assert.equal(initialUpdate(legacy["job.sh"]), oldIndexUpdate);
    assert.deepEqual(uploadedFiles({ __proto__: { boundedBootstrapApt: true }, ...saved }), legacy);
    assert.notEqual(initialUpdate(files["job.sh"]), oldIndexUpdate);
    assert.equal(files["job.sh"].replace(initialUpdate(files["job.sh"]), oldIndexUpdate), legacy["job.sh"]);
    assert.equal(files["pack.sh"], legacy["pack.sh"]);
    assert.equal(files[saved.unit], legacy[saved.unit]);
    const creating = { ...marked, status: "creating", createIntentAt: "2026-11-26T00:01:00.000Z" };
    assert.deepEqual(uploadedFiles(controllerState(creating, creating.round)), files);
  }
});

test("only true on a controlled prelogin v5 reservation selects the bounded APT update", () => {
  const saved = savedBootstrap();
  for (const boundedBootstrapApt of [false, null, undefined, "true", 1])
    assert.throws(() => uploadedFiles({ ...saved, boundedBootstrapApt }), /bounded bootstrap APT/);
  for (const ineligible of [state, savedBootstrap(false, false), { ...saved, quietBootstrap: "after-start" },
    { ...savedBootstrap(true), control: undefined }])
    assert.throws(() => uploadedFiles({ ...ineligible, boundedBootstrapApt: true }), /bounded bootstrap APT/);
});

test("Noble mirror marker is true-only and does not change earlier bounded APT job, packer or unit bytes", () => {
  // Both profiles already saved boundedBootstrapApt before this independent marker existed.
  const pinned = [
    ["cf68c7194ff410e0e5129f7219f23840fb555c0dbb12339a6e25178f6e51c83a", "b35625e84f7bb2d7f6b54d09fcce1ea75a5256499093f29760839316b29acf0b", "e7c96e6a7ba149d0e36ca533614835b48c6455f29d1e6ec43ab70ad75804253f"],
    ["4f421bc19c7fffd98a141ea1bc6ab2d62195dcc63cc02f6fb939d52a8466257e", "4dfee0d9f2e6d3ddf9a27f186d8b57b5910a51d59ff4af0abe8f4e7741efa65e", "8f720a01d90c302ee53118d0de4b0354cfd06cafb67f184e1ecf072d46232404"],
  ];
  for (const offline of [false, true]) {
    const saved = { ...savedBootstrap(offline), boundedBootstrapApt: true };
    const before = uploadedFiles(controllerState(saved, saved.round));
    assert.deepEqual(Object.values(before).map((bytes) => createHash("sha256").update(bytes).digest("hex")), pinned[Number(offline)]);
    assert.deepEqual(uploadedFiles({ __proto__: { nobleSecurityMirror: true }, ...saved }), before);
    const marked = JSON.parse(JSON.stringify({ ...saved, nobleSecurityMirror: true }));
    if (offline) {
      assert.throws(() => controllerState(marked, marked.round), /Noble security mirror/);
      continue;
    }
    const after = uploadedFiles(controllerState(marked, marked.round));
    assert.match(after["job.sh"], /^configure_noble_security_source\(\) \{/m);
    const start = after["job.sh"].indexOf("configure_noble_security_source() {");
    const end = after["job.sh"].indexOf("run_index_update_attempt() {");
    assert.ok(start >= 0 && end > start);
    assert.deepEqual({ ...after, "job.sh": after["job.sh"].slice(0, start) + after["job.sh"].slice(end) }, before);
    for (const nobleSecurityMirror of [false, null, undefined, "true", 1])
      assert.throws(() => controllerState({ ...saved, nobleSecurityMirror }, saved.round), /Noble security mirror/);
    assert.throws(() => uploadedFiles({ ...savedBootstrap(), nobleSecurityMirror: true }), /Noble security mirror/);
  }
});

test("saved needrestart suspension affects only the bootstrap environment", () => {
  const suspend = "export NEEDRESTART_SUSPEND=1\n", restore = "unset NEEDRESTART_SUSPEND\n";
  for (const offlineHandoff of [false, true]) {
    const saved = { ...savedBootstrap(offlineHandoff), boundedBootstrapApt: true,
      ...(offlineHandoff ? {} : { nobleSecurityMirror: true }) };
    const before = uploadedFiles(controllerState(saved, saved.round));
    if (!offlineHandoff) {
      // The monitored Noble job generated on main before the suspension marker.
      assert.equal(createHash("sha256").update(before["job.sh"]).digest("hex"),
        "f7ee73b3f714689cd3dfc6609e665d44d26915915f5e6c0db1067bf5c439d7da");
    }
    assert.deepEqual(uploadedFiles({ __proto__: { suspendBootstrapNeedrestart: true }, ...saved }), before);
    const marked = JSON.parse(JSON.stringify({ ...saved, suspendBootstrapNeedrestart: true }));
    const after = uploadedFiles(controllerState(marked, marked.round));
    const job = after["job.sh"];
    assert.ok(job.indexOf(suspend) >= 0 && job.indexOf(suspend) < job.indexOf("apt-get "));
    assert.ok(job.indexOf(restore) > job.indexOf("apt-get install -y -qq nodejs"));
    assert.match(job, /^unset NEEDRESTART_SUSPEND\nbootstrap_stage=upstream-image$/m);
    assert.deepEqual({ ...after, "job.sh": job.replace(suspend, "").replace(restore, "") }, before);
  }
  const saved = { ...savedBootstrap(), boundedBootstrapApt: true };
  for (const suspendBootstrapNeedrestart of [false, null, undefined, "true", 1])
    assert.throws(() => controllerState({ ...saved, suspendBootstrapNeedrestart }, saved.round), /needrestart suspension/);
  assert.throws(() => uploadedFiles({ ...savedBootstrap(), suspendBootstrapNeedrestart: true }), /needrestart suspension/);
});

test("bootstrap passes needrestart suspension to APT, including the Git build dependencies", {
  skip: process.platform !== "linux",
}, (t) => {
  const cwd = mkdtempSync(join(tmpdir(), "bootstrap-needrestart-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  writeFileSync(join(cwd, "apt-get"), `#!/bin/bash
test "\${NEEDRESTART_SUSPEND:-}" = 1 || exit 91
printf '%s\\n' "$*" >> calls
`, { mode: 0o700 });
  const saved = { ...savedBootstrap(true), boundedBootstrapApt: true, suspendBootstrapNeedrestart: true };
  const job = uploadedFiles(saved)["job.sh"];
  const start = job.indexOf("export DEBIAN_FRONTEND=noninteractive\n");
  const end = job.indexOf("\nexport PATH=/usr/local/sbin:", job.indexOf("bootstrap_stage=git-install\n"));
  assert.ok(start >= 0 && end > start);
  const preflight = 'test "$(command -v apt-get)" = "$PWD/apt-get" && test -x "$PWD/apt-get" || exit 92\n';
  const run = spawnSync("/bin/bash", ["--norc", "-Eeuo", "pipefail", "-c", preflight + job.slice(start, end)], {
    cwd, env: { PATH: cwd + ":/usr/bin:/bin" }, encoding: "utf8", timeout: 5000,
  });
  assert.ifError(run.error);
  assert.equal(run.status, 0, run.stdout + run.stderr);
  const calls = readFileSync(join(cwd, "calls"), "utf8").trimEnd().split("\n");
  assert.equal(calls.length, 3);
  assert.match(calls[0], /update -qq --error-on=any$/);
  assert.match(calls[1], /install -y -qq gnupg/);
  assert.match(calls[2], /install -y -qq .* libssl-dev /);
});

test("the uploaded APT step bounds retries and stops helpers before retry or install", { skip: process.platform !== "linux" }, (t) => {
  const cwd = mkdtempSync(join(tmpdir(), "bootstrap-apt-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  const command = initialUpdate(uploadedFiles({ ...savedBootstrap(), boundedBootstrapApt: true })["job.sh"]);
  writeFileSync(join(cwd, "timeout"), String.raw`#!/bin/bash
set -eu
foreground=
if [[ "$1" = --foreground ]]; then foreground=$1; shift; fi
test "$1 $2 $3" = "-k 5 60"
case "$MODE" in
  hang|ignore-term|orphan-*) shift 3; exec /usr/bin/timeout $foreground -k 0.2 0.4 "$@" ;;
esac
exec /usr/bin/timeout $foreground "$@"
`, { mode: 0o700 });
  writeFileSync(join(cwd, "apt-get"), String.raw`#!/bin/bash
set -eu
echo update >> "$MODE"
if [[ "$MODE" = partial && " $* " != *" --error-on=any "* ]]; then exit 0; fi
test "$*" = "-o Acquire::http::Timeout=10 -o Acquire::https::Timeout=10 -o Acquire::Retries=0 update -qq --error-on=any"
case "$MODE" in
  hang) exec /bin/sleep 10 ;;
  ignore-term) trap '' TERM; exec /bin/sleep 10 ;;
  orphan-*)
    attempt=$(/usr/bin/wc -l < "$MODE")
    if (( attempt == 2 )); then
      read -r first _ < "$MODE.orphan.1"
      if [[ -e "/proc/$first/stat" ]] && read -r _ _ phase _ < "/proc/$first/stat"; then
        case "$phase" in Z|X) ;; *) echo first-helper-overlapped-retry >&2; exit 91 ;; esac
      fi
      [[ "$MODE" != orphan-then-ok ]] || exit 0
    fi
    (
      trap '' TERM
      IFS= read -r self < "/proc/$BASHPID/stat"
      printf '%s\n' "$self" > "$MODE.orphan.$attempt"
      /bin/sleep 3
    ) </dev/null >/dev/null 2>&1 &
    trap 'exit 143' TERM
    wait "$!"
    exit 92
    ;;
  settles-after-check|unconfirmed|zombie-thread)
    /bin/ps -o sid= -p "$$" > "$MODE.session"
    exit 0
    ;;
  held-lock)
    (
      /usr/bin/flock -x 9
      for unused in {1..64}; do /bin/sleep 3 & done
    ) 9>"$MODE.lock"
    exit 0
    ;;
esac
if test "$MODE" = ok || { test "$MODE" = transient && test "$(/usr/bin/wc -l < "$MODE")" = 2; }; then exit 0; fi
printf '%s\n' 'https://example.invalid/private-index-canary' >&2
exit 100
`, { mode: 0o700 });
  writeFileSync(join(cwd, "ps"), String.raw`#!/bin/bash
set -eu
case "$MODE" in
  zombie-thread)
    echo check >> "$MODE.checked"
    read -r sid < "$MODE.session"
    printf '%s Zl\n' "$sid"
    if [[ "$1" = -eL ]]; then printf '%s Sl\n' "$sid"; fi
    exit 0
    ;;
  settles-after-check|unconfirmed)
    if [[ "$MODE" = unconfirmed || ! -e "$MODE.checked" ]]; then
      echo check >> "$MODE.checked"
      read -r sid < "$MODE.session"
      printf '%s S\n' "$sid"
      exit 0
    fi
    echo check >> "$MODE.checked"
    ;;
esac
exec /bin/ps "$@"
`, { mode: 0o700 });
  for (const [mode, status, outcomes] of [
    ["ok", 0, ["started", "ok"]],
    ["transient", 0, ["started", "failed", "started", "ok"]],
    ["partial", 100, ["started", "failed", "started", "failed"]],
    ["hang", 124, ["started", "timeout", "started", "timeout"]],
    ["ignore-term", 137, ["started", "killed", "started", "killed"]],
    ["orphan-then-ok", 0, ["started", "timeout", "started", "ok"]],
    ["orphan-twice", 124, ["started", "timeout", "started", "timeout"]],
    ["settles-after-check", 0, ["started", "ok"]],
    ["unconfirmed", 125, ["started", "unconfirmed"]],
    ["zombie-thread", 125, ["started", "unconfirmed"]],
    ["held-lock", 0, ["started", "ok"]],
  ]) {
    const install = mode === "held-lock" ? '/usr/bin/flock --exclusive --nonblock "$MODE.lock" /bin/true\n' : "";
    const r = spawnSync("/bin/bash", ["--norc", "-Eeuo", "pipefail", "-c", command + install + "echo install-reached"], {
      cwd, env: { PATH: cwd + ":/usr/bin:/bin", MODE: mode }, encoding: "utf8", timeout: 5000,
    });
    assert.ifError(r.error);
    assert.equal(r.status, status, mode + ": " + r.stderr);
    assert.equal(readFileSync(join(cwd, mode), "utf8"), "update\n".repeat(outcomes.length / 2));
    assert.deepEqual(`${r.stdout}${r.stderr}`.split("\n").filter((line) => line.startsWith("bootstrap:")),
      outcomes.map((outcome, i) => `bootstrap: step=apt-index-update attempt=${1 + (i >> 1)} outcome=${outcome}`));
    assert.equal(r.stdout.includes("install-reached"), status === 0);
    assert.doesNotMatch(r.stderr, /setsid:/);
    assert.equal(r.stderr.includes("https://example.invalid/private-index-canary"), mode === "transient" || mode === "partial");
    if (["settles-after-check", "unconfirmed", "zombie-thread"].includes(mode))
      assert.equal(readFileSync(join(cwd, mode + ".checked"), "utf8"), "check\n".repeat(mode === "settles-after-check" ? 2 : 5));
    if (mode.startsWith("orphan-")) {
      for (const attempt of mode === "orphan-twice" ? [1, 2] : [1]) {
        const original = readFileSync(join(cwd, `${mode}.orphan.${attempt}`), "utf8");
        const pid = original.split(" ", 1)[0];
        function statFields(stat) { return stat.slice(stat.lastIndexOf(") ") + 2).split(" "); }
        let live;
        try { live = statFields(readFileSync(`/proc/${pid}/stat`, "utf8")); }
        catch (error) { if (error.code !== "ENOENT" && error.code !== "ESRCH") throw error; }
        assert.ok(!live || live[19] !== statFields(original)[19] || ["Z", "X"].includes(live[0]), "APT left a live helper");
      }
    }
  }
});

test("bootstrap prepares upstream stable Git and proves required immutable-query flags before clone", () => {
  const job = remoteFiles(state)["job.sh"], clone = job.indexOf("git clone");
  const ppa = job.indexOf("install -d -m 0755 /etc/apt/keyrings");
  const capability = job.indexOf("git --no-replace-objects --no-lazy-fetch --version");
  assert.ok(ppa >= 0 && capability > ppa && clone > capability);
  assert.match(job.slice(ppa, capability), /apt-get update -qq[\s\S]*apt-get install -y -qq git/);
  assert.match(job.slice(0, ppa), /apt-get install -y -qq[^\n]*gnupg/);
  assert.match(job.slice(ppa, capability), /signed-by=\/etc\/apt\/keyrings\/corten-git-ppa.asc/);
  assert.match(job.slice(ppa, capability), /test .* = F911AB184317630C59970973E363C90F8F1B6217/);
  assert.ok(!job.includes("timeout 900 add-apt-repository"));
  assert.match(job, /git --no-replace-objects --no-lazy-fetch --version >> \/bench\/host\.txt/);
  assert.match(execFileSync("git", ["--no-replace-objects", "--no-lazy-fetch", "--version"],
    { encoding: "utf8", windowsHide: true, timeout: 10000, env: { ...process.env, GIT_NO_REPLACE_OBJECTS: "1", GIT_NO_LAZY_FETCH: "1" } }), /^git version /);
});
test("bootstrap prepares the actual client dependency roots and Node 26 before the fixed entry", () => {
  // A launch records the bench package; states saved before it keep their uploaded bytes.
  const job = remoteFiles({ ...state, benchPackage: true })["job.sh"];
  assert.ok(!remoteFiles(state)["job.sh"].includes("npm --prefix bench ci"));
  assert.match(job, /nodesource.com\/setup_26\.x/);
  const root = job.indexOf("npm ci --no-audit --no-fund");
  // The harness's classic compiler is the bench package's, not the root's.
  const bench = job.indexOf("npm --prefix bench ci --no-audit --no-fund");
  const browser = job.indexOf("npm --prefix bench/browser ci --no-audit --no-fund");
  const entry = job.indexOf("node bench/workloads/isolated/campaign-entry.mjs");
  assert.ok(root >= 0 && bench > root && browser > bench && entry > browser);
  assert.ok(job.includes("\ntimeout 900 docker pull node:26.13.1-bookworm-slim@sha256:5df79989ed685e09f0a98019db4cebfb22fb9df1a53c0161664a011f7ff6b0f1\n"));
  assert.ok(!job.includes("setup_24.x"));
  assert.ok(job.includes('node -e \'if (process.versions.node.split(".")[0] !== "26") process.exit(1)\''));
});

test("new dedicated jobs omit the host Chromium install only when their workload does not need it", () => {
  const createdAt = "2026-11-26T00:00:00.000Z";
  const savedGroup = (group) => {
    const provider = { accountId: "user:account", context: "context" };
    const { round, commit } = state, token = "a123456789abcdef";
    const fleet = fleetPlan({ round, commit, token: state.token, tokens: { [group]: token }, provider, sshKey: "1" },
      createdAt, undefined, { stagedPlacement: true, single: { group, indexSha256: "0".repeat(64), checkout: "/local/controller" } });
    return { ...reservation({ round, commit, token, group, fleet }, createdAt), provider, fullGroupQualified: false };
  };
  const install = "bootstrap_stage=browser-install\ntimeout 900 npx --no-install playwright install --with-deps chromium\n";
  const hostBrowserGroups = ["client-heavy", "fullstack-browser", "live-delivery", "recoverable-live"];
  for (const group of groupNames) {
    const saved = savedGroup(group), before = uploadedFiles(saved), marked = { ...saved, skipHostChromium: true };
    assert.ok(before["job.sh"].includes(install), group + ": unmarked saved jobs keep the host install");
    if (hostBrowserGroups.includes(group)) {
      assert.throws(() => uploadedFiles(marked), /host Chromium skip marker/);
      continue;
    }
    const after = uploadedFiles(marked);
    assert.ok(after["job.sh"] === before["job.sh"].replace(install, ""), group + ": only the unused host install is removed");
    assert.equal(after["pack.sh"], before["pack.sh"]);
    assert.equal(after[saved.unit], before[saved.unit]);
    assert.equal(controllerState(marked, marked.round), marked);
  }
  assert.ok(uploadedFiles(state)["job.sh"].includes(install));
  assert.throws(() => uploadedFiles({ ...state, skipHostChromium: true }), /host Chromium skip marker/);
  for (const skipHostChromium of [false, "true", null])
    assert.throws(() => uploadedFiles({ ...savedGroup("hardening"), skipHostChromium }), /host Chromium skip marker/);
});

// Saved reservations without the Debian 13 marker regenerate the bytes they uploaded. These are the
// production wrapper's outputs for two unmarked shapes at be1192a7b, the commit before the marker.
const uploadedBefore = [
  [{}, { "job.sh": "fc62ed21c097fc20dc31ad78d9ab5443a3d22e7dcfa488e585891f8fcdc4a87f" }],
  [{ benchPackage: true, gitSource: true }, { "job.sh": "3424e7b180d59a488d39ee0d630df04036f1951de5eb30d63c6032336ad8770f" }],
];
const uploadedPack = "7c7f461a02557b1670385ab0f0c0632ca7f8e2738797a3d7c77673b8218be041";
const uploadedUnit = "a711ea9c145f36721052581abb489ca389a54c55f601e902aa7351d821d0fc8a";
test("a new reservation pulls the native Debian 13 upstream image; a saved one keeps its Debian 12 bytes", () => {
  const saved = reservation({ round: "r21", commit: "a".repeat(40), token: "0123456789abcdef" }, "2026-11-01T00:00:00.000Z");
  const sha256 = (text) => createHash("sha256").update(text).digest("hex");
  const native = readFileSync(new URL("../fullstack-browser/run.mjs", import.meta.url), "utf8");
  const image = native.match(/node:26\.[0-9.]+-[a-z]+-slim@sha256:[a-f0-9]{64}/)?.[0];
  assert.equal(image, upstreamImages.trixie, "native browser runner uses the Debian 13 image");
  for (const [markers, before] of uploadedBefore) {
    const legacy = uploadedFiles({ ...saved, ...markers }), marked = uploadedFiles({ ...saved, ...markers, trixieUpstream: true });
    assert.deepEqual(Object.fromEntries(Object.entries(legacy).map(([name, text]) => [name, sha256(text)])),
      { ...before, "pack.sh": uploadedPack, [saved.unit]: uploadedUnit }, "an unmarked reservation regenerates its uploaded bytes");
    // Marked, only the Docker pull line differs; the packer and unit are the same bytes.
    const was = legacy["job.sh"].split("\n"), is = marked["job.sh"].split("\n");
    const changed = was.flatMap((line, index) => line === is[index] ? [] : [[line, is[index]]]);
    assert.equal(is.length, was.length);
    assert.deepEqual(changed, [[`timeout 900 docker pull ${upstreamImages.bookworm}`, `timeout 900 docker pull ${image}`]]);
    for (const file of ["pack.sh", saved.unit]) assert.equal(marked[file], legacy[file]);
  }
  for (const trixieUpstream of [false, null, "true", 1])
    assert.throws(() => uploadedFiles({ ...saved, trixieUpstream }), /Debian 13 upstream image marker/);
});

test("owned service delegates accounting and establishes its supervisor before provisioning", () => {
  const files = remoteFiles(state), job = files["job.sh"], unit = files[state.unit];
  assert.match(unit, /Delegate=cpu cpuset memory pids\n/);
  assert.match(unit, /DelegateSubgroup=supervisor\n/);
  assert.ok(job.indexOf("cgroup.subtree_control") < job.indexOf("cloud-init status"));
  assert.ok(job.includes("/sys/fs/cgroup"));
  assert.match(unit, /Restart=no\n/);
  assert.ok(job.includes(supervisorBootstrap(state.unit)));
  assert.ok(!/CPUQuota|MemoryMax|AllowedCPUs|cpuset.cpus=|cpu.max=|memory.max=/.test(unit));
});

test("supervisor bootstrap cannot name a foreign unit or accept shell/path syntax", () => {
  for (const unit of ["other.service", state.unit + "\n", state.unit + ";true", "../" + state.unit,
    state.unit.replace("r21", "r021"), state.unit.replace("0123456789abcdef", "x"), state.unit + "/supervisor"])
    assert.throws(() => supervisorBootstrap(unit));
  const script = supervisorBootstrap(state.unit);
  assert.ok(script.includes('mkdir "$parent/supervisor"'));
  assert.ok(!script.includes("mkdir -p") && !script.includes("rm "));
  assert.ok(script.includes('test "$member" = "$$"'));
});

for (const file of ["campaign.mjs", "worker.mjs"]) test(`${file} retains only fixed Cargo and system executable directories`, () => {
  const source = readFileSync(new URL(`isolated/${file}`, import.meta.url), "utf8");
  assert.ok(source.includes('PATH: "/root/.cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"'));
  assert.ok(!source.includes("PATH: process.env.PATH"));
});
