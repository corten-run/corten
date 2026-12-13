// Synthetic observations only. The tests mutate a fresh trace, never a published run.
import { createHash } from "node:crypto";
import { contractSha256 } from "../workloads/registry.mjs";
import { createLiveWorkload, liveCaptureSchema, liveContracts, liveSnapshot, validateLiveCapture } from "../workloads/live.mjs";
import { negativeRequests } from "./admission.mjs";
import { fanoutProfile, kernelObservation } from "./fanout.mjs";
import { inspectFormat, kernelCommand } from "./measurement.mjs";
import { nativePorts, scenarios, settingsFor, workloadFor } from "./native.mjs";

export function artifact(app = "express", scenario = "normal", group = "live-delivery", clients) {
  const profile = "native-feed", settings = settingsFor(group, scenario, profile);
  const workload = clients ? createLiveWorkload(fanoutProfile) : workloadFor(profile);
  const { queueLimit, historyLimit } = settings;
  const sourceHashes = { server: "a".repeat(64) };
  const sourceSha256 = createHash("sha256").update(JSON.stringify(sourceHashes)).digest("hex");
  const containerId = (app === "express" ? "2" : "1").repeat(64), imageId = "sha256:" + containerId;
  const provenance = { commit: "b".repeat(40), contractSha256: contractSha256(group), containerId, imageId,
    sourceHashes, sourceSha256, imageSourceSha256: sourceSha256, nativePort: nativePorts[app].transport,
    processTopology: "one process", processInventory: "PID PPID COMMAND\n1001 1 fixture",
    container: { nanoCpus: 1e9, memory: 2 ** 30, memorySwap: 2 ** 30 } };
  const base = "http://127.0.0.1:8080", timeOrigin = 1700000000000;
  const configuration = { framework: app, configured: true };
  const attached = { subscriptions: clients ?? 1, connections: clients ?? 1, pendingTasks: clients ?? 1,
    queueEvents: 0, queuePeak: 0, queueLimit, historyEvents: 0, historyPeak: 0, historyLimit };
  const zero = { ...attached, subscriptions: 0, connections: 0, pendingTasks: 0 };
  const delivered = { ...attached, queuePeak: 1, historyEvents: 1, historyPeak: 1 };
  const released = { ...zero, queuePeak: 1, historyEvents: 1, historyPeak: 1 };
  const browsers = [], schedule = [];
  for (let reader = 0; reader < (clients ?? 1); reader++) {
    const requestId = "stream-" + reader, targetId = "page-" + reader, contextId = "context-" + reader;
    const records = [], frames = [], effects = [];
    const network = [{ kind: "request", method: "GET", url: base + "/" },
      { kind: "native-request", requestId, url: base + "/parity/events", method: "GET", type: "EventSource", timestamp: 1 }];
    const corten = app === "corten";
    let at = 0;
    const add = (kind, fields) => records.push({ kind, at: ++at, ...fields });
    const response = (path, data) => network.push({ kind: "response", status: 200, url: base + "/parity/" + path, body: JSON.stringify(data) });
    const send = (eventName, data) => network.push({ kind: "native-sse", requestId, timestamp: 2 + at, eventName, data: JSON.stringify(data) });
    const resources = (value) => { add("resources", value); response("resources", value); };
    const attach = (from, status) => {
      add("attach");
      send(corten ? "parity-ready" : "ready", { from, status, resources: attached });
      add("resources", attached);
      if (from) add("resume", { from, status });
    };
    const snapshot = (through) => {
      const { rows } = liveSnapshot(workload, through), work = { reads: 1, rows: rows.length };
      add("snapshot-request");
      response("snapshot", corten ? { epoch: "fixture", seq: through, rows } : { through, rows, work });
      add("snapshot", { through, rows, state: rows, work, effects: [...effects], effectCount: effects.length });
    };
    const publish = (events, counters, cleanup = false) => {
      const batch = events.length > 1, acks = [];
      network.push({ kind: "request", url: base + "/parity/publish", method: "POST",
        body: JSON.stringify(batch ? { events } : { event: events[0] }) });
      for (const event of events) {
        const { seq } = event, startedAt = at + 1;
        if (cleanup) add("cleanup-probe", { event });
        else add("publish", { seq, scheduledAt: startedAt, startedAt });
        add("resources", counters);
        acks.push({ seq, resources: counters });
        if (clients && !cleanup) schedule.push({ seq, scheduledAt: startedAt, startedAt, finishedAt: at });
      }
      response("publish", batch ? { acks } : acks[0]);
    };
    const event = (seq, disposition = "applied") => {
      const value = workload.events[seq - 1];
      if (corten) send("patch", { seq, event: value, changes: [value.op === "remove"
        ? { op: "remove", id: value.key } : { op: "upsert", id: value.key, value: value.row }] });
      else send("update", value);
      if (disposition === "applied") effects.push(value.effectId);
      add("event", { event: value, disposition, state: liveSnapshot(workload, disposition === "gap" ? 1 : seq).rows,
        effects: [...effects], effectCount: effects.length });
      if (clients && disposition === "applied") frames.push({ through: seq, firstFrameAt: at + 1, secondFrameAt: at + 2 });
    };

    resources(zero);
    attach(0, "accepted");
    snapshot(0);
    for (let seq = 1; seq <= workload.eventCount; seq++) {
      if (seq === 2 && ["disconnect", "missed-updates", "expired-cursor"].includes(scenario)) {
        add("disconnect", { reason: "forced" });
        resources(zero);
        const expired = scenario === "expired-cursor";
        seq = expired ? historyLimit + 3 : scenario === "disconnect" ? 2 : 4;
        if (expired) publish(workload.events.slice(1, seq), zero);
        else for (const e of workload.events.slice(1, seq)) publish([e], zero);
        attach(1, expired ? "expired" : "accepted");
        if (expired) snapshot(seq);
        else for (let i = 2; i <= seq; i++) event(i);
      } else if (seq === 2 && scenario === "slow-reader") {
        add("slow");
        seq = queueLimit + 2;
        const full = { ...attached, queueEvents: queueLimit, queuePeak: queueLimit };
        publish(workload.events.slice(1, seq), full);
        if (!corten) { send("overflow", { resources: full }); add("resources", full); }
        add("overflow", { outcome: "resnapshot" });
        attached.queuePeak = zero.queuePeak = queueLimit;
        snapshot(seq);
      } else {
        if (clients) at = 50 + seq * 50;
        if (!reader) publish([workload.events[seq - 1]], clients ? delivered : attached);
        else at += 2;
        if (scenario === "gap" && seq === 2) continue;
        if (scenario === "gap" && seq === 3) { event(seq, "gap"); snapshot(seq); }
        else event(seq);
      }
    }
    const state = { ...liveSnapshot(workload, workload.eventCount), effects, effectCount: effects.length };
    event(workload.eventCount, "duplicate");
    add("state", state);
    add("detach");
    resources(clients ? released : zero);
    if (!reader) publish([workload.cleanupProbe], clients ? released : zero, true);
    at += settings.cleanupObservationMs + 10;
    resources(clients ? released : zero);
    add("state", state);
    if (!clients) {
      const capture = { schema: liveCaptureSchema, contract: liveContracts[group], records };
      return { schema: "native-live-evidence/v1", app, group, scenario, profile, provenance, configuration, workload, settings,
        controls: negativeRequests(workload, profile).map(request => ({ request, status: 400, body: "invalid" })),
        network, failures: [], capture, summary: validateLiveCapture(workload, capture, settings) };
    }
    browsers.push({ timeOrigin, records, frames, network, failures: [],
      identity: { targetId, contextId, receipt: { targetInfo: { targetId, browserContextId: contextId } } } });
  }

  const interval = { id: "00000000-0000-4000-8000-00000000000" + clients, clients, startedAt: 50, finishedAt: 3100 };
  const kernel = {};
  for (const phase of ["before", "after"]) {
    const startedAt = phase === "before" ? 50 : 3099;
    const stdout = `INTERVAL ${interval.id} ${phase}\nusage_usec ${startedAt}\nMEMORY\n1048576\n2097152`;
    kernel[phase] = { ...kernelObservation(stdout), receipt: { startedAt, finishedAt: startedAt + 1, status: 0, stdout,
      request: { program: "docker", args: ["exec", containerId, "sh", "-c", kernelCommand(interval.id, phase)] },
      instance: { request: { program: "docker", args: ["inspect", "--format", inspectFormat, containerId] },
        startedAt: startedAt - 2, finishedAt: startedAt - 1, status: 0, stdout: JSON.stringify({ id: containerId, image: imageId,
          pid: 1001, startedAt: "2023-01-01T00:00:00Z", ports: { "8080/tcp": [{ HostPort: "8080" }] } }) } } };
  }
  const requests = [{ phase: "configure", startedAt: 0, finishedAt: 1, status: 200, body: JSON.stringify(configuration),
    request: { method: "POST", url: base + "/parity/configure", body: JSON.stringify({ initial: workload.initial, queueLimit, historyLimit }) } }];
  for (const [phase, startedAt, counters] of [["attach-poll", 10, attached], ["delivered", 3110, delivered], ["released", 3300, released]]) {
    requests.push({ phase, startedAt, finishedAt: startedAt + 1, status: 200, body: JSON.stringify(counters),
      request: { method: "GET", url: base + "/parity/resources" } });
  }
  return { schema: "native-live-fanout/v3", app, group, clients, provenance, configuration, workload, settings,
    profile: fanoutProfile, comparative: false, repeats: 1, resources: { attached, delivered, released },
    host: { base, timeOrigin, requests }, kernel, interval, browsers, schedule, resourceObservations: { attached: 1, delivered: 2, released: 3 },
    qualification: scenarios(group).map(s => ({ file: app + "-" + s + ".json.gz", sha256: "a".repeat(64) })),
    summary: { deliveredEffects: 60 * clients, clients, visibleLatencyP50Ms: 4, visibleLatencyP95Ms: 4, visibleLatencyMaxMs: 4,
      serverCpuUs: 3049, serverMemoryCurrentBytes: 1048576, serverMemoryPeakSinceContainerStartBytes: 2097152 } };
}

export function measured(clients = 4) {
  const a = artifact("express", "normal", "live-delivery", clients);
  const { app, group, provenance, qualification, settings } = a;
  return { a, expected: structuredClone({ app, group, provenance, qualification, settings }) };
}
