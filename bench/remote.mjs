import { spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import { existsSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { isIPv4 } from "node:net";
import { resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath, pathToFileURL } from "node:url";
import { parseArgs } from "node:util";

const repo = fileURLToPath(new URL("..", import.meta.url));
const remote = "/root/corten-bench";
const tag = "corten-bench-remote";
const hour = 3_600_000;
const groups = {
  "json-api": ["json-api", "c-32", 12, "j1", "results/j1", "summary.json", ["--group", "json-api", "--build"]],
  "catalog-page": ["catalog", "c-32", 12, "c1", "results/c1", "summary.json", ["--group", "catalog-page", "--build"]],
  "localized-marketplace": ["marketplace", "c-8", 12, "w1", "results/w1", "summary.json", ["--group", "localized-marketplace", "--build"]],
  "fullstack-browser": ["fullstack-browser", "c-8", 8, "w1", null, "summary.json", ["--build"]],
  "live-delivery": ["live", "c-8", 4, "remote", "results/parity/remote", "coverage.json", ["--group", "live-delivery", "--build", "--profile", "native-feed", "--measure"]],
  "recoverable-live": ["recoverable-live", "c-8", 4, "remote", "results/remote", "coverage.json", ["--build", "--profile", "native-feed", "--measure"]],
  "mixed-production": ["mixed-production", "c-8", 8, "w1", "results/w1", "summary.json", ["--build", "--measure"]],
  "hardening": ["hardening", "c-8", 6, "remote", "results/remote", "summary.json",
    ["--build", "--review", "standalone-remote", "--out", "bench/hardening/results/remote"]],
  "client-heavy": ["client-heavy", "c-8", 3, "remote", null, "result.json", []],
};
const usage = `Usage: node bench/remote.mjs --group <name> [--size <slug>] [--region <slug>]
       [--commit <ref>] [--ssh-key <id>] [--context <name>] [--dry-run] [-- <runner args>]
       node bench/remote.mjs --cleanup --age-hours <hours> [--context <name>] [--dry-run]
Groups: ${Object.keys(groups).join(", ")}`;

const quote = (s) => "'" + String(s).replaceAll("'", "'\\''") + "'";
const shell = (args) => args.map(quote).join(" ");
const show = (args) => console.log(shell(args));
function command([bin, ...args], { timeout = 90_000, signal, detached } = {}) {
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
  const strings = ["group", "size", "region", "commit", "ssh-key", "context", "age-hours"];
  const flags = ["cleanup", "dry-run", "help"];
  const { values: o } = parseArgs({ args: separator < 0 ? argv : argv.slice(0, separator),
    options: Object.fromEntries([...strings.map((key) => [key, { type: "string" }]),
      ...flags.map((key) => [key, { type: "boolean" }])]) });
  if (o.help) return o;
  if (o.cleanup) {
    if (separator !== -1 || ["group", "size", "region", "commit", "ssh-key"].some((key) => o[key] !== undefined)
        || !(Number(o["age-hours"]) > 0) || !Number.isFinite(Number(o["age-hours"]) * hour))
      throw new Error("--cleanup requires a positive --age-hours and no runner options");
  } else {
    if (!Object.hasOwn(groups, o.group) || o["age-hours"] !== undefined) throw new Error(usage);
    for (const key of ["size", "region"])
      if (o[key] !== undefined && !/^[a-z0-9][a-z0-9-]*$/.test(o[key])) throw new Error(`invalid --${key}`);
    if (extra.some((arg) => /^--(?:out|group|build-ref)(?:=|$)/.test(arg)))
      throw new Error("runner output, group and source are set by remote.mjs");
  }
  return { ...o, extra };
}

export function plan(o, commit, now = new Date(), suffix = randomBytes(4).toString("hex")) {
  const [dir, defaultSize, hours, round, nested, summary, flags] = groups[o.group];
  const size = o.size ?? defaultSize, region = o.region ?? "sfo2";
  const short = commit.slice(0, 10);
  const name = `corten-bench-${o.group}-${short}-${suffix}`;
  const output = `bench/results-remote/${now.toISOString().replaceAll(":", "").replace(".", "-")}-${o.group}-${short}`;
  const result = nested ? `${remote}/repo/bench/${dir}/${nested}` : `${remote}/results`;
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
  }
  const run = [...(env.length ? ["env", ...env] : []), "node", `bench/${dir}/run.mjs`, round, ...flags,
    ...(!nested ? ["--out", result] : []), ...o.extra];
  return { group: o.group, commit, size, region, name, output, result, summary, hours, run };
}

const doctl = (o, ...args) => ["doctl", ...(o.context ? ["--context", o.context] : []), ...args];
const droplet = (o, ...args) => doctl(o, "compute", "droplet", ...args);
const list = (o) => droplet(o, "list", "--tag-name", tag, "--output", "json");
const get = (o, id) => droplet(o, "get", id, "--output", "json");
const remove = (o, id) => droplet(o, "delete", id, "--force");
const keys = (o) => doctl(o, "compute", "ssh-key", "list", "--output", "json");
const create = (o, p, key) => droplet(o, "create", p.name, "--image", "ubuntu-24-04-x64",
  "--size", p.size, "--region", p.region, "--ssh-keys", key, "--tag-name", tag, "--droplet-agent=false",
  "--output", "json", "--http-retry-max", "0");
const validId = (id) => /^[1-9]\d*$/.test(String(id));
// doctl writes its error to stdout under --output json and to stderr otherwise.
const notFound = (error, id) =>
  new RegExp(`(?:GET|DELETE) https?://[^\\s"]+/v2/droplets/${id}: 404(?:\\s|$)`).test(`${error.stderr ?? ""}\n${error.stdout ?? ""}`);
const json = async (args, opts) => JSON.parse(await command(args, opts));

export async function destroy(o, id, invoke = command, pause = sleep) {
  // An unacknowledged DELETE may still have worked. Only an exact-ID 404 proves absence.
  try { await invoke(remove(o, id), { detached: true }); } catch (error) {
    if (!notFound(error, id)) console.error(`DELETE not acknowledged for droplet ${id}; checking exact ID`);
  }
  for (let i = 0; i < 6; i++) {
    try { await invoke(get(o, id), { timeout: 20_000, detached: true }); }
    catch (error) { if (notFound(error, id)) { console.log(`Droplet ${id} is gone`); return; } }
    if (i < 5) await pause(5_000);
  }
  throw new Error(`could not verify deletion of droplet ${id}; check the account before retrying`);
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
  const failures = [];
  for (const id of oldIds(await json(list(o), { signal }), cutoff)) {
    signal.throwIfAborted();
    try { await destroy(o, id); } catch (error) { failures.push(error.message); }
  }
  if (failures.length) throw new Error(failures.join("\n"));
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
  started=$(date -u +%FT%TZ)
  timeout -k 30s ${p.hours}h bash "$0" run
  code=$?
  printf '%s %s %s\\n' "$code" "$started" "$(date -u +%FT%TZ)" > ${remote}/status.tmp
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
node --version
docker --version
npm ci --no-audit --no-fund
${p.group === "fullstack-browser" ? `npm --prefix bench ci --no-audit --no-fund
upstream=$(grep -oE 'node:[[:alnum:].-]+@sha256:[a-f0-9]{64}' bench/fullstack-browser/run.mjs | sort -u)
docker pull "$upstream"` : ""}
${p.group === "client-heavy" ? `npm --prefix bench/browser ci --no-audit --no-fund
apt-get install -y -qq build-essential
curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal
export PATH="/root/.cargo/bin:$PATH"` : ""}
${["fullstack-browser", "live-delivery", "recoverable-live", "client-heavy"].includes(p.group)
    ? "npx --no-install playwright install --with-deps chromium" : ""}
${["catalog-page", "json-api"].includes(p.group) ? "node bench/catalog/fixtures.mjs" : ""}
${["localized-marketplace", "json-api"].includes(p.group) ? "node bench/marketplace/fixtures.mjs" : ""}
exec ${shell(p.run)}
`;
}

export function transport(p, ip) {
  const login = `root@${ip}`, dir = `${p.output}/.upload`;
  const flags = ["-o", "BatchMode=yes", "-o", "ConnectTimeout=10", "-o", "ServerAliveInterval=15",
    "-o", "StrictHostKeyChecking=accept-new", "-o", `UserKnownHostsFile=${dir}/known_hosts`];
  const ssh = (script) => ["ssh", ...flags, login, script];
  const scp = (...args) => ["scp", ...flags, ...args];
  return {
    ready: ssh(`umask 077; mkdir -p ${remote}`),
    upload: scp(...["source.tgz", "git.tgz", "job.sh"].map((file) => `${dir}/${file}`), `${login}:${remote}/`),
    start: ssh(`nohup bash ${remote}/job.sh >${remote}/run.log 2>&1 </dev/null &`),
    status: ssh(`if test -f ${remote}/status; then cat ${remote}/status; else echo running; fi`),
    log: scp(`${login}:${remote}/run.log`, `${p.output}/run.log`),
    // One archive: copying tens of thousands of small files one by one takes hours.
    pack: ssh(`tar -czf ${remote}/results.tgz -C ${quote(p.result)} .`),
    results: scp(`${login}:${remote}/results.tgz`, `${dir}/results.tgz`),
    unpack: ["tar", "-xzf", `${dir}/results.tgz`, "-C", `${p.output}/results`],
  };
}

export async function run(o, signal, invoke = command, pause = sleep) {
  const read = async (args, opts) => JSON.parse(await invoke(args, opts));
  const commit = await invoke(["git", "--no-replace-objects", "rev-parse", "--verify", "--end-of-options",
    `${o.commit ?? "origin/main"}^{commit}`], { signal });
  const p = plan(o, commit);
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
  const upload = `${p.output}/.upload`;
  const local = (name) => resolve(repo, p.output, name);
  mkdirSync(resolve(repo, "bench/results-remote"), { recursive: true });
  mkdirSync(local("."));
  const receipt = { group: p.group, commit, size: p.size, region: p.region, name: p.name, startedAt: null, endedAt: null, exitCode: null, summary: null };
  let id;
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
    } catch {
      const rows = await read(list(o), { detached: true }).catch(() => []);
      const matches = rows.filter((d) => d.name === p.name && Array.isArray(d.tags) && d.tags.includes(tag) && validId(d.id));
      if (matches.length !== 1) throw new Error(`create outcome unknown for ${p.name}; check the exact name or use --cleanup later`);
      id = String(matches[0].id);
      receipt.dropletId = id;
      throw new Error(`create not acknowledged; removing recovered droplet ${id}`);
    }
    receipt.dropletId = id;
    console.log(`Created droplet ${id} (${p.name})`);
    let wire;
    for (let i = 0; i < 30; i++) {
      signal.throwIfAborted();
      const [host] = await read(get(o, id), { signal });
      const ip = host?.networks?.v4?.find((n) => n.type === "public")?.ip_address;
      if (String(host?.id) === id && host.status === "active" && isIPv4(ip ?? "")) {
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
    await invoke(wire.start, { signal });
    const deadline = Date.now() + p.hours * hour + 60_000;
    while (Date.now() < deadline) {
      let status;
      try { status = await invoke(wire.status, { signal, timeout: 20_000 }); }
      catch (error) {
        signal.throwIfAborted();
        if (error.code !== 255 && !error.timedOut) throw error;
      }
      if (status && status !== "running") {
        const [code, start, end] = /^([0-9]{1,3}) (\S+) (\S+)$/.exec(status)?.slice(1) ?? [];
        if (!code || Number(code) > 255 || ![start, end].every((date) => Number.isFinite(Date.parse(date))))
          throw new Error("invalid remote exit status");
        receipt.exitCode = Number(code);
        receipt.startedAt = start;
        receipt.endedAt = end;
        break;
      }
      await pause(30_000, undefined, { signal });
    }
    receipt.endedAt ??= new Date().toISOString();
    const errors = [];
    try { await invoke(wire.log, { signal, timeout: 120_000 }); }
    catch { errors.push("could not download log"); }
    try {
      await invoke(wire.pack, { signal, timeout: 30 * 60_000 });
      await invoke(wire.results, { signal, timeout: 30 * 60_000 });
      mkdirSync(local("results"));
      await invoke(wire.unpack, { signal, timeout: 30 * 60_000 });
    } catch { errors.push("could not download results"); }
    if (existsSync(local(`results/${p.summary}`))) receipt.summary = `results/${p.summary}`;
    if (errors.length) throw new Error(errors.join("; "));
    if (receipt.exitCode === null) throw new Error("wall-clock limit passed without a remote exit status");
    return receipt.exitCode;
  } finally {
    try {
      if (id) await destroy(o, id, invoke, pause);
    } finally {
      receipt.endedAt ??= new Date().toISOString();
      writeFileSync(local("remote.json"), JSON.stringify(receipt, null, 2) + "\n");
      rmSync(resolve(repo, upload), { recursive: true, force: true });
      console.log(`Output: ${p.output}`);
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
