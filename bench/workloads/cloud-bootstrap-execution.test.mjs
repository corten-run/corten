import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import test from "node:test";
import { bootstrapWorkspaceScript, fleetPlan, installBenchmarkUnit, preloginUserData, remoteFiles, reservation } from "./cloud-contract.mjs";
import { controlRequest, guardianSha256 } from "./cloud-control-runtime.mjs";
import { digest } from "./cloud-local.mjs";
import { preloginUserDataFor } from "./cloud-options.mjs";
import { remoteFiles as productionFiles } from "./cloud-remote.mjs";
import { settledBootstrap } from "./cloud-retirement.mjs";
import { groupNames } from "./registry.mjs";

const state = reservation({ round: "r21", commit: "a".repeat(40), token: "0123456789abcdef" });
const job = remoteFiles(state)["job.sh"];
const units = ["fwupd.service", "fwupd-refresh.service", "fwupd-refresh.timer"];

function execute(t, { failed = [], active, load = "masked", pid = "0", resetFails = false,
  resetLoad = load, resetPid = pid, resetActive = "inactive", queryFailAfter = "", script = job } = {}) {
  const start = script.indexOf("for unit in fwupd.service fwupd-refresh.service fwupd-refresh.timer; do");
  const end = script.indexOf("# The entry derives", start);
  assert.ok(start >= 0 && end > start);
  const preflight = script.slice(start, end);
  const root = mkdtempSync(join(tmpdir(), "corten-bootstrap-units-")); chmodSync(root, 0o700);
  t.after(() => rmSync(root, { recursive: true, force: true }));
  for (const unit of units) writeFileSync(join(root, unit), failed.includes(unit) ? "failed" : active ?? "inactive");
  const shim = join(root, "systemctl");
  writeFileSync(shim, `#!/bin/sh
set -eu
case "$2" in fwupd.service|fwupd-refresh.service|fwupd-refresh.timer) ;; *) exit 91 ;; esac
case "$1" in
show)
  case "$3" in
    --property=LoadState) if test -e "$TEST_ROOT/reset-$2"; then printf '%s\\n' "$TEST_RESET_LOAD"; else printf '%s\\n' "$TEST_LOAD"; fi ;;
    --property=ActiveState) cat "$TEST_ROOT/$2" ;;
    --property=MainPID) if test -e "$TEST_ROOT/reset-$2"; then printf '%s\\n' "$TEST_RESET_PID"; else printf '%s\\n' "$TEST_PID"; fi ;;
    *) exit 92 ;;
  esac
  if test -e "$TEST_ROOT/reset-$2" && test "$TEST_QUERY_FAIL" = "$3"; then exit 37; fi ;;
reset-failed)
  printf '%s\\n' "$2" >> "$TEST_ROOT/resets"
  test "$TEST_RESET_FAILS" = no
  printf '%s\\n' "$TEST_RESET_ACTIVE" > "$TEST_ROOT/$2"
  touch "$TEST_ROOT/reset-$2" ;;
*) exit 93 ;;
esac
`, { mode: 0o700 });
  const env = { PATH: `${root}:/usr/bin:/bin`, HOME: root, LANG: "C", TEST_ROOT: root,
      TEST_LOAD: load, TEST_PID: pid, TEST_RESET_FAILS: resetFails ? "yes" : "no",
      TEST_RESET_LOAD: resetLoad, TEST_RESET_PID: resetPid, TEST_RESET_ACTIVE: resetActive,
      TEST_QUERY_FAIL: queryFailAfter };
  const fixture = spawnSync(shim, ["show", units[0], "--property=LoadState", "--value"], {
    cwd: root, env, encoding: "utf8", timeout: 5000, maxBuffer: 64 * 1024,
  });
  assert.equal(fixture.error, undefined, "systemctl fixture must be executable; never fall back to the real host service");
  assert.equal(fixture.status, 0); assert.equal(fixture.stdout, `${load}\n`);
  const result = spawnSync("/bin/bash", ["-c", `set -Eeuo pipefail\n${preflight}\nprintf 'NATIVE_ENTRY_REACHED\\n'`], {
    cwd: root, env,
    encoding: "utf8", timeout: 5000, maxBuffer: 64 * 1024,
  });
  assert.equal(result.error, undefined); assert.equal(result.signal, null);
  const resetPath = join(root, "resets");
  return { ...result, resets: existsSync(resetPath) ? readFileSync(resetPath, "utf8").trim().split("\n") : [] };
}

test("firmware preflight accepts inactive masked services without resetting them", { skip: process.platform !== "linux" }, t => {
  const result = execute(t); assert.equal(result.status, 0, result.stderr); assert.deepEqual(result.resets, []);
});
for (const unit of units) test(`firmware preflight normalizes only stopped masked failed ${unit}`, { skip: process.platform !== "linux" }, t => {
  const result = execute(t, { failed: [unit] });
  assert.equal(result.status, 0, result.stderr); assert.deepEqual(result.resets, [unit]);
  assert.match(result.stdout, /firmware unit=/);
});
for (const active of ["active", "activating", "deactivating"]) test(`firmware preflight refuses ${active} units before reset`, { skip: process.platform !== "linux" }, t => {
  const result = execute(t, { active }); assert.notEqual(result.status, 0); assert.deepEqual(result.resets, []);
});
test("firmware preflight refuses unmasked stopped failed service before reset", { skip: process.platform !== "linux" }, t => {
  const result = execute(t, { load: "loaded", failed: [units[0]] });
  assert.notEqual(result.status, 0); assert.deepEqual(result.resets, []);
});
test("firmware preflight refuses a nonzero service PID even when inactive", { skip: process.platform !== "linux" }, t => {
  const result = execute(t, { pid: "42" }); assert.notEqual(result.status, 0); assert.deepEqual(result.resets, []);
});
test("firmware preflight preserves reset failure", { skip: process.platform !== "linux" }, t => {
  const result = execute(t, { failed: [units[0]], resetFails: true }); assert.notEqual(result.status, 0);
});
for (const [name, options] of Object.entries({
  "lost mask": { resetLoad: "loaded" }, "live PID": { resetPid: "42" },
  "failed state": { resetActive: "failed" }, "active state": { resetActive: "active" },
})) test(`firmware preflight independently refuses ${name} after reset`, { skip: process.platform !== "linux" }, t => {
  const result = execute(t, { failed: [units[0]], ...options });
  assert.notEqual(result.status, 0); assert.deepEqual(result.resets, [units[0]]);
});
for (const [name, script] of [["contract", job], ["production", productionFiles(state)["job.sh"]]]) {
  for (const property of ["LoadState", "ActiveState", "MainPID"]) {
    test(`${name} preserves post-reset ${property} query failure with expected stdout`, { skip: process.platform !== "linux" }, t => {
      const result = execute(t, { failed: [units[0]], queryFailAfter: `--property=${property}`, script });
      assert.equal(result.status, 37);
      assert.ok(!result.stdout.includes("NATIVE_ENTRY_REACHED"));
    });
  }
  test(`${name} job failure diagnostics identify stage and line without dumping the command or environment`, { skip: process.platform !== "linux" }, () => {
    const start = script.indexOf("bootstrap_error()"), trap = script.indexOf("trap 'bootstrap_error", start);
    assert.ok(start >= 0 && trap > start, "generated job must retain bounded failure diagnostics");
    const end = script.indexOf("\n", trap);
    const result = spawnSync("/bin/bash", ["-c", `set -Eeuo pipefail\nbootstrap_stage=source-cleanliness\n${script.slice(start, end)}\nfalse`], {
      env: { PATH: "/usr/bin:/bin", PRIVATE_TEST_SENTINEL: "must-not-appear" },
      encoding: "utf8", timeout: 5000, maxBuffer: 64 * 1024,
    });
    assert.equal(result.status, 1); assert.match(result.stderr, /stage=source-cleanliness line=[0-9]+ exit=1/);
    assert.ok(!result.stderr.includes("must-not-appear") && !result.stderr.includes("BASH_COMMAND"));
  });
}
test("production job names the final preparation stages before native entry", () => {
  const job = productionFiles(state)["job.sh"];
  for (const [stage, command] of [["campaign-directory", "mkdir -m 700"],
    ["source-cleanliness", 'test -z "$(git status'], ["bootstrap-marker", "node --input-type=module -e"],
    ["native-entry", "node 'bench/workloads/isolated/campaign-entry.mjs'"]]) {
    assert.ok(job.includes(`bootstrap_stage=${stage}\n${command}`), `stage ${stage} must precede its command`);
  }
});

const tokens = Object.fromEntries(groupNames.map((group, i) => [group, (i + 1).toString(16).padStart(16, "0")]));
const fleet = fleetPlan({ round: state.round, commit: state.commit, token: "f".repeat(16), tokens,
  provider: { accountId: "user:synthetic-fixture", context: "synthetic-fixture" }, sshKey: "42" });
const group = groupNames[0];
const dedicated = reservation({ round: state.round, commit: state.commit, token: tokens[group], group, fleet });
const ledger = { schema: "benchmark-control-ledger/v1", helperSha256: guardianSha256, ledger: [], sealed: [] };
const historicalGuardianSha256 = "bef1442e38eac8fa4b65d503a7d334ca2a005559a44e8cd49801cbf6a25e0924";
const control = { ...ledger, monitor: { schema: "benchmark-supervised-control/v1", id: "b".repeat(32), phase: "pending" } };
const supervised = { ...dedicated, control };
const binding = "/run/corten-bench-control-" + dedicated.token + "/binding.json";
const dropin = "/run/systemd/system/user@0.service.d/90-corten-benchmark.conf";
const policy = "[Unit]\nConditionPathExists=!" + binding + "\n";
const optOut = "unset BENCH_APPS BENCH_TIER BENCH_EDGE PROFILE\n";

function ingressState(helperSha256 = guardianSha256) {
  const saved = structuredClone(supervised);
  saved.control.helperSha256 = helperSha256;
  const workspace = bootstrapWorkspaceScript(saved, { launch: true });
  for (const [script, timeout] of [["true", 30000], [workspace, 60000]]) {
    const request = { ...controlRequest(saved, "ssh", [script], timeout, "bootstrap"), helperSha256 };
    saved.control.ledger.push({ request, localTerminal: true, code: 0 });
  }
  return saved;
}

test("SSH ingress job replay requires the new, acknowledged dedicated workspace command", () => {
  const saved = ingressState();
  const script = productionFiles(saved)["job.sh"];
  const stages = ["package-services", "package-prerequisites", "ssh-ingress-install", "ssh-ingress-verification",
    "campaign-directory", "bootstrap-marker", "native-entry"].map((name) => script.lastIndexOf("bootstrap_stage=" + name + "\n"));
  assert.ok(stages.every((position, i) => position > (stages[i - 1] ?? 0)), String(stages));
  const historical = structuredClone(saved);
  historical.control.ledger.pop();
  historical.control.ledger.push({ request: controlRequest(historical, "ssh", [bootstrapWorkspaceScript(historical)], 60000, "bootstrap"),
    localTerminal: true, code: 0 });
  assert.equal(productionFiles(historical)["job.sh"], productionFiles(supervised)["job.sh"]);
  assert.doesNotMatch(productionFiles(historical)["job.sh"], /ssh-ingress/);
  for (const initial of [historical, saved]) {
    const partial = { ...initial, id: "123", ip: "192.0.2.10", status: "preparing", createIntentAt: "2026-11-18T00:00:00.000Z" };
    const jobHash = digest(productionFiles(partial)["job.sh"]);
    const paths = [join(tmpdir(), "job.sh"), "root@192.0.2.10:/bench/job.sh"];
    for (const [binary, args, deadline] of [
      ["scp", paths, 15 * 60000],
      ["ssh", [`printf '%s  %s\\n' '${jobHash}' '/bench/job.sh' | sha256sum --check --status`], 60000],
    ]) partial.control.ledger.push({ request: controlRequest(partial, binary, args, deadline, "bootstrap"), code: 0, localTerminal: true });
    assert.equal(settledBootstrap(partial, tmpdir()), true);
    partial.control.ledger[1].request.invocation.requestSha256 = "f".repeat(64);
    assert.equal(settledBootstrap(partial, tmpdir()), false);
  }
});

test("SSH ingress missing-nft bootstrap waits for the APT list lock and refuses a failed gate", {
  skip: process.platform !== "linux",
}, (t) => {
  const script = productionFiles(ingressState())["job.sh"];
  const start = script.indexOf("bootstrap_stage=package-services\n");
  const end = script.indexOf("bootstrap_stage=git-install\n", start);
  assert.ok(start >= 0 && end > start);
  // Run the generated stages, not the machine's package manager. Stub the
  // owner reader (tested separately with real SSH) and boot-local paths.
  const stages = script.slice(start, end)
    .replaceAll("/usr/sbin/nft", "mock_nft")
    .replace("/usr/bin/python3 -I -c", "mock_owner")
    .replaceAll("/run/corten-bench-ssh-ingress.nft", "./snapshot");
  const shims = String.raw`
set -euo pipefail
locked=1
nft_available=0
systemctl() {
  [[ "$*" == 'disable --now apt-daily.timer apt-daily-upgrade.timer' ]]
  printf '%s\n' timers-disabled
}
timeout() {
  case "$*" in
    '900 systemd-run '*|'900 apt-get '*) shift ;;
    '-k 5 90 apt-get '*|'-k 5 30 systemctl '*|'-k 5 15 mock_nft '*) shift 3 ;;
    *) exit 91 ;;
  esac
  "$@"
}
systemd-run() {
  [[ "$*" == '--quiet --property=After=apt-daily.service --property=After=apt-daily-upgrade.service --wait /bin/true' ]]
  [[ $locked == 1 ]]
  printf '%s\n' apt-gate
  if [[ $MODE == busy ]]; then return 124; fi
  locked=0
}
apt-get() {
  if [[ $locked == 1 ]]; then printf '%s\n' list-lock-contention >&2; return 100; fi
  case "$*" in
    'update -qq') printf '%s\n' update ;;
    'install -y -qq gnupg curl ca-certificates build-essential') printf '%s\n' prerequisites ;;
    *'install -y -qq --no-install-recommends --no-upgrade --no-remove nftables')
      printf '%s\n' nft-package; nft_available=1 ;;
    *) exit 92 ;;
  esac
}
test() {
  if [[ "$*" == '-x mock_nft' ]]; then [[ $nft_available == 1 ]]; else builtin test "$@"; fi
}
mock_owner() { printf '%s\n' 192.0.2.20; }
mock_nft() {
  [[ $nft_available == 1 ]]
  case "$*" in
    '-f -')
      while IFS= read -r line; do printf '%s\n' "$line"; done > transaction
      printf '%s\n' ingress-installed ;;
    '--numeric --stateless --handle list table inet corten_bench_ssh') printf '%s\n' snapshot ;;
    *) exit 93 ;;
  esac
}
`;
  for (const [mode, expected, calls] of [
    ["drain", 0, ["timers-disabled", "apt-gate", "update", "prerequisites", "nft-package", "ingress-installed"]],
    ["busy", 124, ["timers-disabled", "apt-gate"]],
  ]) {
    const root = mkdtempSync(join(tmpdir(), "corten-ingress-apt-"));
    t.after(() => rmSync(root, { recursive: true, force: true }));
    const result = spawnSync("/bin/bash", ["-c", shims + stages], {
      cwd: root, env: { PATH: "", MODE: mode }, encoding: "utf8", timeout: 5000, maxBuffer: 64 * 1024,
    });
    assert.equal(result.error, undefined);
    assert.equal(result.status, expected, result.stderr);
    assert.deepEqual(result.stdout.trimEnd().split("\n"), calls);
    assert.equal(existsSync(join(root, "snapshot")), mode === "drain");
  }
});

function rootManagerStages(script, quiet = false) {
  const stages = [...script.matchAll(/^bootstrap_stage=([a-z-]+)$/gm)];
  function section(name, next) {
    const index = stages.findIndex((stage) => stage[1] === name);
    assert.ok(index >= 0, name);
    assert.equal(stages.filter((stage) => stage[1] === name).length, 1);
    assert.equal(stages[index + 1][1], next);
    return { offset: stages[index].index, shell: script.slice(stages[index].index, stages[index + 1].index) };
  }
  return quiet
    ? [section("root-manager-idle", "cloud-init"), section("root-manager-verification", "ssh-ingress-verification")]
    : [section("root-manager-policy", "firmware-mask"), section("root-manager-idle", "native-entry")];
}

// The native Linux evidence job loads this file before installing any packages.
// Accept only our single literal block, not general cloud-config or YAML.
function preloginBootCommand(data) {
  const lines = data.split("\n");
  assert.deepEqual(lines.splice(0, 3), ["#cloud-config", "bootcmd:", "  - |"]);
  assert.equal(lines.pop(), "");
  assert.ok(lines.length && lines.every(line => /^ {4,}\S[^\r]*$/.test(line)));
  return lines.map(line => line.slice(4)).join("\n") + "\n";
}

test("marked early boot checks the actual SSH config before the service or socket starts", {
  skip: process.platform !== "linux",
}, (t) => {
  const root = mkdtempSync(join(tmpdir(), "corten-ssh-keepalive-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const directory = join(root, "sshd_config.d"), dropIn = join(directory, "00-corten-benchmark-keepalive.conf");
  const base = join(root, "sshd_config"), include = `Include ${directory}/*.conf\n`;
  mkdirSync(directory);
  const marked = preloginUserDataFor(true);
  assert.ok(marked.startsWith(preloginUserData));
  const bootScript = (policy) => preloginBootCommand(preloginUserDataFor(policy)).replaceAll("/run/systemd/system", join(root, "run/systemd/system"))
    .replaceAll("/etc/ssh/sshd_config.d", directory).replaceAll("/etc/ssh/sshd_config", base).replaceAll("/usr/sbin/sshd", "sshd");
  function run({ service = "inactive", socket = "inactive", status = 0, check = 0, interval = 10, count = 2, config = include } = {}, policy = true) {
    writeFileSync(base, config);
    return spawnSync("/bin/sh", [], { input: `timeout() {
      test "$1 $2 $3" = '-k 2s 5s' || return 125
      shift 3; "$@"
    }
    systemctl() {
      printf 'systemctl: %s\\n' "$*" >&2
      case "$*" in
        daemon-reload) return 0 ;;
        'show --property=ActiveState --value ssh.service') printf '%s\\n' '${service}'; return ${status} ;;
        'show --property=ActiveState --value ssh.socket') printf '%s\\n' '${socket}'; return ${status} ;;
        *) return 126 ;;
      esac
    }
    sshd() {
      test "$#" = 3 && test "$1 $2" = '-G -f' || return 126
      grep -Fxq 'Include ${directory}/*.conf' "$3" || return 126
      if test -f '${dropIn}'; then
        if grep -Fq 'Include ${directory}/.corten-benchmark-keepalive.' "$3"; then return 126; fi
      else
        grep -Fq 'Include ${directory}/.corten-benchmark-keepalive.' "$3" || return 126
      fi
      printf '%s\\n' 'checked real include order' >&2
      printf 'clientaliveinterval %s\\nclientalivecountmax %s\\n' ${interval} ${count}
      return ${check}
    }
    ${bootScript(policy)}`, encoding: "utf8", timeout: 3000 });
  }
  const inactive = run();
  assert.equal(inactive.status, 0, inactive.stderr);
  assert.match(inactive.stderr, /^systemctl: daemon-reload\nsystemctl: show .*ssh\.service\nsystemctl: show .*ssh\.socket\nchecked real include order\n$/);
  assert.equal(readFileSync(dropIn, "utf8"), "ClientAliveInterval 10\nClientAliveCountMax 2\n");
  const removeVolatile = () => rmSync(join(root, "run/systemd/system/user@0.service.d/90-corten-benchmark.conf"));
  removeVolatile();
  const existing = run();
  assert.equal(existing.status, 0, existing.stderr);
  assert.match(existing.stderr, /\nchecked real include order\n$/);
  removeVolatile();
  writeFileSync(dropIn, "ClientAliveInterval 0\n");
  const collision = run();
  assert.equal(collision.status, 0, collision.stderr);
  assert.match(collision.stderr, /Optional benchmark SSH keepalive was not confirmed/);
  assert.doesNotMatch(collision.stderr, /reload ssh/);
  assert.equal(readFileSync(dropIn, "utf8"), "ClientAliveInterval 0\n");
  for (const [mode, options] of [
    ["status timeout", { status: 124 }], ["service starting", { service: "activating" }],
    ["service active", { service: "active" }], ["socket active", { socket: "active" }],
    ["parser refusal", { check: 1 }], ["not included", { config: "# no include\n" }],
    ["mixed settings", { count: 1, config: `ClientAliveCountMax 1\n${include}` }],
    ["root match", { config: `${include}Match User root\n  ClientAliveInterval 0\n` }],
    ["duplicate include", { config: include.repeat(2) }],
  ]) {
    removeVolatile(); rmSync(dropIn, { force: true });
    const failed = run(options);
    assert.equal(failed.status, 0, mode);
    assert.match(failed.stderr, /Optional benchmark SSH keepalive was not confirmed/, mode);
    assert.doesNotMatch(failed.stderr, /reload ssh/, mode);
    assert.equal(existsSync(dropIn), false, mode);
    assert.deepEqual(readdirSync(directory), [], mode);
    assert.equal(readFileSync(base, "utf8"), options.config ?? include, mode);
    if (mode === "root match") assert.doesNotMatch(failed.stderr, /checked real include order/);
  }
  const later = join(directory, "99-later.conf");
  for (const config of [" \tmaTCh=User root\n ClientAliveInterval 0\n", '"Match" User root\n ClientAliveInterval 0\n',
    "Include /other/ssh.conf\n", '"Include" /other/ssh.conf\n']) {
    removeVolatile();
    writeFileSync(later, config);
    const unsupported = run();
    assert.equal(unsupported.status, 0);
    assert.match(unsupported.stderr, /Optional benchmark SSH keepalive was not confirmed/);
    assert.doesNotMatch(unsupported.stderr, /checked real include order/);
    assert.deepEqual(readdirSync(directory), ["99-later.conf"]);
    assert.equal(readFileSync(later, "utf8"), config);
  }
  rmSync(later);
  removeVolatile();
  const earlier = join(directory, "00-before.conf");
  writeFileSync(earlier, "ClientAliveCountMax 1\n");
  const order = run();
  assert.equal(order.status, 0);
  assert.match(order.stderr, /Optional benchmark SSH keepalive was not confirmed/);
  assert.deepEqual(readdirSync(directory), ["00-before.conf"]);
  assert.equal(readFileSync(earlier, "utf8"), "ClientAliveCountMax 1\n");
  rmSync(earlier);
  removeVolatile();
  const legacyEffective = run({}, "browser-5s");
  assert.equal(legacyEffective.status, 0, legacyEffective.stderr);
  assert.match(legacyEffective.stderr, /Optional benchmark SSH keepalive was not confirmed/);
  assert.equal(existsSync(dropIn), false);
  removeVolatile();
  const browserEffective = run({ interval: 5 }, "browser-5s");
  assert.equal(browserEffective.status, 0, browserEffective.stderr);
  assert.doesNotMatch(browserEffective.stderr, /Optional benchmark SSH keepalive was not confirmed/);
  assert.equal(readFileSync(dropIn, "utf8"), "ClientAliveInterval 5\nClientAliveCountMax 2\n");
  removeVolatile(); rmSync(dropIn);
  const shortMonitor = run({ interval: 5 }, "monitor-120s");
  assert.equal(shortMonitor.status, 0, shortMonitor.stderr);
  assert.match(shortMonitor.stderr, /Optional benchmark SSH keepalive was not confirmed/);
  assert.equal(existsSync(dropIn), false);
  removeVolatile();
  const monitorEffective = run({ interval: 5, count: 24 }, "monitor-120s");
  assert.equal(monitorEffective.status, 0, monitorEffective.stderr);
  assert.doesNotMatch(monitorEffective.stderr, /Optional benchmark SSH keepalive was not confirmed/);
  assert.equal(readFileSync(dropIn, "utf8"), "ClientAliveInterval 5\nClientAliveCountMax 24\n");
});

function executeRootManager(t, script, { mode = "drain", marker = true, prior, quiet } = {}) {
  const root = mkdtempSync(join(tmpdir(), "corten-root-manager-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const bin = join(root, "bin"), path = join(root, dropin.slice(1));
  mkdirSync(bin);
  if (marker) {
    const file = join(root, binding.slice(1));
    mkdirSync(dirname(file), { recursive: true });
    writeFileSync(file, "{}\n");
  }
  if (prior !== undefined) {
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, prior);
  }
  symlinkSync("/bin/bash", join(bin, "bash"));
  symlinkSync("/usr/bin/mkdir", join(bin, "mkdir"));
  symlinkSync("/usr/bin/cmp", join(bin, "cmp"));
  const prelogin = quiet?.quietBootstrap === "prelogin", afterStart = prelogin || quiet?.quietBootstrap === "after-start";
  for (const binary of ["mv", "stat"]) symlinkSync("/usr/bin/" + binary, join(bin, binary));
  if (afterStart) writeFileSync(join(bin, "python3"), `#!/usr/bin/python3 -I
import os, sys, time
assert sys.argv[1:3] == ["-I", "-c"]
source = sys.argv[3]
sys.argv = ["-c", *sys.argv[4:]]
def sleep(seconds):
    assert seconds == 119
    open("elapsed", "x").close()
    if os.environ["MODE"] not in ("busy", "reactivated"): open("drained", "x").close()
if os.environ.get("FIXTURE_DRAIN") == "1": time.sleep = sleep
time.monotonic_ns = lambda: (201 if not os.path.exists("elapsed") else 335 if os.environ["MODE"] in ("late-window", "diagnostic-late") else 320) * 10**9
exec(source)
`, { mode: 0o700 });
  else symlinkSync("/usr/bin/python3", join(bin, "python3"));
  writeFileSync(join(bin, "busctl"), `#!/bin/sh
set -eu
if test "$*" = "--json=short call org.freedesktop.login1 /org/freedesktop/login1 org.freedesktop.login1.Manager ListSessions"; then
  echo ListSessions >> trace
  if test "$MODE" = unknown-sessions; then exit 1; fi
  case "$MODE" in
    held-session) echo '{"type":"a(susso)","data":[[["7",0,"root","","/session/7"]]]}' ;;
    diagnostic-bad-list) echo 'PRIVATE_LIST_CANARY' >&2; echo '"PRIVATE_LIST_CANARY"' ;;
    diagnostic-many)
      printf '{"type":"a(susso)","data":[['
      i=1
      while test "$i" -le 17; do
        if test "$i" -gt 1; then printf ','; fi
        printf '["c%s",0,"root","","/org/freedesktop/login1/session/c%s"]' "$i" "$i"
        i=$((i+1))
      done
      printf ']]}'
      ;;
    diagnostic-*) echo '{"type":"a(susso)","data":[[["73421",0,"root","","/org/freedesktop/login1/session/_373421"],["c91237",0,"root","","/org/freedesktop/login1/session/c91237"],["c1",1000,"user","","/org/freedesktop/login1/session/c1"]]]}' ;;
    *) echo '{"type":"a(susso)","data":[[]]}' ;;
  esac
  exit
fi
test "$*" = "--json=short get-property org.freedesktop.systemd1 /org/freedesktop/systemd1/unit/user_400_2eservice org.freedesktop.systemd1.Unit Conditions"
echo Conditions >> trace
if test "$MODE" = shadowed; then trigger=true; else trigger=false; fi
printf '{"type":"a(sbbsi)","data":[["ConditionPathExists",%s,true,"%s",0]]}\\n' "$trigger" "$BINDING"
`, { mode: 0o700 });
  if (quiet?.rootSessionDiagnostic) {
    const bootId = "01234567-89ab-cdef-0123-456789abcdef";
    const proc = join(root, "proc/sys/kernel/random");
    mkdirSync(proc, { recursive: true });
    writeFileSync(join(proc, "boot_id"), bootId + "\n");
    chmodSync(join(root, dirname(binding.slice(1))), 0o700);
    const id = "e".repeat(32), scope = "/user.slice/user-0.slice/session-73421.scope";
    const registration = join(root, dirname(binding.slice(1)), "registration-" + id + ".json");
    if (mode === "diagnostic-registration-link") symlinkSync("unreadable", registration);
    else writeFileSync(registration, JSON.stringify({ invocation: { schema: "benchmark-control-invocation/v1", round: quiet.round, commit: quiet.commit,
        token: quiet.token, id, purpose: "bootstrap" }, host: { bootId },
        session: { scope }, first: { bootId: mode === "diagnostic-registration" ? "foreign" : bootId,
          monoNs: mode === "diagnostic-old-scope" ? "299000000000" : "310000000000",
          scope: { path: scope, exists: true } } }), { mode: 0o600 });
    writeFileSync(join(bin, "loginctl"), `#!/bin/sh
set -eu
test "$#" = 9
test "$1 $2 $3 $4 $5 $6 $7 $8" = "--no-pager --all --property=Id --property=User --property=Scope --property=State --property=TimestampMonotonic show-session"
echo session-properties >> trace
case "$9" in
  73421) state=closing ;;
  c91237) state=active ;;
  *) exit 2 ;;
esac
if test "$MODE" = diagnostic-stalled; then exec /bin/sleep 10; fi
if test "$MODE" = diagnostic-oversized; then printf '%1025s' PRIVATE_DIAGNOSTIC_CANARY; exit 0; fi
if test "$MODE" = diagnostic-malformed; then state=PRIVATE_DIAGNOSTIC_CANARY; fi
printf 'Id=%s\nUser=0\nScope=session-%s.scope\nState=%s\nTimestampMonotonic=300000000\n' "$9" "$9" "$state"
echo PRIVATE_DIAGNOSTIC_CANARY >&2
if test "$MODE" = diagnostic-unreadable; then exit 1; fi
# EOF can precede exit. Make the matching case exercise Python's timed child wait.
if test "$MODE" = diagnostic-match; then exec 1>&-; exec /bin/sleep 0.1; fi
`, { mode: 0o700 });
  }
  writeFileSync(join(bin, "systemctl"), `#!/bin/sh
set -eu
printf '%s\\n' "$*" >> trace
case "$*" in
  daemon-reload) test -f "$DROPIN"; if test "$MODE" = reload-failed; then exit 37; fi ;;
  "show ${quiet?.unit} --property=ExecMainStartTimestampMonotonic --value")
    if test "$MODE" = missing-start; then echo 0; else echo 200000000; fi ;;
  "show user@0.service --all --property=ActiveState,MainPID,ActiveEnterTimestampMonotonic")
    if test -f drained; then printf 'ActiveState=inactive\nMainPID=0\nActiveEnterTimestampMonotonic=0\n'
    elif test "$MODE" = reactivated && test -f elapsed; then printf 'ActiveState=active\nMainPID=77\nActiveEnterTimestampMonotonic=310000000\n'
    else printf 'ActiveState=active\nMainPID=42\nActiveEnterTimestampMonotonic=1000000\n'; fi ;;
  "show user@0.service --property=ActiveState --value")
    case "$MODE" in
      drain|busy|reactivated) if test -f drained; then echo inactive; else echo active; fi ;;
      active-query-failed) echo inactive; exit 38 ;;
      active-query-timeout) exit 124 ;;
      invalid-state) echo secret-fixture ;;
      failed) echo failed ;;
      *) echo inactive ;;
    esac ;;
  "show user@0.service --property=MainPID --value")
    case "$MODE" in
      nonzero-pid|busy) echo 42 ;;
      reactivated) echo 77 ;;
      invalid-pid) echo secret-fixture ;;
      *) echo 0 ;;
    esac
    if test "$MODE" = pid-query-failed; then exit 39; fi ;;
  *) exit 91 ;;
esac
`, { mode: 0o700 });
  // The first poll interval ends either in natural drain or the simulated deadline.
  writeFileSync(join(bin, "timeout"), `#!/bin/bash
set -eu
if test "$1" = 5 && test "$2" = systemctl; then shift; exec "$@"; fi
{ test "$1" = 120 || test "$1" = 15; } && test "$2" = bash || exit 92
printf 'timeout %s\\n' "$1" >> trace
shift
sleep() {
  printf 'sleep %s\\n' "$1" >> trace
  if test "$MODE" = busy; then exit 124; fi
  : > drained
}
export -f sleep
exec "$@"
`, { mode: 0o700 });
  const stages = rootManagerStages(script, !!quiet).map((stage) => stage.shell);
  const install = quiet ? installBenchmarkUnit(quiet).split("\n").slice(1).join("\n") + "\n" : "";
  const late = { "late-busy": "export MODE=busy\n", "late-tampered": "echo replaced > \"$DROPIN\"\n",
    "late-shadowed": "export MODE=shadowed\n" };
  const drain = afterStart ? script.slice(script.indexOf("bootstrap_stage=root-manager-drain\n"), script.indexOf("bootstrap_stage=root-manager-idle\n"))
    : mode === "drain" ? ": > drained\n" : "";
  const boot = prelogin && mode !== "missing-boot" ? preloginBootCommand(preloginUserData) +
    (mode === "wrong-boot" ? 'echo foreign > "$DROPIN"\n' : "") : "";
  // Only the drain stage advances the fake clock by sleeping. Later Python helpers need
  // their native sleep, including subprocess.wait(timeout) after loginctl closes stdout.
  const shell = quiet ? boot + install + "export FIXTURE_DRAIN=1\n" + drain + "unset FIXTURE_DRAIN\n" + stages[0] + (late[mode] ?? "") + stages[1]
    : stages.join("");
  // Run only the extracted root-manager stages and policy installation.
  // Redirect their paths into the fixture except the literal condition.
  assert.doesNotMatch(shell, /\/(?:usr\/)?(?:s?bin|etc)\//);
  const result = spawnSync("/bin/bash", ["-c", "set -Eeuo pipefail\n" +
    shell.replace(/(?<!!)\/run\//g, "./run/").replaceAll("/var/lib/systemd/linger/root", "./linger-root")
      .replaceAll("/proc/sys/kernel/random/boot_id", "./proc/sys/kernel/random/boot_id")
      .replaceAll("info.st_uid == 0", "info.st_uid == " + process.getuid())
      .replace("= 0:0:600:1", `= ${process.getuid()}:${process.getgid()}:600:1`) + "printf 'NATIVE_ENTRY_REACHED\\n'\n"], {
    cwd: root, env: { PATH: bin, LANG: "C", MODE: mode, DROPIN: "." + dropin, BINDING: binding },
    encoding: "utf8", timeout: 5000, maxBuffer: 64 * 1024,
  });
  assert.equal(result.error, undefined);
  assert.equal(result.signal, null);
  const trace = join(root, "trace");
  const calls = existsSync(trace) ? readFileSync(trace, "utf8").trimEnd().split("\n") : [];
  const handoffQueries = afterStart ? [`show ${quiet.unit} --property=ExecMainStartTimestampMonotonic --value`,
    "show user@0.service --all --property=ActiveState,MainPID,ActiveEnterTimestampMonotonic"] : [];
  assert.ok(calls.every((call) => handoffQueries.includes(call)
    || /^(daemon-reload|timeout (120|15)|Conditions|ListSessions|session-properties|sleep 1|show user@0\.service --property=(ActiveState|MainPID) --value)$/.test(call)), calls.join("\n"));
  return { ...result, calls, contents: existsSync(path) ? readFileSync(path, "utf8") : null };
}

for (const [name, generate] of [["contract", remoteFiles], ["production", productionFiles]]) {
  test(name + " limits root-manager stages to supervised groups and orders them before the actual native command", () => {
    for (const plain of [state, { ...state, control }, dedicated, { ...dedicated, control: ledger }]) {
      assert.doesNotMatch(generate(plain)["job.sh"], /root-manager-(policy|idle)|user@0\.service|90-corten-benchmark/);
    }
    const script = generate(supervised)["job.sh"];
    const [install, idle] = rootManagerStages(script);
    const unset = script.indexOf(optOut);
    assert.ok(install.offset < unset && unset + optOut.length === idle.offset);
    const entries = [...script.matchAll(/^node '?bench\/workloads\/isolated\/campaign-entry\.mjs'? /gm)];
    assert.equal(entries.length, 1);
    const entry = entries[0].index;
    assert.ok(script.slice(idle.offset + idle.shell.length, entry).endsWith("bootstrap_stage=native-entry\n"));
    if (name === "production") {
      const marker = script.indexOf('writeFileSync("/bench/bootstrap-ready.json"');
      assert.ok(idle.offset + idle.shell.length <= marker && marker < entry);
    }
  });

  test(name + " installs only the runtime condition and waits for natural drain", { skip: process.platform !== "linux" }, (t) => {
    const result = executeRootManager(t, generate(supervised)["job.sh"]);
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout, "NATIVE_ENTRY_REACHED\n");
    assert.equal(result.contents, policy);
    assert.deepEqual(result.calls, ["daemon-reload", "timeout 120", "show user@0.service --property=ActiveState --value",
      "show user@0.service --property=MainPID --value", "sleep 1", "show user@0.service --property=ActiveState --value",
      "show user@0.service --property=MainPID --value"]);
  });
}

test("new dedicated reservations check the manager before cloud-init and native entry", () => {
  const saved = ingressState(historicalGuardianSha256);
  const original = productionFiles(saved)["job.sh"];
  // This unmarked, ingress-bound fixture's job as generated by the pre-fix controller.
  assert.equal(digest(original), "1c1ea65ff651f99a2742309c295e5f52b486d769a176af3f553b74aa3ef88290");
  const quiet = productionFiles({ ...saved, quietBootstrap: true })["job.sh"];
  assert.equal(digest(quiet), "c01fba52f787cf40f0772edae5b290baa7a28e9cd10ac1524e581aa99491ec4c"); // bd6b7741, pre-start drain.
  const after = productionFiles({ ...saved, quietBootstrap: "after-start" })["job.sh"];
  const final = "bootstrap_stage=root-manager-verification\n";
  assert.equal(after.slice(after.indexOf(final)), quiet.slice(quiet.indexOf(final)));
  rootManagerStages(quiet, true);
  assert.doesNotMatch(quiet, /^bootstrap_stage=root-manager-policy$/m);
  assert.equal(quiet.slice(quiet.indexOf("bootstrap_stage=ssh-ingress-verification")),
    original.slice(original.indexOf("bootstrap_stage=ssh-ingress-verification")));
  for (const plain of [state, { ...state, control }, dedicated, { ...dedicated, control: ledger }])
    assert.throws(() => productionFiles({ ...plain, quietBootstrap: true }), /quiet bootstrap requires a registered group/);
  assert.throws(() => productionFiles({ ...saved, quietBootstrap: false }), /quiet bootstrap requires a registered group/);
  assert.throws(() => productionFiles({ ...saved, quietBootstrap: "other" }), /quiet bootstrap requires a registered group/);
});

test("post-start idle evidence distinguishes natural drain, persistent manager and a late proof", {
  skip: process.platform !== "linux",
}, (t) => {
  const quiet = { ...ingressState(), quietBootstrap: "after-start" }, script = productionFiles(quiet)["job.sh"];
  for (const mode of ["drain", "busy", "reactivated", "late-window", "late-busy", "late-shadowed"]) {
    const result = executeRootManager(t, script, { quiet, mode });
    assert.equal(result.status, mode === "drain" ? 0 : 1, mode + ": " + result.stderr);
    assert.equal(result.stdout.includes("NATIVE_ENTRY_REACHED"), mode === "drain");
    assert.equal(result.calls.filter(s => s.includes("ActiveEnterTimestampMonotonic")).length, 2);
    assert.equal(result.stdout.split("ActiveEnterTimestampMonotonic=1000000").length - 1, mode === "busy" ? 2 : 1);
    if (mode === "busy") assert.match(result.stderr, /ActiveState=active MainPID=42/);
    if (mode === "reactivated") {
      assert.match(result.stdout, /MainPID=77\nActiveEnterTimestampMonotonic=310000000/);
      assert.match(result.stderr, /ActiveState=active MainPID=77/);
    }
    if (mode === "late-window") assert.match(result.stderr, /outside post-start quiet window/);
  }
  const missing = executeRootManager(t, script, { quiet, mode: "missing-start" });
  assert.equal(missing.status, 1);
  assert.match(missing.stderr, /missing unit start time/);
  assert.equal(missing.stdout, "");
});

test("prelogin condition precedes guardian custody; both idle gates survive the atomic switch", {
  skip: process.platform !== "linux",
}, (t) => {
  const quiet = { ...ingressState(), quietBootstrap: "prelogin" }, job = productionFiles(quiet)["job.sh"];
  const boot = preloginBootCommand(preloginUserData);
  assert.throws(() => preloginBootCommand(preloginUserData + "  - second-command\n"));
  assert.throws(() => preloginBootCommand(preloginUserData + "runcmd: []\n"));
  assert.match(boot, /ConditionPathExists=!\/run\/systemd\/system\/user@0\.service\.d\/90-corten-benchmark\.conf/);
  assert.doesNotMatch(boot, /binding\.json|systemctl (?:stop|mask|restart)/);
  for (const mode of ["drain", "missing-boot", "wrong-boot", "busy", "held-session", "unknown-sessions", "late-busy", "late-shadowed"]) {
    const result = executeRootManager(t, job, { mode, quiet });
    assert.equal(result.status === 0, mode === "drain", mode + ": " + result.stderr);
    assert.equal(result.stdout.includes("NATIVE_ENTRY_REACHED"), mode === "drain");
    if (mode === "drain") {
      assert.equal(result.contents, policy);
      assert.equal(result.calls.filter(s => s === "ListSessions").length, 2);
    }
    if (mode === "busy" || mode === "held-session") {
      assert.match(result.stderr, /monotonic-us=\d+ root-sessions=[01] linger-file=0/);
      assert.equal(result.calls.filter(s => s === "ListSessions").length, 1, "refuse before provisioning");
    }
    if (mode === "held-session") assert.match(result.stderr, /MainPID=0[\s\S]*root-sessions=1[\s\S]*root-manager: root session before provisioning/);
  }
  const unbound = executeRootManager(t, job, { quiet, marker: false });
  assert.notEqual(unbound.status, 0);
  assert.equal(unbound.contents, "[Unit]\nConditionPathExists=!" + dropin + "\n");
});

function singlePreloginState({ selected = group, offline = false } = {}) {
  const plan = fleetPlan({ round: state.round, commit: state.commit, token: "f".repeat(16),
    tokens: { [selected]: tokens[selected] }, provider: fleet.provider, sshKey: fleet.sshKey }, fleet.createdAt, fleet.host.region,
  { stagedPlacement: true, single: { group: selected, indexSha256: "a".repeat(64), checkout: "/synthetic-measured",
    ...(offline ? { offlineHandoff: true } : {}) } });
  const saved = { ...reservation({ round: state.round, commit: state.commit, token: tokens[selected], group: selected, fleet: plan }),
    quietBootstrap: "prelogin", control: structuredClone(offline ? ledger : control) };
  for (const [script, ms] of [["true", 30000], [bootstrapWorkspaceScript(saved, { launch: true }), 60000]])
    saved.control.ledger.push({ request: controlRequest(saved, "ssh", [script], ms, "bootstrap"), localTerminal: true, code: 0 });
  return saved;
}
const offlineInstallState = () => singlePreloginState({ offline: true });

test("only monitored single Catalog prelogin accepts the true-only diagnostic marker", () => {
  const prelogin = singlePreloginState(), enabled = { ...prelogin, rootSessionDiagnostic: true };
  for (const generate of [remoteFiles, productionFiles]) {
    const plain = generate(prelogin), marked = generate(enabled);
    assert.equal(marked["pack.sh"], plain["pack.sh"]);
    assert.equal(marked[prelogin.unit], plain[prelogin.unit]);
    assert.notEqual(marked["job.sh"], plain["job.sh"]);
    const stripEarly = (job) => {
      const [{ offset, shell }] = rootManagerStages(job, true);
      return job.slice(0, offset) + job.slice(offset + shell.length);
    };
    assert.equal(stripEarly(marked["job.sh"]), stripEarly(plain["job.sh"]));
    for (const rootSessionDiagnostic of [false, null, undefined, "true", 1])
      assert.throws(() => generate({ ...prelogin, rootSessionDiagnostic }), /root session diagnostic/);
    for (const ineligible of [state, { ...prelogin, quietBootstrap: "after-start" },
      { ...ingressState(), quietBootstrap: "prelogin" }, offlineInstallState(), singlePreloginState({ selected: "recoverable-live" })])
      assert.throws(() => generate({ ...ineligible, rootSessionDiagnostic: true }), /root session diagnostic/);
  }
});

test("the historical prelogin job, pack and unit regenerate exactly", () => {
  const quiet = { ...ingressState(historicalGuardianSha256), quietBootstrap: "prelogin" };
  // Recorded from fa914642 before adding the marker.
  assert.deepEqual(Object.values(productionFiles(quiet)).map(digest), [
    "8e9b661cbed7a2ef0824929d9c964e9958c8e446bcfc13362177d03afee58d2f",
    "cb3d79e0c49dec95256acf39ac2b2a3484edbadcd325dc2c808ae965cf04c30a",
    "a711ea9c145f36721052581abb489ca389a54c55f601e902aa7351d821d0fc8a",
  ]);
});

test("early root-session diagnostic compares scope only, never admits or leaks identities", {
  skip: process.platform !== "linux",
}, (t) => {
  const plain = singlePreloginState(), quiet = { ...plain, rootSessionDiagnostic: true };
  const job = productionFiles(quiet)["job.sh"];
  const zero = executeRootManager(t, job, { quiet });
  assert.equal(zero.status, 0, zero.stderr);
  assert.match(zero.stdout, /NATIVE_ENTRY_REACHED\n$/);
  assert.equal(zero.calls.filter(call => call === "ListSessions").length, 2);
  assert.ok(!zero.calls.includes("session-properties"));
  assert.doesNotMatch(zero.stderr, /session diagnostic/);

  const unmarked = executeRootManager(t, productionFiles(plain)["job.sh"], { quiet: plain, mode: "diagnostic-match" });
  assert.equal(unmarked.status, 1, unmarked.stderr);
  assert.match(unmarked.stderr, /root session before provisioning/);
  assert.ok(!unmarked.calls.includes("session-properties"));
  assert.doesNotMatch(unmarked.stderr, /session diagnostic/);

  for (const [mode, expected, calls] of [
    ["diagnostic-match", /registrations=read scope-match=1 scope-no-record=1 row-unavailable=0 opening=0 online=0 active=1 closing=1/, 2],
    ["diagnostic-old-scope", /registrations=read scope-match=0 scope-no-record=2 row-unavailable=0/, 2],
    ["diagnostic-registration", /registrations=unavailable scope-match=0 scope-no-record=0 row-unavailable=0.*active=1 closing=1/, 2],
    ["diagnostic-registration-link", /registrations=unavailable scope-match=0 scope-no-record=0 row-unavailable=0.*active=1 closing=1/, 2],
    ["diagnostic-unreadable", /scope-match=0 scope-no-record=0 row-unavailable=2.*active=0 closing=0/, 2],
    ["diagnostic-malformed", /scope-match=0 scope-no-record=0 row-unavailable=2.*active=0 closing=0/, 2],
    ["diagnostic-oversized", /scope-match=0 scope-no-record=0 row-unavailable=2.*active=0 closing=0/, 2],
    ["diagnostic-stalled", /unavailable=deadline/, 1],
    ["diagnostic-late", /unavailable=deadline/, 0],
    ["diagnostic-bad-list", /unavailable=list-sessions/, 0],
    ["diagnostic-many", /unavailable=row-limit/, 0],
  ]) {
    const refused = executeRootManager(t, job, { quiet, mode });
    assert.equal(refused.status, 1, mode + ": " + refused.stderr);
    assert.doesNotMatch(refused.stdout, /NATIVE_ENTRY_REACHED/);
    assert.match(refused.stderr, expected, mode);
    if (mode !== "diagnostic-bad-list") {
      assert.ok(refused.stderr.includes(mode === "diagnostic-many" ? "root-sessions=17" : "root-sessions=2"));
      assert.match(refused.stderr, /root session before provisioning/);
    }
    assert.doesNotMatch(refused.stderr, /PRIVATE_|73421|c91237|01234567-89ab|\/user\.slice|Traceback/);
    assert.equal(refused.calls.filter(call => call === "session-properties").length, calls);
    assert.equal(refused.calls.filter(call => call === "ListSessions").length, 1);
  }
});

test("generated offline installer requires the exact guardian binding, not a monitor", () => {
  const install = installBenchmarkUnit(offlineInstallState());
  assert.match(install, new RegExp("test -f '" + binding.replaceAll(".", "\\.") + "'"));
  assert.doesNotMatch(install, /'null'/);
});

test("generated offline prelogin switch and job gates execute with only offline guardian custody", {
  skip: process.platform !== "linux",
}, (t) => {
  const quiet = offlineInstallState(), script = productionFiles(quiet)["job.sh"];
  const installed = executeRootManager(t, script, { quiet });
  assert.equal(installed.status, 0, installed.stderr);
  assert.equal(installed.contents, policy);
  assert.match(installed.stdout, /NATIVE_ENTRY_REACHED/);
  const unbound = executeRootManager(t, script, { quiet, marker: false });
  assert.notEqual(unbound.status, 0);
  assert.doesNotMatch(unbound.stdout, /NATIVE_ENTRY_REACHED/);
});

test("new dedicated setup requires an intact handoff and idle manager at both gates", {
  skip: process.platform !== "linux",
}, (t) => {
  const quiet = { ...ingressState(), quietBootstrap: true }, script = productionFiles(quiet)["job.sh"];
  const drained = executeRootManager(t, script, { quiet });
  assert.equal(drained.status, 0, drained.stderr);
  assert.equal(drained.stdout, "NATIVE_ENTRY_REACHED\n");
  assert.equal(drained.contents, policy);
  const probes = ["Conditions", "show user@0.service --property=ActiveState --value", "show user@0.service --property=MainPID --value"];
  assert.deepEqual(drained.calls, ["daemon-reload", "timeout 15", ...probes, "timeout 15", ...probes]);
  for (const mode of ["busy", "late-busy", "late-tampered", "late-shadowed"]) {
    const failed = executeRootManager(t, script, { quiet, mode });
    assert.equal(failed.status, 1, failed.stderr);
    assert.equal(failed.stdout, "");
    if (mode.endsWith("busy")) assert.match(failed.stderr, /ActiveState=active MainPID=42/);
    if (mode === "late-shadowed") assert.match(failed.stderr, /effective binding condition missing/);
    const afterEarlyGate = { busy: [], "late-busy": ["timeout 15", ...probes],
      "late-tampered": ["timeout 15"], "late-shadowed": ["timeout 15", "Conditions"] };
    assert.deepEqual(failed.calls, ["daemon-reload", "timeout 15", ...probes, ...afterEarlyGate[mode]]);
  }
});

test("root-manager preparation fails closed without overwriting policy or stopping busy services", {
  skip: process.platform !== "linux",
}, (t) => {
  const script = productionFiles(supervised)["job.sh"];
  assert.ok(script.includes("exec >>/bench/run.log 2>&1"));
  for (const [options, status, contents, last, diagnostic] of [
    [{ marker: false }, 1, null, undefined],
    [{ prior: "existing policy\n" }, 1, "existing policy\n", undefined],
    [{ mode: "reload-failed" }, 37, policy, "daemon-reload"],
    [{ mode: "busy" }, 124, policy, "sleep 1", "ActiveState=active MainPID=42"],
    [{ mode: "active-query-failed" }, 38, policy, "show user@0.service --property=ActiveState --value", "querying ActiveState"],
    [{ mode: "active-query-timeout" }, 124, policy, "show user@0.service --property=ActiveState --value", "querying ActiveState"],
    [{ mode: "invalid-state" }, 1, policy, "show user@0.service --property=ActiveState --value", "unexpected ActiveState"],
    [{ mode: "failed" }, 1, policy, "show user@0.service --property=MainPID --value", "ActiveState=failed MainPID=0"],
    [{ mode: "nonzero-pid" }, 1, policy, "show user@0.service --property=MainPID --value", "ActiveState=inactive MainPID=42"],
    [{ mode: "pid-query-failed" }, 39, policy, "show user@0.service --property=MainPID --value", "ActiveState=inactive; querying MainPID"],
    [{ mode: "invalid-pid" }, 1, policy, "show user@0.service --property=MainPID --value", "invalid MainPID"],
  ]) {
    const result = executeRootManager(t, script, options);
    assert.equal(result.status, status, JSON.stringify(options) + ": " + result.stderr);
    assert.equal(result.stdout, "");
    assert.equal(result.contents, contents);
    assert.equal(result.calls.at(-1), last);
    if (diagnostic) assert.equal(result.stderr.trimEnd().split("\n").at(-1), "root-manager: " + diagnostic);
    assert.doesNotMatch(result.stderr, /secret-fixture/);
  }
});
