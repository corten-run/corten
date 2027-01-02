import { spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, renameSync, rmSync, statSync, writeFileSync } from "node:fs";
import { isIPv4 } from "node:net";
import { isAbsolute, relative, resolve, sep } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath, pathToFileURL } from "node:url";
import { parseArgs } from "node:util";

const repo = fileURLToPath(new URL("..", import.meta.url));
const remote = "/root/corten-bench";
const tag = "corten-bench-remote";
const hour = 3_600_000;
const clientHeavyProfile = "client-heavy-comparison-v1";
const browserGroups = ["fullstack-browser", "recoverable-live", "client-heavy"];
const groups = {
  "json-api": ["json-api", "c-32", 12, "j1", "results/j1", "summary.json", ["--group", "json-api", "--build"]],
  "catalog-page": ["catalog", "c-32", 12, "c1", "results/c1", "summary.json", ["--group", "catalog-page", "--build"]],
  "localized-marketplace": ["marketplace", "c-8", 12, "w1", "results/w1", "summary.json", ["--group", "localized-marketplace", "--build"]],
  "fullstack-browser": ["fullstack-browser", "c-8", 8, "w1", null, "summary.json", ["--build"]],
  "live-delivery": ["live", "c-8", 4, "remote", "results/remote", "summary.json", []],
  "recoverable-live": ["recoverable-live", "c-8", 4, "remote", "results/remote", "coverage.json", []],
  "mixed-production": ["mixed-production", "c-8", 8, "w1", "results/w1", "summary.json", ["--build", "--measure"]],
  "hardening": ["hardening", "c-8", 6, "w1", "results/w1", "summary.json",
    ["--build", "--review", "standalone-remote", "--out", "bench/hardening/results/w1"]],
  "client-heavy": ["client-heavy", "c-8", 3, "remote", null, "result.json", ["--profile", clientHeavyProfile]],
};
const usage = `Usage: node bench/remote.mjs --group <name> [--size <slug>] [--region <slug>]
       [--commit <ref>] [--ssh-key <id>] [--context <name>] [--dry-run] [-- <runner args>]
       node bench/remote.mjs --collect <output-dir>
       node bench/remote.mjs --cleanup --age-hours <hours> [--context <name>] [--dry-run]
Groups: ${Object.keys(groups).join(", ")}`;

const quote = (s) => "'" + String(s).replaceAll("'", "'\\''") + "'";
const shell = (args) => args.map(quote).join(" ");
const show = (args) => console.log(shell(args));
const resultPath = (dir, nested) => nested ? `${remote}/repo/bench/${dir}/${nested}` : `${remote}/results`;
export function command([bin, ...args], { timeout = 90_000, signal, detached } = {}) {
  const limit = AbortSignal.timeout(timeout);
  return new Promise((resolve, reject) => {
    const child = spawn(bin, args, { cwd: repo, signal: signal ? AbortSignal.any([signal, limit]) : limit,
      detached, windowsHide: true, killSignal: "SIGKILL", stdio: ["ignore", "pipe", "pipe"] });
    let stdout = "", stderr = "", failure;
    child.stdout.setEncoding("utf8").on("data", (data) => { stdout += data; });
    child.stderr.setEncoding("utf8").on("data", (data) => { stderr += data; });
    child.on("error", (error) => { failure = error; });
    child.on("close", (code) => {
      if (!failure && code === 0) resolve(stdout.trim());
      else reject(Object.assign(new Error(`${bin} failed (${limit.aborted ? "timeout" : failure?.code ?? code ?? "signal"})`),
        { code, stdout, stderr, timedOut: limit.aborted }));
    });
  });
}

export function options(argv) {
  const separator = argv.indexOf("--");
  const extra = separator < 0 ? [] : argv.slice(separator + 1);
  const strings = ["group", "size", "region", "commit", "ssh-key", "context", "age-hours", "collect"];
  const flags = ["cleanup", "dry-run", "help"];
  const { values: o } = parseArgs({ args: separator < 0 ? argv : argv.slice(0, separator),
    options: Object.fromEntries([...strings.map((key) => [key, { type: "string" }]),
      ...flags.map((key) => [key, { type: "boolean" }])]) });
  if (o.help) return o;
  if (o.collect !== undefined) {
    if (!o.collect || separator !== -1 || Object.keys(o).length !== 1) throw new Error(usage);
    return o;
  } else if (o.cleanup) {
    if (separator !== -1 || ["group", "size", "region", "commit", "ssh-key"].some((key) => o[key] !== undefined)
        || !(Number(o["age-hours"]) > 0) || !Number.isFinite(Number(o["age-hours"]) * hour))
      throw new Error("--cleanup requires a positive --age-hours and no runner options");
  } else {
    if (!Object.hasOwn(groups, o.group) || o["age-hours"] !== undefined) throw new Error(usage);
    for (const key of ["size", "region"])
      if (o[key] !== undefined && !/^[a-z0-9][a-z0-9-]*$/.test(o[key])) throw new Error(`invalid --${key}`);
    if (extra.some((arg) => /^--(?:out|group|build-ref)(?:=|$)/.test(arg)))
      throw new Error("runner output, group and source are set by remote.mjs");
    if (o.group === "localized-marketplace" && extra.some((arg) => /^--part(?:=|$)/.test(arg)))
      throw new Error("remote Marketplace runs the complete group; --part is not supported");
    if (o.group === "client-heavy") {
      const i = extra.findIndex((arg) => /^--profile(?:=|$)/.test(arg));
      if (i !== -1) {
        if (extra[i] !== "--profile" || extra[i + 1] !== clientHeavyProfile ||
            extra.slice(i + 2).some((arg) => /^--profile(?:=|$)/.test(arg)))
          throw new Error(`Client Heavy uses --profile ${clientHeavyProfile} only`);
        extra.splice(i, 2); // The recipe already supplies it.
      }
    }
  }
  if (o.context === "") throw new Error("--context cannot be empty");
  return { ...o, context: o.context ?? "default", extra };
}

export function plan(o, commit, now = new Date(), suffix = randomBytes(4).toString("hex")) {
  const [dir, defaultSize, hours, round, nested, summary, flags] = groups[o.group];
  const size = o.size ?? defaultSize, region = o.region ?? "sfo2";
  const short = commit.slice(0, 10);
  const name = `corten-bench-${o.group}-${short}-${suffix}`;
  const output = `bench/results-remote/${now.toISOString().replaceAll(":", "").replace(".", "-")}-${o.group}-${short}`;
  const result = resultPath(dir, nested);
  let env = [];
  if (o.group === "json-api") {
    env = ["JSON_API_APP_CPUS=1", "JSON_API_API_CPUS=2-3", "JSON_API_LOAD_CPUS=4-7"];
    if (size === "c-32" || size === "c-16") env.splice(2, 1,
      `JSON_API_LOAD_LAYOUT=json-${size.replace("-", "")}-generator-v1`,
      `JSON_API_LOAD_CPUS=${size === "c-32" ? "4-23" : "4-15"}`);
  } else if (o.group === "catalog-page") {
    env = ["CATALOG_APP_CPUS=1", "CATALOG_API_CPUS=2-3", "CATALOG_LOAD_CPUS=4-7"];
    if (size === "c-32" || size === "c-16") env.splice(2, 1,
      `CATALOG_LOAD_LAYOUT=${size.replace("-", "")}-generator-v1`,
      `CATALOG_LOAD_CPUS=${size === "c-32" ? "4-27" : "4-15"}`);
  } else if (o.group === "mixed-production") {
    env = ["MIXED_PRODUCTION_APP_CPUS=1", "MIXED_PRODUCTION_API_CPUS=2-3", "MIXED_PRODUCTION_LOAD_CPUS=4-7"];
  }
  // Pace HTTP-upstream warmups unless the measured runner predates the option or the caller already passed it.
  const pace = o.group === "json-api" && o.paceApiWarmup !== false && !o.extra.includes("--pace-api-warmup")
    ? ["--pace-api-warmup"] : [];
  const run = [...(env.length ? ["env", ...env] : []), "node", `bench/${dir}/run.mjs`, round, ...flags, ...pace,
    ...(!nested ? ["--out", result] : []), ...o.extra];
  return { group: o.group, commit, size, region, name, output, result, summary, hours, run };
}

const doctl = (o, ...args) => ["doctl", "--context", o.context, ...args];
const droplet = (o, ...args) => doctl(o, "compute", "droplet", ...args);
const list = (o) => droplet(o, "list", "--tag-name", tag, "--output", "json");
const get = (o, id) => droplet(o, "get", id, "--output", "json");
const remove = (o, id) => droplet(o, "delete", id, "--force");
const keys = (o) => doctl(o, "compute", "ssh-key", "list", "--output", "json");
const create = (o, p, key) => droplet(o, "create", p.name, "--image", "ubuntu-26-04-x64",
  "--size", p.size, "--region", p.region, "--ssh-keys", key, "--tag-name", tag, "--droplet-agent=false",
  "--output", "json", "--http-retry-max", "0");
const validId = (id) => /^[1-9]\d*$/.test(String(id));
// With --output json, doctl puts the HTTP error envelope on stdout.
function notFound(error, id) {
  let errors;
  try { ({ errors } = JSON.parse(error.stdout)); } catch { return false; }
  const request = Array.isArray(errors) && errors.length === 1 && typeof errors[0]?.detail === "string"
    ? /^GET https:\/\/api\.digitalocean\.com\/v2\/droplets\/([1-9]\d*): 404(?: [^\r\n]*)?$/.exec(errors[0].detail) : null;
  return request?.[1] === id;
}
const json = async (args, opts) => JSON.parse(await command(args, opts));

export async function destroy(o, id, invoke = command, pause = sleep) {
  const deadline = Date.now() + 120_000;
  const remaining = () => deadline - Date.now();
  // A failed GET is not proof of absence. Keep retrying the same ID.
  while (remaining() > 0) {
    try { await invoke(remove(o, id), { timeout: Math.min(20_000, remaining()), detached: true }); }
    catch { console.error(`DELETE not acknowledged for droplet ${id}; checking exact ID`); }
    if (remaining() <= 0) break;
    try { await invoke(get(o, id), { timeout: Math.min(20_000, remaining()), detached: true }); }
    catch (error) {
      if (notFound(error, id)) { console.log(`Droplet ${id} is gone`); return; }
    }
    if (remaining() > 0) await pause(Math.min(5_000, remaining()));
  }
  throw new Error(`Could not verify deletion of droplet ${id}; check the account and retry if present:\n${shell(remove(o, id))}`);
}

async function destroyAll(o, ids, invoke, pause, signal) {
  const failures = [];
  for (const id of ids) {
    signal?.throwIfAborted();
    try { await destroy(o, id, invoke, pause); } catch (error) { failures.push(error.message); }
  }
  if (failures.length) throw new Error(failures.join("\n"));
}

async function findLateCreates(o, name, invoke, pause) {
  // An empty list can precede a late create. Look through the full window,
  // without requiring a tag to be visible yet.
  const scan = droplet(o, "list", "--output", "json");
  const deadline = Date.now() + 180_000;
  const remaining = () => deadline - Date.now();
  const ids = new Set();
  let listed = false;
  while (remaining() > 0) {
    try {
      const rows = JSON.parse(await invoke(scan, { timeout: Math.min(10_000, remaining()), detached: true }));
      if (!Array.isArray(rows)) throw new Error("invalid droplet list");
      for (const row of rows) if (row?.name === name && validId(row.id)) ids.add(String(row.id));
      listed = true;
    } catch { listed = false; }
    if (remaining() > 0) await pause(Math.min(10_000, remaining()));
  }
  if (!listed || !ids.size)
    console.error(`WARNING: create outcome uncertain for ${name}; check this exact name by hand:\n${shell(scan)}`);
  return [...ids];
}

export function oldIds(rows, cutoff) {
  return rows.filter((d) => Array.isArray(d.tags) && d.tags.includes(tag) && Date.parse(d.created_at) < cutoff && validId(d.id))
    .map((d) => String(d.id));
}
async function cleanup(o, signal) {
  const age = Number(o["age-hours"]);
  if (o["dry-run"]) {
    console.log(`# Tagged droplets strictly older than ${age} hours:`);
    [list(o), remove(o, "<id>"), get(o, "<id>")].forEach(show);
    return;
  }
  const cutoff = Date.now() - age * hour;
  await destroyAll(o, oldIds(await json(list(o), { signal }), cutoff), command, sleep, signal);
}

// The archive supplies files; a one-commit Git directory supplies the real HEAD and
// tree objects that the native runners inspect, without fetching from GitHub on the host.
export function sourceCommands(p) {
  const dir = `${p.output}/.upload`, meta = `${dir}/git`;
  return [
    ["git", "--no-replace-objects", "archive", "--format=tar.gz", `--output=${dir}/source.tgz`, p.commit],
    ["git", "-c", "init.templateDir=", "init", "--quiet", "--bare", meta],
    ["git", "-C", meta, "fetch", "--quiet", "--depth=1", "--no-tags", pathToFileURL(repo).href, p.commit],
    ["tar", "-czf", `${dir}/git.tgz`, "-C", meta, "."],
  ];
}

export function job(p) {
  return `#!/bin/bash
if [[ \${1:-} != run ]]; then
  # Only the first start runs the job: the launcher repeats one that was not acknowledged.
  # The job's processes inherit the lock, so it is held for as long as any of them lives.
  exec 9>${remote}/lock
  flock -n 9 && mkdir ${remote}/started 2>/dev/null || exit 0
  started=$(date -u +%FT%TZ)
  timeout -k 30s ${p.hours}h bash "$0" run
  code=$?
  printf '%s %s %s\\n' "$code" "$started" "$(date -u +%FT%TZ)" > ${remote}/status.tmp
  if [[ -f ${remote}/cpu ]]; then
    printf 'CPU %s\\n' "$(<${remote}/cpu)" >> ${remote}/status.tmp
  fi
  mv ${remote}/status.tmp ${remote}/status
  exit "$code"
fi
set -euo pipefail
umask 022
cd ${remote}
mkdir -p repo/.git
tar -xf source.tgz -C repo
tar -xf git.tgz -C repo/.git
rm source.tgz git.tgz
cloud-init status --wait
${browserGroups.includes(p.group) ? `# Each Docker container would add and remove an IPv6 link-local address on the host, and a
# host address change can make Chromium abort in-flight requests about 2 s later. Keep new interfaces IPv4-only.
sysctl -qw net.ipv6.conf.default.disable_ipv6=1
` : ""}printf 'ClientAliveInterval 30\\nClientAliveCountMax 2\\n' > /etc/ssh/sshd_config.d/00-corten-bench.conf
/usr/sbin/sshd -t
systemctl reload ssh.service
export DEBIAN_FRONTEND=noninteractive
apt-get -o Acquire::Retries=3 update -qq
apt-get install -y -qq ca-certificates curl docker.io docker-buildx git
systemctl enable --now docker
cd repo
if ! git --no-lazy-fetch --version; then
  apt-get install -y -qq build-essential gpg gpgv libcurl4-gnutls-dev libexpat1-dev libpcre2-dev libssl-dev perl pkg-config xz-utils zlib1g-dev
  mkdir ../git-build
  (cd ../git-build; sh ../repo/scripts/benchmark-evidence-git.sh; tar -xf git.tar
    cd git-*/
    make -j4 prefix=/usr/local NO_RUST=1 NO_GETTEXT=1 NO_TCLTK=1 NO_GITWEB=1 USE_LIBPCRE2=1 install)
  rm -rf ../git-build
fi
git config core.bare false
git config core.filemode true
git config core.symlinks true
git update-ref --no-deref HEAD ${p.commit}
git reset --mixed --quiet HEAD
test "$(git rev-parse HEAD)" = ${p.commit}
test -z "$(git status --porcelain)"
version=$(cat .node-version)
node_tar=node-v$version-linux-x64.tar.xz
curl -fsSL --retry 3 "https://nodejs.org/dist/v$version/$node_tar" -o "../$node_tar"
curl -fsSL --retry 3 "https://nodejs.org/dist/v$version/SHASUMS256.txt" -o ../node-checksums
(cd ..; awk -v file="$node_tar" '$2 == file' node-checksums | sha256sum -c -)
tar -xf "../$node_tar" -C /usr/local --strip-components=1
# Keep the version log and record optional guest facts in the same invocation.
node -e '
  console.log(process.version);
  try {
    const cpu = process.arch + " " + (require("node:os").cpus()[0]?.model ?? "");
    require("node:fs").writeFileSync("../cpu", cpu);
  } catch { /* Hardware metadata must not decide whether the group runs. */ }
'
docker --version
npm ci --no-audit --no-fund
${p.group === "fullstack-browser" ? `upstream=$(grep -oE 'node:[[:alnum:].-]+@sha256:[a-f0-9]{64}' bench/fullstack-browser/run.mjs | sort -u)
docker pull "$upstream"` : ""}
${p.group === "client-heavy" ? `npm --prefix bench/browser ci --no-audit --no-fund
apt-get install -y -qq build-essential
curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal
export PATH="/root/.cargo/bin:$PATH"` : ""}
${browserGroups.includes(p.group)
    ? "npx --no-install playwright install --with-deps chromium" : ""}
${["catalog-page", "json-api"].includes(p.group) ? "node bench/catalog/fixtures.mjs" : ""}
${["localized-marketplace", "json-api"].includes(p.group) ? "node bench/marketplace/fixtures.mjs" : ""}
exec ${shell(p.run)}
`;
}

export function transport(p, ip, pinned = false) {
  const login = `root@${ip}`, dir = `${p.output}/.upload`;
  const flags = ["-o", "BatchMode=yes", "-o", "ConnectTimeout=10", "-o", "ControlPath=none",
    "-o", "ServerAliveInterval=15", "-o", "ServerAliveCountMax=2",
    "-o", `StrictHostKeyChecking=${pinned ? "yes" : "accept-new"}`, "-o", `UserKnownHostsFile=${dir}/known_hosts`,
    ...(pinned ? ["-o", "GlobalKnownHostsFile=none"] : [])];
  const ssh = (script) => ["ssh", ...flags, login, script];
  const scp = (...args) => ["scp", ...flags, ...args];
  return {
    ready: ssh(`umask 077; mkdir -p ${remote}`),
    upload: scp(...["source.tgz", "git.tgz", "job.sh"].map((file) => `${dir}/${file}`), `${login}:${remote}/`),
    // Refused when an earlier start's job died without a status: started, its lock free, no status.
    start: ssh(`cd ${remote}; if test -d started && flock -n lock true && test ! -f status; then ` +
      "echo 'The job died before it wrote a status' >&2; exit 1; fi; " +
      `nohup bash ${remote}/job.sh >>${remote}/run.log 2>&1 </dev/null &`),
    status: ssh(`if test -f ${remote}/status; then cat ${remote}/status; else echo running; fi`),
    log: scp(`${login}:${remote}/run.log`, `${p.output}/run.log`),
    // One archive: copying tens of thousands of small files one by one takes hours.
    pack: ssh(`tar -czf ${remote}/results.tgz -C ${quote(p.result)} .`),
    results: scp(`${login}:${remote}/results.tgz`, `${dir}/results.tgz`),
    unpack: ["tar", "-xzf", `${dir}/results.tgz`, "-C", `${p.output}/results`],
  };
}

const publicIp = (host) => host?.networks?.v4?.find((n) => n.type === "public")?.ip_address;
const localPath = (p, path) => resolve(repo, p.output, path);

function saveReceipt(p, receipt) {
  const path = localPath(p, "remote.json");
  writeFileSync(`${path}.tmp`, JSON.stringify(receipt, null, 2) + "\n", { flush: true });
  renameSync(`${path}.tmp`, path);
}

async function download(p, receipt, wire, signal, invoke, pause, requireStatus = false, beforeOverwrite = () => {}) {
  // On recovery the deadline may have passed while the finished host was unattended.
  do {
    let status;
    try { status = await invoke(wire.status, { signal, timeout: 20_000 }); }
    catch (error) {
      signal.throwIfAborted();
      if (error.code !== 255 && !error.timedOut) throw error;
    }
    if (status && status !== "running") {
      const [terminal, hardware, extra] = status.split("\n", 3);
      const [code, start, end] = /^([0-9]{1,3}) (\S+) (\S+)$/.exec(terminal)?.slice(1) ?? [];
      if (!code || Number(code) > 255 || ![start, end].every((date) => Number.isFinite(Date.parse(date))))
        throw new Error("invalid remote exit status");
      receipt.exitCode = Number(code);
      receipt.startedAt = start;
      receipt.endedAt = end;
      const cpu = extra === undefined ? /^CPU (\w+)(?: (.+))?$/.exec(hardware ?? "") : null;
      receipt.architecture = cpu?.[1];
      receipt.cpuModel = cpu?.[2];
      break;
    }
    if (Date.now() >= receipt.pollUntil) break;
    await pause(30_000, undefined, { signal });
  } while (Date.now() < receipt.pollUntil);

  const noStatus = "wall-clock limit passed without a remote exit status";
  if (requireStatus && receipt.exitCode === null) throw new Error(noStatus);
  beforeOverwrite();
  receipt.endedAt ??= new Date().toISOString();
  const errors = [];
  const copy = async (args, timeout) => {
    try { await invoke(args, { signal, timeout }); }
    catch {
      await pause(5_000, undefined, { signal });
      await invoke(args, { signal, timeout });
    }
  };
  try { await copy(wire.log, 120_000); }
  catch { errors.push("could not download log"); }
  try {
    await invoke(wire.pack, { signal, timeout: 30 * 60_000 });
    await copy(wire.results, 30 * 60_000);
    mkdirSync(localPath(p, "results"), { recursive: true });
    await invoke(wire.unpack, { signal, timeout: 30 * 60_000 });
  } catch { errors.push("could not download results"); }
  if (existsSync(localPath(p, `results/${p.summary}`))) receipt.summary = `results/${p.summary}`;
  if (errors.length) throw new Error(errors.join("; "));
  if (receipt.exitCode === null) throw new Error(noStatus);
  return receipt.exitCode;
}

async function retire(o, p, ids, invoke, pause) {
  try {
    await destroyAll(o, ids, invoke, pause);
    rmSync(localPath(p, ".upload"), { recursive: true, force: true });
  } finally {
    console.log(`Output: ${p.output}`);
  }
}

async function collect(output, signal, invoke, pause) {
  const relativeOutput = relative(repo, resolve(output)).split(sep).join("/");
  if (isAbsolute(relativeOutput)) throw new Error("--collect requires an output directory on the checkout's drive");
  const receipt = JSON.parse(readFileSync(resolve(repo, relativeOutput, "remote.json"), "utf8"));
  const { group, commit, context, dropletId: id, ip, name, pollUntil } = receipt ?? {};
  if (!Object.hasOwn(groups, group) || typeof commit !== "string" || !/^[a-f0-9]{40}$/.test(commit) ||
      typeof context !== "string" || !context || typeof id !== "string" || !validId(id) ||
      typeof name !== "string" || !isIPv4(ip ?? "") || !Number.isSafeInteger(pollUntil)) {
    throw new Error("remote.json does not identify a started run");
  }
  if (!new RegExp(`^corten-bench-${group}-${commit.slice(0, 10)}-[a-f0-9]{8}$`).test(name))
    throw new Error("saved droplet name does not match the receipt group and commit");
  const [dir, , , , nested, summary] = groups[group];
  const p = { output: `./${relativeOutput}`, result: resultPath(dir, nested), summary };
  const o = { context };
  let host;
  try { [host] = JSON.parse(await invoke(get(o, id), { signal })); }
  catch (error) {
    if (!notFound(error, id)) throw error;
    if (!Number.isInteger(receipt.exitCode) || !statSync(localPath(p, "results"), { throwIfNoEntry: false })?.isDirectory())
      throw new Error(`Droplet ${id} is gone and the results are lost`);
    await retire(o, p, [], invoke, pause);
    return receipt.exitCode;
  }
  if (String(host?.id) !== id || host.name !== name || publicIp(host) !== ip ||
      !Array.isArray(host.tags) || !host.tags.includes(tag))
    throw new Error("saved droplet identity does not match the provider");
  if (!existsSync(localPath(p, ".upload/known_hosts"))) throw new Error("missing saved SSH host key");
  receipt.exitCode = receipt.endedAt = receipt.summary = null;
  // Once the host reports a status, mark the saved receipt incomplete before overwriting any results,
  // so a failed unpack cannot leave a stale success behind.
  const incomplete = () => saveReceipt(p, { ...receipt, exitCode: null, endedAt: null, summary: null });
  const code = await download(p, receipt, transport(p, ip, true), signal, invoke, pause, true, incomplete);
  saveReceipt(p, receipt);
  await retire(o, p, [id], invoke, pause);
  return code;
}

export async function run(o, signal, invoke = command, pause = sleep) {
  if (o.collect !== undefined) return collect(o.collect, signal, invoke, pause);
  const read = async (args, opts) => JSON.parse(await invoke(args, opts));
  const commit = await invoke(["git", "--no-replace-objects", "rev-parse", "--verify", "--end-of-options",
    `${o.commit ?? "origin/main"}^{commit}`], { signal });
  let paceApiWarmup = true;
  if (o.group === "json-api") {
    try {
      await invoke(["git", "--no-replace-objects", "grep", "--quiet", "--fixed-strings", "-e", "--pace-api-warmup", commit,
        "--", "bench/json-api/contract.mjs"], { signal });
    } catch (error) {
      if (error.code !== 1) throw error; // exit 1 is "no match"; anything else is a failed probe
      paceApiWarmup = false;
    }
    if (!paceApiWarmup && o.extra.includes("--pace-api-warmup"))
      throw new Error("--pace-api-warmup is not supported by the JSON API runner at the selected commit");
  }
  const p = plan({ ...o, paceApiWarmup }, commit);
  let key = o["ssh-key"] ?? process.env.DOCTL_SSH_KEY_ID;
  if (key !== undefined && !validId(key)) throw new Error("--ssh-key must be a numeric DigitalOcean key ID");
  if (o["dry-run"]) {
    sourceCommands(p).forEach(show);
    if (!key) show(keys(o));
    show(create(o, p, key ?? "<ssh-key-id>"));
    show(get(o, "<id>"));
    console.log(`# job.sh: ${p.hours}h wall limit; runs ${shell(p.run)}`);
    Object.values(transport(p, "<public-ip>")).forEach(show);
    [remove(o, "<id>"), get(o, "<id>")].forEach(show);
    return;
  }
  if (!key) {
    const available = await read(keys(o), { signal });
    if (available.length !== 1 || !validId(available[0].id)) throw new Error("Specify --ssh-key (account must have exactly one key to autodetect)");
    key = String(available[0].id);
  }
  const local = (name) => localPath(p, name);
  mkdirSync(resolve(repo, "bench/results-remote"), { recursive: true });
  mkdirSync(local("."));
  const receipt = { group: p.group, commit, size: p.size, region: p.region, name: p.name,
    context: o.context, dropletId: null, ip: null, startedAt: null, endedAt: null, exitCode: null, summary: null };
  let id, ids = [], downloading = false, downloaded = false;
  try {
    mkdirSync(local(".upload"), { mode: 0o700 });
    for (const args of sourceCommands(p)) await invoke(args, { signal, timeout: 15 * 60_000 });
    writeFileSync(local(".upload/job.sh"), job(p));
    signal.throwIfAborted();
    // Finish the create response on Ctrl-C, so finally still has the ID to delete.
    try {
      const [created] = await read(create(o, p, key), { detached: true });
      if (created?.name !== p.name || !validId(created.id)) throw new Error("create returned no matching ID");
      id = String(created.id);
      ids = [id];
      const ip = publicIp(created);
      if (isIPv4(ip ?? "")) receipt.ip = ip;
    } catch {
      ids = await findLateCreates(o, p.name, invoke, pause);
      if (ids.length === 1) receipt.dropletId = ids[0];
      throw new Error(`create not acknowledged for ${p.name}; cleaning up any matching droplets`);
    }
    receipt.dropletId = id;
    saveReceipt(p, receipt);
    console.log(`Created droplet ${id} (${p.name})`);
    let wire;
    for (let i = 0; i < 30; i++) {
      signal.throwIfAborted();
      const [host] = await read(get(o, id), { signal });
      const ip = publicIp(host);
      if (String(host?.id) === id && host.status === "active" && isIPv4(ip ?? "")) {
        if (receipt.ip !== ip) {
          receipt.ip = ip;
          saveReceipt(p, receipt);
        }
        wire = transport(p, ip);
        try { await invoke(wire.ready, { signal, timeout: 15_000 }); break; }
        catch (error) { if (error.code !== 255 && !error.timedOut) throw error; }
        wire = undefined;
      }
      await pause(10_000, undefined, { signal });
    }
    if (!wire) throw new Error("droplet did not become reachable over SSH");
    await invoke(wire.upload, { signal, timeout: 15 * 60_000 });
    receipt.startedAt = new Date().toISOString();
    // Save before SSH can dispatch the detached job, with the three minutes that sending it again can take.
    // After acknowledgment keep the original poll budget.
    receipt.pollUntil = Date.parse(receipt.startedAt) + p.hours * hour + 4 * 60_000;
    saveReceipt(p, receipt);
    // A lost connection does not say whether the command arrived, so send it again: the guest ignores a repeat.
    for (let tries = 1; ; tries++) {
      try { await invoke(wire.start, { signal, timeout: 20_000 }); break; }
      catch (error) {
        signal.throwIfAborted();
        if ((error.code !== 255 && !error.timedOut) || tries === 6) throw error;
      }
      await pause(10_000, undefined, { signal });
    }
    downloading = true;
    receipt.pollUntil = Date.now() + p.hours * hour + 60_000;
    saveReceipt(p, receipt);
    const code = await download(p, receipt, wire, signal, invoke, pause);
    downloading = false;
    downloaded = true;
    return code;
  } finally {
    if (downloading && !signal.aborted) {
      console.error(`Retry: node bench/remote.mjs --collect ${p.output}`);
    } else {
      if (downloading) receipt.exitCode = null; // A cancelled unpack can leave a partial results directory.
      receipt.endedAt ??= new Date().toISOString();
      let saved = false;
      try {
        saveReceipt(p, receipt);
        saved = true;
      } finally {
        // Keep collected results and the host until their receipt is saved.
        if (saved || !downloaded) await retire(o, p, ids, invoke, pause);
        else console.error(`Retry: node bench/remote.mjs --collect ${p.output}`);
      }
    }
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  const stop = new AbortController();
  const interrupt = () => stop.abort();
  process.on("SIGINT", interrupt);
  process.on("SIGTERM", interrupt);
  try {
    const o = options(process.argv.slice(2));
    if (o.help) console.log(usage);
    else if (o.cleanup) await cleanup(o, stop.signal);
    else process.exitCode = await run(o, stop.signal) ?? 0;
  } catch (error) {
    console.error(error.message);
    process.exitCode = stop.signal.aborted ? 130 : 1;
  } finally {
    process.off("SIGINT", interrupt);
    process.off("SIGTERM", interrupt);
    if (stop.signal.aborted && !process.exitCode) process.exitCode = 130;
  }
}
