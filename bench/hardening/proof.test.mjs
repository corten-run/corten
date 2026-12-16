import assert from "node:assert/strict";
import { after, test } from "node:test";
import { execFileSync } from "node:child_process";
import { mkdtempSync, mkdirSync, writeFileSync, readFileSync, rmSync, linkSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { appSourceRows, budgets, parseArgs } from "./plan.mjs";
import { nginxConf, edgeOffset } from "../fullstack/edge.mjs";
import { qualificationSettings } from "../marketplace/feature-contract.mjs";
import { committedInputs, sourceGit, savedFiles, snapshotDependencies, verifyOwnedReceipts, readyScript, buildNativeImage, digest, verifyNativeLimits, proxyConfig } from "./evidence.mjs";
import { ownedCleanupObservation, verifyOwnedCleanup, verifyResourceCleanup, ownedContainerRecorder } from "./lifecycle.mjs";
import { assessNative } from "./native.mjs";
import { livePaths } from "../fullstack/conformance.mjs";
import { boundedQualification } from "./qualification.mjs";
import { qualificationProbes } from "../marketplace/qualification-fixture.mjs";
import { nativeBuildContext } from "../mixed-production/build-context.mjs";
import { hardeningCpuGate, hardeningRoleCpu } from "../workloads/native-cpus.mjs";

// Docker-shaped replay vectors test the apparatus, not a native benchmark run.
const root = mkdtempSync(join(tmpdir(), "hardening-proof-"));
after(() => rmSync(root, { recursive: true, force: true }));
const stamp = "2026-11-13T12:00:00Z", runId = "hardening-test", budget = budgets();
const id = (n) => n.toString(16).padStart(64, "0");
const image = (n) => ({ Id: `sha256:${id(n)}`, Config: { Cmd: ["/server"], Entrypoint: null, Env: [], User: "", WorkingDir: "" } });

test("the Hardening edge preserves the approved public Host without changing the default edge", () => {
  assert.match(proxyConfig(), /if \(\$http_host != "localhost:8080"\) \{ return 421; \}/);
  assert.match(proxyConfig(), /proxy_set_header Host \$http_host;/);
  for (const name of ["Forwarded", "X-Forwarded-Host", "X-Forwarded-Proto", "X-Forwarded-Port"])
    assert.ok(proxyConfig().includes(`proxy_set_header ${name} "";`));
  assert.doesNotMatch(proxyConfig(), /proxy_set_header Origin/);
  const defaultConfig = nginxConf([["target", { port: 8080 - edgeOffset }]], 1);
  assert.doesNotMatch(defaultConfig, /\$http_host|Forwarded/);
  assert.match(defaultConfig, /proxy_set_header Host fsw-target:8080;/);
});

const acknowledgeCreation = (r) => {
  r.creation.args = [r.intent.operation, "--name", r.intent.name,
    "--label", `run.corten.hardening=${runId}`, "--label", "agent.owner=codex", "--label", `agent.task=${runId}`, ...r.intent.args.slice(1)];
};

function fixture(mode = "direct", isolated = false) {
  const cell = { key: `corten/fixture/${mode}/request-limit`, app: "corten", source: "fixture", phase: "request-limit", mode, status: "observed" };
  const options = parseArgs(["w1", "--review", "proof-fixture", ...(isolated ? ["--isolated"] : [])]);
  const summary = { runId, startedAt: stamp, finishedAt: stamp, originalFolder: root, options, budget, cleanupFailures: [], cells: [cell],
    tools: { node: image(1), checker: image(2), cert: image(3), edge: image(4) }, builds: { corten: { imageId: image(5).Id, image: image(5) } } };
  const node = "/repo/bench/hardening/", upstream = `http://${runId}-cell-upstream:8080`, base = "http://127.0.0.1:8080";
  const commands = [
    ["upstream", ["node", "/repo/bench/marketplace/upstream.mjs"], "upstream"],
    ["application", ["/server"], mode === "direct" ? "applicationDirect" : "applicationEdge"], ["ready", ["node", "--input-type=module", "-e", readyScript], "apparatus"],
    ["qualification", ["node", node + "qualification.mjs", "fixture", "direct", upstream, "/results/qualification.json"], "qualification"],
    ["native-controls", ["node", node + "native.mjs", base, "fixture", upstream, "/results/qualification.json", "/results/native-controls.json"], "qualification"],
    ["parity", ["node", node + "parity.mjs", base, "fixture", upstream, "/results/parity.json"], "qualification"],
    ["probe", ["node", ...(isolated ? ["--import", "/repo/" + hardeningCpuGate] : []),
      node + "bounded-requests-probe.mjs", "/results/probe.json", "/results/raw.jsonl"], "apparatus"],
    ...["terminal-clock", "terminal-clock", "cleanup-clock"].map((step) => [step, ["node", node + "clock.mjs"], "apparatus"]),
    ...(mode === "direct" ? [] : [
      ["proxy", ["/server"], "proxy"],
      ["edge-qualification", ["node", node + "qualification.mjs", "fixture", mode, upstream, "/results/edge-qualification.json"], "qualification"],
      ["edge-controls", ["node", node + "native.mjs", "https://localhost:8080", "fixture", upstream, "/results/edge-qualification.json", "/results/edge-native-controls.json", mode], "qualification"],
    ]),
  ];
  const receipts = commands.map(([step, Cmd, role], index) => {
    const tool = role === "qualification" ? "checker" : step === "proxy" ? "edge" : "node", limit = budget.resources[role];
    const suffix = step === "application" ? "app" : step === "proxy" ? "edge" : step, name = step === "ready" ? `${runId}-ready` : `${runId}-cell-${suffix}`;
    const mounts = [], mount = (Destination, Source, RW = false) => mounts.push({ Destination, Source, RW });
    if (["upstream", "probe", "terminal-clock", "cleanup-clock"].includes(step)) mount("/repo", join(root, "corten-build-context"));
    if (role === "qualification") {
      for (const p of ["bench", "scripts", "package.json"]) mount(`/repo/${p}`, join(root, "corten-build-context", p));
      mount("/repo/node_modules", join(root, "dependencies")); mount("/results", join(root, cell.key), true);
    }
    if (["application", "upstream"].includes(step) || role === "qualification") mount("/fixtures", join(root, "fixtures"));
    if (step === "probe") mount("/results", join(root, cell.key), true);
    if (step === "proxy") {
      mount("/etc/nginx/nginx.conf", join(root, cell.key, "nginx.conf")); mount("/cert", join(root, cell.key, "cert"));
    }
    const Env = step === "application" ? Object.entries({ MARKETPLACE_SOURCE: "fixture", MARKETPLACE_FIXTURE_PATH: "/fixtures/marketplace.json", API_BASE: upstream,
      PORT: "8080", HOSTS: "fsw-target,localhost,127.0.0.1", PROFILE: qualificationSettings.nativeProfile, MAX_CONNECTIONS: String(qualificationSettings.maxConnections),
      ...(mode === "deployed-edge" ? { MARKETPLACE_PUBLIC_ORIGIN: "https://localhost:8080" } : {}) }).map(([k, v]) => `${k}=${v}`)
      : role === "qualification" ? ["PLAYWRIGHT_BROWSERS_PATH=/ms-playwright",
        ...(step.startsWith("edge-") ? ["NODE_EXTRA_CA_CERTS=/results/cert/cert.pem", "BENCH_EDGE_CERT=/results/cert/cert.pem"] : [])] : [];
    const created = { Id: id(index + 20), Name: "/" + name, Image: step === "application" ? summary.builds.corten.imageId : summary.tools[tool].Id,
      RestartCount: 0, Config: { Cmd, Entrypoint: null, Env, User: "", WorkingDir: "", Labels: { "run.corten.hardening": runId, "agent.owner": "codex", "agent.task": runId } }, Mounts: mounts,
      HostConfig: { NanoCpus: limit.cpu * 1e9, Memory: limit.memory, MemorySwap: limit.memory, PidsLimit: 512, Ulimits: [{ Name: "nofile", Hard: 65536, Soft: 65536 }],
        ...(isolated ? { CpusetCpus: hardeningRoleCpu(role) } : {}),
        ShmSize: role === "qualification" ? 1024 ** 3 : 64 * 1024 ** 2,
        RestartPolicy: { Name: "no" }, Privileged: false, PortBindings: {}, NetworkMode: ["upstream", "application", "proxy"].includes(step) ? runId + "-net"
          : ["terminal-clock", "cleanup-clock"].includes(step) ? "none" : `container:${id(20 + commands.findIndex(([s]) => s === (step.startsWith("edge-") ? "proxy" : "application")))}`,
        PidMode: "", CgroupnsMode: "private" },
      State: { Running: false, ExitCode: 0, OOMKilled: false, Error: "", Dead: false, Restarting: false, StartedAt: stamp, FinishedAt: stamp } };
    const command = (args, stdout) => ({ args, stdout, exitCode: 0, timedOut: false, interrupted: false, startedAt: stamp, finishedAt: stamp });
    const operation = ["upstream", "application", "proxy"].includes(step) ? "run" : "create";
    const args = [operation, ...(operation === "run" ? ["-d"] : []), "--network", created.HostConfig.NetworkMode,
      ...(step === "application" ? ["--network-alias", "fsw-target"] : []),
      "--cpus", String(limit.cpu), "--memory", String(limit.memory), "--memory-swap", String(limit.memory), "--pids-limit", "512", "--ulimit", "nofile=65536:65536",
      ...(isolated ? ["--cpuset-cpus", hardeningRoleCpu(role)] : []),
      ...(role === "qualification" ? ["--shm-size", "1g"] : []),
      ...mounts.flatMap((m) => ["-v", `${m.Source}:${m.Destination}${m.RW ? "" : ":ro"}`]), ...Env.flatMap((e) => ["-e", e]), created.Image,
      ...(operation === "run" && step !== "upstream" ? [] : Cmd)];
    const r = { schema: "native-hardening-container/v2", index, intent: { cell: cell.key, name, step, role, tool, operation, args },
      created, terminal: structuredClone(created), removed: true, removedAt: stamp,
      creation: command(["create"], created.Id), removal: command(["rm", "-f", "-v", created.Id], created.Id),
      absence: command(["ps", "-aq", "--no-trunc", "--filter", `id=${created.Id}`], ""), start: command(["start", "-a", created.Id], "") };
    acknowledgeCreation(r); return r;
  });
  return { summary, receipts };
}

test("complete actual-configuration vectors replay every charged native step", () => {
  const { summary, receipts } = fixture(); assert.equal(verifyOwnedReceipts(receipts, summary).get(summary.cells[0].key).length, 10);
  // A target exit remains compatible with complete apparatus receipts.
  receipts[1].terminal.State.ExitCode = 137; receipts[1].terminal.State.OOMKilled = true;
  assert.doesNotThrow(() => verifyOwnedReceipts(receipts, summary));
});

test("replay binds the exact public origin to the edge app, never to the direct app", () => {
  for (const mode of ["deployed-edge", "direct"]) {
    const { summary, receipts } = fixture(mode), app = receipts.find((r) => r.intent.step === "application");
    const preflight = { ...summary.cells[0], failedStage: mode === "deployed-edge" ? "edge-native-controls" : "native-controls" };
    assert.doesNotThrow(() => verifyOwnedReceipts(receipts, summary, undefined, preflight));
    const unexpected = "MARKETPLACE_PUBLIC_ORIGIN=https://other.invalid:8080";
    const i = app.created.Config.Env.findIndex((s) => s.startsWith("MARKETPLACE_PUBLIC_ORIGIN="));
    if (i < 0) app.created.Config.Env.push(unexpected);
    else app.created.Config.Env[i] = unexpected;
    assert.throws(() => verifyOwnedReceipts(receipts, summary, undefined, preflight), /unbound native worker environment/);
  }
});

test("owned receipts require declared options and enforce isolated launch CPU proof", () => {
  const { summary, receipts } = fixture("direct", true);
  assert.equal(verifyOwnedReceipts(receipts, summary).get(summary.cells[0].key).length, 10);
  assert.throws(() => verifyOwnedReceipts(receipts, { ...summary, options: undefined }), /native hardening options required/);
  assert.throws(() => verifyOwnedReceipts(fixture().receipts, { ...summary, options: {} }), /bounded profile required/);
  assert.throws(() => verifyOwnedReceipts(receipts, { ...summary, options: { ...summary.options, isolated: false } }),
    /invalid native hardening isolation option/);
  assert.throws(() => verifyOwnedReceipts(fixture().receipts, summary), /Docker cpuset differs/);
  const probe = receipts.find((r) => r.intent.step === "probe");
  probe.created.Config.Cmd.splice(1, 2); probe.terminal.Config.Cmd.splice(1, 2);
  probe.intent.args.splice(probe.intent.args.indexOf("--import"), 2); acknowledgeCreation(probe);
  assert.throws(() => verifyOwnedReceipts(receipts, summary), /launched native worker command differs/);
});

for (const mode of ["direct", "deployed-edge"]) for (const discovery of [false, true])
test(`ordinary ${mode} preflight failure (${discovery ? "discovery" : "allowed host"}) requires the matching owned launch`, () => {
  const { receipts, summary } = fixture(mode), cell = summary.cells[0], edge = mode === "deployed-edge";
  const probes = qualificationProbes(), keys = ["page", "json", "pageBr", "jsonBr", "jsonGzip", "ownPost", "crossSite",
    "page404", "json404", "json405", "head", "badHost", "live", "liveness"];
  const base = edge ? "https://localhost:8080" : "http://127.0.0.1:8080", prefix = edge ? "edge-" : "";
  const p = Object.fromEntries(keys.map(k => [k, probes[k]]));
  delete p.live;
  p.liveness = livePaths.map((path, i) => ({ ...probes.live, path, status: discovery && i === 0 ? 503 : 404, url: base + path, method: "GET", host: new URL(base).host }));
  const q = boundedQualification(p, cell.source);
  const dir = join(root, "preflight"), out = join(dir, cell.key); mkdirSync(out, { recursive: true });
  const qualification = join(out, prefix + "qualification.json"), capture = join(out, prefix + "native-controls.json");
  writeFileSync(qualification, JSON.stringify(q));
  // Run the actual control CLI (including stdout and its separate raw output);
  // only the fixture read and HTTP transport are replaced.
  const preload = `import fs from "node:fs"; import http from "node:http"; import https from "node:https";
    import { EventEmitter } from "node:events"; import { syncBuiltinESMExports } from "node:module";
    const read = fs.readFileSync; fs.readFileSync = (p, ...args) => p === "/fixtures/marketplace.json" ? '{"item_1":{}}' : read(p, ...args);
    http.request = https.request = (url, options, receive) => {
      const req = new EventEmitter();
      req.end = () => { const res = Object.assign(new EventEmitter(), { headers: {}, statusCode: options.headers.host === "unrecognized.invalid" ? 403
        : ${!discovery} && url.pathname === "/marketplace/en-US/item_1" ? 503 : 200 });
        receive(res); res.emit("end"); req.emit("close"); }; return req;
    }; syncBuiltinESMExports();`;
  const stdout = execFileSync(process.execPath, ["--import", "data:text/javascript;base64," + Buffer.from(preload).toString("base64"),
    fileURLToPath(new URL("native.mjs", import.meta.url)), base, cell.source, `http://${runId}-cell-upstream:8080`, qualification, capture, mode],
    { cwd: out, encoding: "utf8" }).trim();
  const raw = JSON.parse(readFileSync(capture)), assessment = assessNative(raw, q, mode);
  assert.deepEqual(assessment.targetFunctionalFailures, [discovery ? { control: "liveness-discovery", path: livePaths[0], status: 503 }
    : { control: "allowed-host", status: 503 }]);
  Object.assign(cell, { status: "invalid", failedStage: prefix + "native-controls", failureKind: "target-functional-failure",
    [edge ? "edgeAssessment" : "nativeAssessment"]: assessment });
  writeFileSync(join(out, "failure.json"), JSON.stringify({ stage: cell.failedStage, kind: cell.failureKind }));
  const config = join(out, "nginx.conf"), expectedConfig = proxyConfig();
  if (edge) writeFileSync(config, expectedConfig);
  const launches = edge ? receipts : receipts.slice(0, 5), control = launches.at(-1);
  control.start.stdout = stdout;
  const check = (list) => verifyOwnedReceipts(list, summary, dir, cell);
  assert.doesNotThrow(() => check(launches));
  if (edge) {
    rmSync(config); assert.throws(() => check(launches));
    writeFileSync(config, "# different deployment"); assert.throws(() => check(launches), /edge configuration/);
    writeFileSync(config, expectedConfig);
  }
  assert.throws(() => check([]));
  assert.throws(() => check(launches.slice(0, -1)));
  delete raw.host.allowed.host; writeFileSync(capture, JSON.stringify(raw));
  assert.throws(() => check(launches));
  raw.host.allowed.host = new URL(base).host; writeFileSync(capture, JSON.stringify(raw));
  const row = p.liveness[0], url = row.url;
  delete row.url; writeFileSync(qualification, JSON.stringify(boundedQualification(p, cell.source)));
  assert.throws(() => check(launches));
  row.url = (edge ? "http://127.0.0.1:8080" : "https://localhost:8080") + row.path;
  writeFileSync(qualification, JSON.stringify(boundedQualification(p, cell.source)));
  assert.throws(() => check(launches), /request url differs/);
  row.url = url; writeFileSync(qualification, JSON.stringify(q));
  control.start.stdout = "{}"; assert.throws(() => check(launches), /owned control output/);
  control.start.stdout = JSON.stringify(assessment);
  control.created.HostConfig.NetworkMode = control.terminal.HostConfig.NetworkMode = "container:" + launches[0].created.Id;
  assert.throws(() => check(launches), /namespace differs/);
});

for (const [name, mutate] of [
  ["image and command", (r) => r.intent.args = ["create", "alpine", "true"]],
  ["CPU quota", (r) => r.intent.args[r.intent.args.indexOf("--cpus") + 1] = "99"],
  ["namespace", (r) => r.intent.args[r.intent.args.indexOf("--network") + 1] = "host"],
  ["input mount", (r) => r.intent.args[r.intent.args.indexOf("-v") + 1] = "/unbound:/repo:ro"],
  ["extra launch option", (r) => r.intent.args.splice(1, 0, "--privileged")],
]) test(`canonical launch rejects coherently rewritten ${name} with unchanged inspect receipts`, () => {
  const { summary, receipts } = fixture(), r = receipts.find((r) => r.intent.step === "probe");
  mutate(r); acknowledgeCreation(r); assert.throws(() => verifyOwnedReceipts(receipts, summary));
});

test("apparatus start acknowledgement fields distinguish incomplete proof from explicit failure", () => {
  const { summary, receipts } = fixture(), index = receipts.findIndex((r) => r.intent.step === "probe");
  for (const field of ["args", "stdout", "exitCode", "timedOut", "interrupted", "startedAt", "finishedAt"]) {
    const changed = structuredClone(receipts); delete changed[index].start[field];
    assert.throws(() => verifyOwnedReceipts(changed, summary), (e) => e.code === "ENOENT", field);
  }
  for (const patch of [{ exitCode: 1 }, { timedOut: true }, { interrupted: true }, { args: ["start", "-a", id(999)] }]) {
    const changed = structuredClone(receipts); Object.assign(changed[index].start, patch);
    assert.throws(() => verifyOwnedReceipts(changed, summary), (e) => e.code === "ERR_ASSERTION");
  }
});
test("Docker's empty default user/workdir match omitted image fields, not different settings", () => {
  const { summary, receipts } = fixture();
  delete summary.tools.node.Config.User; delete summary.tools.node.Config.WorkingDir;
  assert.doesNotThrow(() => verifyOwnedReceipts(receipts, summary));
  receipts[2].created.Config.User = "unexpected"; assert.throws(() => verifyOwnedReceipts(receipts, summary));
});

for (const [step, key] of [["application", "Entrypoint"], ["application", "Cmd"], ["proxy", "Entrypoint"], ["proxy", "Cmd"], ["ready", "Entrypoint"]])
test(`Docker's omitted image ${key} replays as null for ${step}, not a different value`, () => {
  const { summary, receipts } = fixture(step === "proxy" ? "deployed-edge" : "direct");
  const { created, terminal } = receipts.find((r) => r.intent.step === step);
  const config = step === "application" ? summary.builds.corten.image.Config
    : summary.tools[step === "proxy" ? "edge" : "node"].Config;
  const preflight = step === "proxy" ? { ...summary.cells[0], failedStage: "edge-native-controls" } : undefined;
  const replay = () => verifyOwnedReceipts(receipts, summary, undefined, preflight);
  const setActual = (value) => { created.Config[key] = terminal.Config[key] = value; };
  const omitActual = () => { delete created.Config[key]; delete terminal.Config[key]; };
  const refuse = () => assert.throws(replay, { code: "ERR_ASSERTION", operator: "deepStrictEqual" });
  const command = ["/server", "--serve"];
  if (key === "Cmd") created.Config.Entrypoint = terminal.Config.Entrypoint = config.Entrypoint = ["/server"];

  config[key] = null; setActual(null);
  assert.doesNotThrow(replay);
  delete config[key];
  assert.doesNotThrow(replay);
  for (const value of [[], command]) { setActual(value); refuse(); }
  omitActual(); refuse();
  config[key] = []; setActual(null); refuse();

  config[key] = command;
  for (const r of receipts) if (r.created.Image === created.Image)
    r.created.Config[key] = r.terminal.Config[key] = [...command];
  assert.doesNotThrow(replay);
  for (const value of [null, ["/server", "--other"]]) { setActual(value); refuse(); }
  omitActual(); refuse();
});

test("deployment replay accepts Docker's enabled OOM default transition, not changed limits", () => {
  const { summary, receipts } = fixture();
  const processes = [{ id: "application", role: "application" }, { id: "upstream", role: "upstream" }];
  const settings = { case: "direct", effectiveBudgets: JSON.stringify(summary.budget), deployment: { processes } };
  const lifecycle = Object.fromEntries(processes.map((p) => {
    const info = structuredClone(receipts.find((r) => r.intent.step === p.id).created);
    info.HostConfig.OomKillDisable = false;
    const after = structuredClone(info); after.HostConfig.OomKillDisable = null;
    return [p.id, { before: info, after, events: [] }];
  }));
  assert.doesNotThrow(() => verifyNativeLimits(settings, lifecycle));
  lifecycle.application.after.HostConfig.Memory++;
  assert.throws(() => verifyNativeLimits(settings, lifecycle));
});

test("Docker's null/false OOM-enabled representation is equivalent, disabling it is not", () => {
  const { summary, receipts } = fixture();
  receipts[2].created.HostConfig.OomKillDisable = false; receipts[2].terminal.HostConfig.OomKillDisable = null;
  assert.doesNotThrow(() => verifyOwnedReceipts(receipts, summary));
  receipts[2].created.HostConfig.OomKillDisable = true; receipts[2].terminal.HostConfig.OomKillDisable = true;
  assert.throws(() => verifyOwnedReceipts(receipts, summary));
});
test("a joined namespace hostname must bind its independently inspected owner", () => {
  const { summary, receipts } = fixture(), r = receipts[2], owner = receipts[1].created;
  r.created.Config.Hostname = r.created.Id.slice(0, 12); r.terminal.Config.Hostname = "target-host";
  r.namespace = structuredClone(owner); r.namespace.Config.Hostname = "target-host";
  assert.doesNotThrow(() => verifyOwnedReceipts(receipts, summary));
  r.namespace.Id = id(999); assert.throws(() => verifyOwnedReceipts(receipts, summary));
});
test("saved Linux mount identity replays independently of the verifier host path flavor", () => {
  const { summary, receipts } = fixture(); summary.originalFolder = "/native/results/w17";
  for (const r of receipts) for (const info of [r.created, r.terminal]) for (const mount of info.Mounts)
    if (mount.Source.startsWith(root)) mount.Source = summary.originalFolder + mount.Source.slice(root.length).replaceAll("\\", "/");
  for (const r of receipts) {
    r.intent.args = r.intent.args.map((arg) => typeof arg === "string" && arg.startsWith(root)
      ? summary.originalFolder + arg.slice(root.length).replaceAll("\\", "/") : arg);
    acknowledgeCreation(r);
  }
  assert.doesNotThrow(() => verifyOwnedReceipts(receipts, summary));
});

test("a failed health launcher preserves only a separately retained critical target exit", async () => {
  const { summary, receipts } = fixture(), health = structuredClone(receipts[3]), target = receipts[1].created;
  health.index = receipts.length; health.intent.step = "application-health"; health.intent.name = `${runId}-cell-application-health`; health.intent.healthPath = "/health";
  for (const info of [health.created, health.terminal]) {
    info.Id = id(99); info.Name = "/" + health.intent.name;
    info.Config.Cmd = ["node", "/repo/bench/hardening/lifecycle.mjs", "http://127.0.0.1:8080", "/health", "600"];
  }
  health.creation.stdout = id(99); health.removal.args[3] = id(99); health.removal.stdout = id(99);
  health.intent.args = [...health.intent.args.slice(0, health.intent.args.indexOf(health.created.Image) + 1), ...health.created.Config.Cmd]; acknowledgeCreation(health);
  health.absence.args[4] = `id=${id(99)}`; health.start.args[2] = id(99);
  const recorderFolder = join(root, "failed-health-recorder"); mkdirSync(recorderFolder);
  const recorder = ownedContainerRecorder({ folder: recorderFolder, runId, cell: () => summary.cells[0], tools: () => summary.tools,
    command: async (args) => {
      if (args[0] === "create") return health.created.Id;
      if (args[0] === "inspect") {
        assert.ok([health.created.Id, target.Id].includes(args[1]));
        return JSON.stringify([args[1] === health.created.Id ? health.created : target]);
      }
      assert.deepEqual(args, ["start", "-a", health.created.Id]);
      throw Object.assign(new Error("namespace target exited"), { code: 128, stdout: Buffer.alloc(0), stderr: Buffer.from("observed namespace failure") });
    } });
  await recorder.owned(health.intent.name, health.intent.args);
  await assert.rejects(recorder.docker(["start", "-a", health.intent.name]), (error) => error.code === 128);
  health.start = recorder.records[0].start;
  summary.startedAt = new Date(Math.min(Date.parse(summary.startedAt), Date.parse(health.start.startedAt))).toISOString();
  health.removedAt = summary.finishedAt = new Date(Math.max(Date.parse(summary.finishedAt), Date.now())).toISOString();
  health.terminal.State.Error = "namespace target exited"; receipts.push(health);
  const path = join(root, summary.cells[0].key); mkdirSync(path, { recursive: true });
  const life = { before: target, after: structuredClone(target), health: { path: "/health", response: null, unavailable: "not-running", observerError: "namespace exited" } };
  Object.assign(life.after.State, { Running: false, Status: "exited", ExitCode: 137 });
  writeFileSync(join(path, "application-lifecycle.json"), JSON.stringify(life));
  assert.doesNotThrow(() => verifyOwnedReceipts(receipts, summary, root));
  assert.equal(health.start.stdout, ""); assert.equal(health.start.stderr, "observed namespace failure");
  life.after.State.Running = true; writeFileSync(join(path, "application-lifecycle.json"), JSON.stringify(life));
  assert.throws(() => verifyOwnedReceipts(receipts, summary, root));
});

for (const [name, mutate] of [
  ["unbounded apparatus CPU", (r) => r[2].created.HostConfig.NanoCpus = 0],
  ["apparatus OOM", (r) => r[2].terminal.State.OOMKilled = true],
  ["wrong qualification shared memory", (r) => r[3].created.HostConfig.ShmSize = 64 * 1024 ** 2],
  ["unacknowledged client exit", (r) => r[2].start.exitCode = null],
  ["wrong tool image", (r) => r[2].created.Image = image(42).Id],
  ["injected command", (r) => r[2].created.Config.Cmd.push("unexpected")],
  ["injected environment", (r) => r[2].created.Config.Env.push("NODE_OPTIONS=--import=/tmp/injected.mjs")],
  ["writable source", (r) => r[0].created.Mounts[0].RW = true],
  ["extra input mount", (r) => r[0].created.Mounts.push({ Source: root, Destination: "/extra", RW: false })],
  ["wrong namespace", (r) => r[2].created.HostConfig.NetworkMode = "host"],
  ["missing qualification", (r) => { r.splice(3, 1); r.forEach((r, i) => r.index = i); }],
  ["missing removal", (r) => r[0].removed = false],
  ["unacknowledged removal", (r) => r[0].removal.exitCode = null],
  ["removal by mutable name", (r) => r[0].removal.args[3] = r[0].intent.name],
  ["original ID still present", (r) => r[0].absence.stdout = r[0].created.Id],
  ["reused container ID", (r) => r[1].created.Id = r[0].created.Id],
]) test(`resource replay rejects ${name} despite unchanged requested budgets`, () => {
  const { summary, receipts } = fixture(); mutate(receipts); assert.throws(() => verifyOwnedReceipts(receipts, summary));
});

test("finalizer records acknowledged command response vectors and replays without Docker", async () => {
  const { summary } = fixture(), calls = [];
  const receipt = await ownedCleanupObservation(async (args, opts) => { calls.push(args); assert.equal(opts.cleanup, true); return ""; }, runId, 0, 0);
  summary.startedAt = "2000-01-01T00:00:00Z"; summary.finishedAt = "2100-01-01T00:00:00Z";
  assert.equal(calls.length, 4); assert.equal(verifyOwnedCleanup(receipt, summary), true);
  receipt.inventories[0].stdout = id(88); assert.equal(verifyOwnedCleanup(receipt, summary), false);
  receipt.inventories[0].stdout = ""; summary.daemonOutcomeUnknown = true; assert.equal(verifyOwnedCleanup(receipt, summary), false);
  await assert.rejects(ownedCleanupObservation(async () => { throw Error("daemon unavailable"); }, runId, 0, 0));
});

test("cleanup cannot be inferred from empty failure lists or zero client intent", () => {
  const { summary } = fixture(); assert.throws(() => verifyOwnedCleanup({ commandClients: 0, activeContainers: 0 }, summary));
});

test("saved closure includes nested captures/manifests and rejects hardlinks", () => {
  const dir = join(root, "seal"); mkdirSync(join(dir, "cell"), { recursive: true });
  writeFileSync(join(dir, "cell/capture.json"), "{}"); writeFileSync(join(dir, "cell/manifest.json"), "[]");
  assert.deepEqual(savedFiles(dir).map((f) => f.path), ["cell/capture.json", "cell/manifest.json"]);
  linkSync(join(dir, "cell/capture.json"), join(dir, "linked")); assert.throws(() => savedFiles(dir));
  rmSync(join(dir, "linked"));
});

test("dependency snapshot preserves actual bytes, excludes unused bin launchers and detects later edits", () => {
  const from = join(root, "installed"), to = join(root, "dependencies-copy"); mkdirSync(join(from, ".bin"), { recursive: true });
  writeFileSync(join(from, "worker.mjs"), "export const worker = 1;\n"); writeFileSync(join(from, ".bin/unused"), "unused");
  const original = snapshotDependencies(from, to); assert.deepEqual(original.map((f) => f.path), ["worker.mjs"]);
  writeFileSync(join(to, "worker.mjs"), "changed"); assert.notDeepEqual(savedFiles(to), original);
});

test("the live build binds the source, commit and archive actually sent to Docker", async () => {
  const repository = fileURLToPath(new URL("../../", import.meta.url)), dir = join(root, "source"); mkdirSync(dir);
  const commit = sourceGit(repository, ["rev-parse", "HEAD"]).toString().trim(), files = committedInputs(repository, commit);
  const io = { command: async (binary, args) => execFileSync(binary, args, { cwd: repository, windowsHide: true,
    env: { ...process.env, GIT_NO_REPLACE_OBJECTS: "1", GIT_NO_LAZY_FETCH: "1", GIT_TERMINAL_PROMPT: "0" }, stdio: ["ignore", "pipe", "pipe"] }) };
  const context = await nativeBuildContext(io, dir, commit, "corten", files.map(({ path, sha256 }) => ({ path, sha256 })));
  const source = digest(JSON.stringify(appSourceRows("corten", files)));
  const labels = { "run.corten.hardening.context": context.sha256, "run.corten.marketplace.commit": commit, "run.corten.hardening.source": source };
  const buildImage = image(1);
  buildImage.Config.Labels = { ...labels };
  const build = () => buildNativeImage(async (args, options) => {
    if (args[0] === "build") { assert.equal(digest(options.input), context.sha256); return ""; }
    return JSON.stringify([buildImage]);
  }, { context, runId, commit, source, tag: `${runId}-corten` });
  assert.equal((await build()).imageId, buildImage.Id);
  const originalDockerfile = context.dockerfile;
  context.dockerfile = "Dockerfile";
  await assert.rejects(build(), /wrong native build invocation/);
  context.dockerfile = originalDockerfile;
  for (const key of Object.keys(labels)) {
    buildImage.Config.Labels = { ...labels, [key]: "other" };
    await assert.rejects(build());
  }
  for (const file of ["corten-source-http.rs", "native_pool.rs", "native_pool_tests.rs"]) {
    const rows = appSourceRows("corten", files).filter(([path]) => path !== `bench/json-api/${file}`);
    buildImage.Config.Labels = { ...labels, "run.corten.hardening.source": digest(JSON.stringify(rows)) };
    await assert.rejects(build(), /wrong application source/);
  }
  buildImage.Config.Labels = labels;
  context.input = Buffer.from("swapped"); await assert.rejects(build());
});

test("cleanup requires the same image and network and every command acknowledgement", () => {
  const full = fixture(), build = full.summary.builds.corten;
  const network = { Id: id(90), Name: `${runId}-net`, Containers: {}, Labels: {
    "run.corten.hardening": runId, "agent.owner": "codex", "agent.task": runId } };
  full.summary.ownedNetworks = [network.Name]; full.summary.ownedImages = [`${runId}-corten`];
  const command = (args, stdout) => ({ args, stdout, exitCode: 0, startedAt: stamp, finishedAt: stamp });
  const resourceCleanup = [
    { schema: "native-hardening-resource-cleanup/v1", kind: "network", name: network.Name, commands: [
      command(["network", "ls", "--no-trunc", "--filter", `name=${network.Name}`, "-q"], network.Id),
      command(["network", "inspect", network.Id], JSON.stringify([network])), command(["network", "rm", network.Id], network.Id)] },
    { schema: "native-hardening-resource-cleanup/v1", kind: "image", name: `${runId}-corten`, commands: [
      command(["image", "ls", "-q", "--no-trunc", `${runId}-corten`], build.imageId),
      command(["image", "inspect", build.imageId], JSON.stringify([{ Id: build.imageId, RepoTags: [`${runId}-corten:latest`], Config: { Labels: network.Labels } }])),
      command(["image", "rm", build.imageId], `Deleted: ${build.imageId}`)] },
  ];
  verifyResourceCleanup(resourceCleanup, full.summary, [network.Id]);
  assert.throws(() => verifyResourceCleanup(resourceCleanup, full.summary, [id(91)]));
  for (const index of [0, 1]) {
    const changed = structuredClone(resourceCleanup);
    delete changed[index].commands[2].exitCode;
    assert.throws(() => verifyResourceCleanup(changed, full.summary));
    changed[index].commands[2].exitCode = 1;
    assert.throws(() => verifyResourceCleanup(changed, full.summary));
    changed[index].commands.length = 1;
    assert.throws(() => verifyResourceCleanup(changed, full.summary));
  }
});

test("a probe needs a complete lifetime and may not gain host access", () => {
  for (const key of ["created", "terminal", "creation", "start", "removal", "absence"]) {
    const { receipts, summary } = fixture();
    delete receipts.find((r) => r.intent.step === "probe")[key];
    assert.throws(() => verifyOwnedReceipts(receipts, summary));
  }
  for (const [option, field] of [["--pid=host", "PidMode"], ["--cgroupns=host", "CgroupnsMode"]]) {
    const { receipts, summary } = fixture(), probe = receipts.find((r) => r.intent.step === "probe");
    probe.created.HostConfig[field] = probe.terminal.HostConfig[field] = "host";
    probe.intent.args.splice(1, 0, option); acknowledgeCreation(probe);
    assert.throws(() => verifyOwnedReceipts(receipts, summary));
  }
});
