// Live updates to many clients: each app on one CPU and 1 GiB, one at a time, its clients in a
// container on the other cores (client.mjs). README.md says what is measured. A round is five
// passes, each starting with a different app; results/<round>/summary.json keeps every pass.
// Usage: node bench/live/run.mjs <round> [--apps corten,gin] [--clients 1000,10000] [--passes 5] [--seconds 20]
import { spawnSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { k6Net } from "../fullstack/apps.mjs";
import { selectedApps } from "../workloads/registry.mjs";

const repo = fileURLToPath(new URL("../..", import.meta.url));
const node = "node:26.15.1-trixie-slim@sha256:a74d637856659a6f5bb7e8e815a0c9c0be1901711ae0d0279c1e8a53e8d0c27e";
const labels = ["--label", "agent.owner=codex", "--label", "agent.task=bench-live"];
const sse = { transport: "sse", path: "/live/prices" };
const connections = {
  corten: { transport: "feed", path: "/live/feed" },
  phoenix: { transport: "phoenix", path: "/socket/websocket?vsn=2.0.0" },
};

const { values, positionals: [round] } = parseArgs({ allowPositionals: true, options: {
  apps: { type: "string", default: selectedApps("live-delivery").join(",") }, clients: { type: "string", default: "1000,10000" },
  passes: { type: "string", default: "5" }, seconds: { type: "string", default: "20" },
} });
if (!/^[\w-]+$/.test(round ?? "")) throw new Error("name the round: node bench/live/run.mjs <round>");
const network = `corten-live-${round}`, app = `${network}-app`, load = `${network}-load`;
const apps = values.apps.split(","), out = fileURLToPath(new URL(`results/${round}/`, import.meta.url));
function docker(args, timeout = 60_000) {
  const { status, stdout, stderr, error } = spawnSync("docker", args, { cwd: repo, encoding: "utf8", timeout, maxBuffer: 2 ** 26 });
  if (status !== 0) throw new Error(`docker ${args[0]}: ${error?.message ?? stderr.slice(-2000)}`);
  return stdout.trim();
}
const attempt = (args) => { try { return docker(args); } catch { return ""; } };

const loadCpus = Number(docker(["info", "--format", "{{.NCPU}}"])) - 2; // CPU 0 is the host's and CPU 1 the app's
if (loadCpus < 2) throw new Error("the load needs at least two CPUs beside the app's");
const settings = { rate: 10, warm: 5, seconds: Number(values.seconds), clients: values.clients.split(",").map(Number), threads: loadCpus - 1 };
const commit = spawnSync("git", ["rev-parse", "HEAD"], { cwd: repo, encoding: "utf8" }).stdout.trim();
const summary = { group: "live-delivery", commit, round, settings, complete: false, passes: [] };

function measure(name) {
  attempt(["rm", "-f", "-v", app, load]);
  try {
    docker(["run", "-d", "--name", app, ...labels, "--network", network, "--cpuset-cpus", "1", "--memory", "1g", "--memory-swap", "1g",
      "--ulimit", "nofile=1048576:1048576", "-e", "PORT=8080", "-e", `HOSTS=${app}`, "-e", "ITEM_SOURCE=none", "-e", "API_BASE=http://localhost:1",
      `cb-live-${name}`]);
    // Any answer means it is listening: a GET of the publish route is a 404 or 405.
    const ready = `for (let i = 0; ; i++) try { await fetch("http://${app}:8080/live/publish"); break } catch (e) { if (i > 300) throw e; await new Promise((r) => setTimeout(r, 200)) }`;
    docker(["run", "--rm", ...labels, "--network", network, node, "node", "--input-type=module", "-e", ready], 120_000);
    const client = { container: app, base: `http://${app}:8080`, ...(connections[name] ?? sse), ...settings };
    return JSON.parse(docker(["run", "--rm", "--name", load, ...labels, "--network", network, "--cpuset-cpus", `2-${loadCpus + 1}`, ...k6Net,
      "--ulimit", "nofile=1048576:1048576", "-v", "/var/run/docker.sock:/var/run/docker.sock", "-v", `${repo}/bench/live:/live:ro`,
      node, "node", "/live/client.mjs", JSON.stringify(client)], 15 * 60_000));
  } catch (error) {
    const state = attempt(["inspect", "-f", "{{.State.Status}}, out of memory: {{.State.OOMKilled}}", app]);
    return { error: `${error.message}\napp ${state}\n${attempt(["logs", "--tail", "20", app])}` };
  } finally {
    attempt(["rm", "-f", "-v", app, load]); // a timed-out load client outlives its command
  }
}

mkdirSync(out, { recursive: true });
const save = () => writeFileSync(`${out}summary.json`, JSON.stringify(summary, null, 1) + "\n");
docker(["pull", "-q", node], 10 * 60_000); // so no pass waits for it
for (const name of apps) {
  console.log(`building ${name}`);
  const build = () => docker(["build", ...labels, "-t", `cb-live-${name}`,
    ...(name === "corten" ? ["-f", "bench/live/apps/corten/Dockerfile", "."] : [`bench/fullstack/apps/${name}`])], 40 * 60_000);
  // Nothing is measured yet, so a download that failed once is tried again, on the layers already built.
  try { build(); } catch (error) {
    console.error(`building ${name} again in 30 s: ${error.message}`);
    await new Promise(done => setTimeout(done, 30_000));
    build();
  }
}
attempt(["network", "rm", network]);
docker(["network", "create", ...labels, network]);
try {
  for (let pass = 0; pass < Number(values.passes); pass += 1) {
    const results = {};
    summary.passes.push(results);
    for (let i = 0; i < apps.length; i += 1) {
      const name = apps[(i + pass) % apps.length];
      results[name] = measure(name);
      console.log(`pass ${pass + 1} ${name}: ${JSON.stringify(results[name])}`);
      save();
    }
  }
  summary.complete = summary.passes.every((results) => Object.values(results).every((r) => !r.error));
  save();
} finally {
  attempt(["network", "rm", network]);
}
if (!summary.complete) process.exitCode = 1;
