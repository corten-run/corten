import assert from "node:assert/strict";
import childProcess from "node:child_process";
import { EventEmitter } from "node:events";
import { mkdtempDisposableSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import test from "node:test";
import { browserDockerGateEnv, browserMonotonicMs, browserSealRefusal, browserSealUnsettled, browserTeardownRefusal, limits,
  publishBrowserTeardownSample, requestBrowserExecutableSeal, requestBrowserTeardownSlot, startupOutcome, supervise } from "./process.mjs";
import { fakeChild } from "./test-fixtures/process.mjs";

const cwd = fileURLToPath(new URL("../../../", import.meta.url));
const plan = (...args) => ({ executable: "node", argv: ["bench/workloads/dispatcher-fixtures/native.mjs", ...args], shell: false });
const sealTask = "browser-01234567-abc", sealImages = ["sha256:" + "a".repeat(64)], sealContainers = ["b".repeat(64)];
const sealRequest = { type: "browser-executable-seal", task: sealTask, images: sealImages, containers: sealContainers };

test("the Browser supervisor relays one stopped-container observation for the bound gate, never after cancellation", async (t) => {
  const abort = new AbortController(), ready = Promise.withResolvers(), acks = [];
  const child = fakeChild(ready.resolve), send = child.send;
  child.send = (message, sent) => {
    if (message.type === "browser-teardown-slot-ack") { acks.push(message); sent(null); }
    else send(message, sent);
  };
  t.mock.method(childProcess, "spawn", () => child);
  const gate = "1:2", running = supervise(plan("unused"), { cwd, env: { [browserDockerGateEnv]: gate },
    log() {}, signal: abort.signal, onBrowserExecutableSeal() {} });
  try {
    await ready.promise;
    const container = sealContainers[0], target = { task: sealTask, container, stop: false };
    const request = (id, exact = container, stop = false) => child.emit("message", { type: "browser-teardown-slot", id, task: sealTask, container: exact, stop });
    const admit = (seen) => { assert.deepEqual(seen, target); return true; };
    publishBrowserTeardownSample(gate, admit);
    request(0, "a-short-id");
    publishBrowserTeardownSample(gate, admit);
    request(1);
    publishBrowserTeardownSample("1:3", admit);
    publishBrowserTeardownSample(gate, () => false);
    assert.deepEqual(acks, []);
    publishBrowserTeardownSample(gate, admit);
    publishBrowserTeardownSample(gate, admit);
    request(4, container, true);
    const deadline = browserMonotonicMs() + 500;
    publishBrowserTeardownSample(gate, (seen) => { assert.deepEqual(seen, { ...target, stop: true }); return deadline; });
    request(2); abort.abort();
    publishBrowserTeardownSample(gate, admit);
    request(3);
    assert.deepEqual(acks, [{ type: "browser-teardown-slot-ack", id: 1, ok: true },
      { type: "browser-teardown-slot-ack", id: 4, ok: true, deadline }, { type: "browser-teardown-slot-ack", id: 3 }]);
  } finally { child.close(0); await running; }
});

test("the Browser runner rejects a refusal and ignores unrelated replies", async () => {
  const channel = new EventEmitter();
  channel.connected = true;
  channel.send = ({ id }, sent) => {
    sent(null);
    channel.emit("message", { type: "browser-teardown-slot-ack", id: id + 1, ok: true });
    channel.emit("message", { type: "browser-teardown-slot-ack", id });
  };
  await assert.rejects(requestBrowserTeardownSlot(sealTask, sealContainers[0], { channel }), { message: browserTeardownRefusal });
  assert.equal(channel.listenerCount("message"), 0);
});

test("the Browser teardown wait uses the remaining caller budget and sends nothing once expired", async (t) => {
  const channel = new EventEmitter(), sends = [];
  channel.connected = true;
  channel.send = (message, sent) => { sends.push(message); sent(null); };
  t.mock.method(process.hrtime, "bigint", () => 1000000000n);
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const request = (deadline) => requestBrowserTeardownSlot(sealTask, sealContainers[0], { channel, deadline });
  const refused = assert.rejects(request(1030), { message: browserTeardownRefusal });
  t.mock.timers.tick(29);
  assert.equal(channel.listenerCount("message"), 1);
  t.mock.timers.tick(1);
  // Assert synchronously before awaiting so the regression cannot hang.
  const listeners = channel.listenerCount("message");
  if (listeners) channel.emit("disconnect");
  await refused;
  assert.equal(listeners, 0);
  const expired = assert.rejects(request(1000), { message: browserTeardownRefusal });
  channel.emit("disconnect");
  await expired;
  assert.equal(sends.length, 1);
});

for (const mode of ["on time", "timeout", "late completion"]) test(`Browser supervisor checkpoint: ${mode} with separate startup and checkpoint bounds`, { timeout: 3000 }, async (t) => {
  let now = 100;
  t.mock.method(performance, "now", () => now);
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const entered = Promise.withResolvers(), helper = Promise.withResolvers(), acks = [];
  const child = fakeChild(() => child.emit("message", sealRequest)), send = child.send;
  child.send = (message, sent) => {
    assert.notEqual(message.type, "cancel");
    if (message.type !== "browser-executable-seal-ack") return send(message, sent);
    acks.push(message.ok); sent(null);
    queueMicrotask(() => child.close(0));
  };
  t.mock.method(childProcess, "spawn", () => child);
  const running = supervise(plan("unused"), { cwd, env: {}, log() {}, onBrowserExecutableSeal(_message, signal) {
    entered.resolve(signal);
    return helper.promise;
  } }, { readyMs: 30, browserSealMs: 300, runMs: 5000, stopMs: 50, killMs: 100 });
  const signal = await entered.promise;
  now += 31; t.mock.timers.tick(31);
  const prematureAbort = signal.aborted;
  if (mode !== "on time") {
    now += 269;
    // With no timer dispatch, the monotonic check must still refuse a late success.
    if (mode === "timeout") t.mock.timers.tick(269);
  }
  const abortedAtCutoff = signal.aborted;
  helper.resolve();
  const result = await running;
  assert.equal(prematureAbort, false);
  assert.equal(abortedAtCutoff, mode === "timeout");
  assert.deepEqual(acks, [mode === "on time"]);
  assert.equal(signal.aborted, true);
  assert.equal(result.terminal, true);
  assert.equal(result.success, mode === "on time");
});

test("native Browser checkpoint failures never cancel cleanup and never report success", async (t) => {
  for (const mode of ["ok", "refused", "lost", "timeout", "missing", "duplicate"]) await t.test(mode, async (t) => {
    let calls = 0, cleaned = 0;
    const child = fakeChild(() => {
      if (mode === "missing") { cleaned++; child.close(0); }
      else child.emit("message", sealRequest);
    });
    const send = child.send;
    child.send = (message, sent) => {
      assert.notEqual(message.type, "cancel");
      if (message.type !== "browser-executable-seal-ack") return send(message, sent);
      assert.equal(message.ok, !["refused", "timeout"].includes(mode));
      sent(mode === "lost" ? new Error("private pipe failure") : null);
      if (mode === "duplicate") child.emit("message", sealRequest);
      queueMicrotask(() => { cleaned++; child.close(0); });
    };
    t.mock.method(childProcess, "spawn", () => child);
    let checkpointSignal;
    const result = await supervise(plan("unused"), { cwd, env: {}, log() {}, onBrowserExecutableSeal(message, signal) {
      calls++; checkpointSignal = signal; assert.deepEqual(message, sealRequest);
      if (mode === "refused") throw new Error("private refusal");
      if (mode === "timeout") return new Promise((accept) => signal.addEventListener("abort", accept, { once: true }));
    } }, { readyMs: 250, browserSealMs: 250, runMs: 5000, stopMs: 50, killMs: 50 });
    assert.equal(cleaned, 1); assert.equal(calls, mode === "missing" ? 0 : 1);
    if (checkpointSignal) assert.equal(checkpointSignal.aborted, true);
    assert.equal(result.cancelled || result.forced, false);
    assert.equal(result.success, mode === "ok");
    assert.equal(result.error, mode === "ok" ? null : browserSealRefusal);
  });
});

test("Browser checkpoint timeout acknowledges refusal, then joins the helper after runner cleanup", { timeout: 5000 }, async (t) => {
  for (const releaseHelper of [true, false]) await t.test(releaseHelper ? "settled" : "unconfirmed", async (t) => {
    const { promise: helper, resolve: release } = Promise.withResolvers();
    const { promise: cleaned, resolve: cleanup } = Promise.withResolvers();
    const child = fakeChild(() => child.emit("message", sealRequest)), send = child.send;
    child.send = (message, sent) => {
      assert.notEqual(message.type, "cancel");
      if (message.type !== "browser-executable-seal-ack") return send(message, sent);
      assert.equal(message.ok, false); sent(null);
      queueMicrotask(() => { child.close(0); cleanup(); });
    };
    t.mock.method(childProcess, "spawn", () => child);
    let signal, result;
    const run = supervise(plan("unused"), { cwd, env: {}, log() {}, onBrowserExecutableSeal(_message, checkpointSignal) {
      signal = checkpointSignal;
      return helper;
    } }, { readyMs: 250, browserSealMs: 250, runMs: 5000, stopMs: 50, killMs: 100 }).then((value) => { result = value; return value; });
    try {
      await cleaned; assert.equal(signal.aborted, true);
      await Promise.resolve();
      assert.equal(result, undefined, "runner close does not settle a live checkpoint helper");
      if (releaseHelper) release();
      const outcome = await run;
      assert.equal(outcome.terminal, releaseHelper);
      assert.equal(browserSealUnsettled(outcome), !releaseHelper);
      assert.equal(outcome.success, false);
      assert.equal(outcome.error, browserSealRefusal);
    } finally { release(); await run; }
  });
});

for (const stop of ["runtime deadline", "caller cancellation"]) test(`Browser checkpoint refuses on ${stop} before stop grace`, { timeout: 3000 }, async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const cancel = new AbortController(), entered = Promise.withResolvers(), helper = Promise.withResolvers();
  const child = fakeChild(() => child.emit("message", sealRequest)), send = child.send;
  const messages = [];
  let cleaned = false, kills = 0, outcome;
  const kill = child.kill;
  child.kill = (signal) => { kills++; kill(signal); };
  child.send = (message, sent) => {
    if (message.type === "cancel") messages.push("cancel");
    if (message.type !== "browser-executable-seal-ack") return send(message, sent);
    messages.push(message.ok); sent(null);
    queueMicrotask(() => { cleaned = true; child.close(0); });
  };
  t.mock.method(childProcess, "spawn", () => child);
  const deadlines = { readyMs: 30, runMs: 40, stopMs: 120, killMs: 5, browserSealMs: 300 };
  const running = supervise(plan("unused"), { cwd, env: {}, log() {}, signal: cancel.signal,
    onBrowserExecutableSeal(_message, signal) { entered.resolve(signal); return helper.promise; },
  }, deadlines).then((result) => { outcome = result; return result; });
  const signal = await entered.promise;
  if (stop === "runtime deadline") t.mock.timers.tick(deadlines.runMs);
  else cancel.abort();
  await Promise.resolve();
  const atStop = { messages: [...messages], aborted: signal.aborted, cleaned, outcome };
  t.mock.timers.tick(cleaned ? deadlines.killMs - 1 : deadlines.stopMs);
  await Promise.resolve();
  assert.equal(outcome, undefined, "runner close does not settle a live checkpoint helper");
  helper.resolve(); // Even a successful late result must not send another acknowledgement.
  const result = await running;
  assert.deepEqual(atStop, { messages: ["cancel", false], aborted: true, cleaned: true, outcome: undefined });
  assert.deepEqual(messages, ["cancel", false]);
  assert.equal(kills, 0);
  assert.equal(result.terminal, true); assert.equal(result.cancelled, true);
  assert.equal(result.forced, false); assert.equal(result.success, false);
  assert.equal(result.error, browserSealRefusal);
  assert.equal(browserSealUnsettled(result), false);
});

for (const boundary of ["request", "answer", "close"]) test(`Browser runtime cutoff precedes a late ${boundary} even without timer dispatch`, { timeout: 3000 }, async (t) => {
  let now = 100, calls = 0;
  t.mock.method(performance, "now", () => now);
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const started = Promise.withResolvers(), entered = Promise.withResolvers(), helper = Promise.withResolvers();
  const acknowledged = Promise.withResolvers(), responses = [];
  const child = fakeChild(() => started.resolve()), send = child.send;
  child.send = (message, sent) => {
    if (message.type !== "browser-executable-seal-ack") return send(message, sent);
    responses.push(message.ok); sent(null); acknowledged.resolve();
  };
  t.mock.method(childProcess, "spawn", () => child);
  const run = supervise(plan("unused"), { cwd, env: {}, log() {}, onBrowserExecutableSeal() {
    calls++; entered.resolve(); return helper.promise;
  } }, { readyMs: 30, runMs: 40, browserSealMs: 300, stopMs: 120, killMs: 5 });
  await started.promise;
  if (boundary === "request") now += 41;
  child.emit("message", sealRequest);
  if (boundary !== "request") await entered.promise;
  if (boundary === "answer") now += 41;
  helper.resolve();
  await acknowledged.promise;
  if (boundary === "close") now += 41;
  child.close(0);
  const result = await run;
  assert.equal(calls, boundary === "request" ? 0 : 1);
  assert.deepEqual(responses, [boundary === "close"]);
  assert.equal(result.terminal, true);
  assert.equal(result.cancelled, true);
  assert.equal(result.success, false);
});

test("an on-time Browser close keeps the helper join's separate cutoff", { timeout: 3000 }, async (t) => {
  let now = 100;
  t.mock.method(performance, "now", () => now);
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const entered = Promise.withResolvers(), helper = Promise.withResolvers(), responses = [];
  const child = fakeChild(() => child.emit("message", sealRequest)), send = child.send;
  child.send = (message, sent) => {
    assert.notEqual(message.type, "cancel");
    if (message.type !== "browser-executable-seal-ack") return send(message, sent);
    responses.push(message.ok); sent(null);
  };
  t.mock.method(childProcess, "spawn", () => child);
  const running = supervise(plan("unused"), { cwd, env: {}, log() {}, onBrowserExecutableSeal(_message, signal) {
    entered.resolve(signal); return helper.promise;
  } }, { readyMs: 30, runMs: 40, browserSealMs: 20, stopMs: 120, killMs: 5 });
  const signal = await entered.promise;
  now += 39;
  t.mock.timers.tick(39);
  assert.deepEqual(responses, [false]);
  assert.equal(signal.aborted, true);
  child.close(0);
  now += 2;
  helper.resolve();
  const result = await running;
  assert.deepEqual({ terminal: result.terminal, cancelled: result.cancelled, success: result.success,
    error: result.error }, { terminal: true, cancelled: false, success: false, error: browserSealRefusal });
  assert.equal(browserSealUnsettled(result), false);
});

test("Browser IPC disconnect cannot extend the runtime of a pending checkpoint", { timeout: 3000 }, async (t) => {
  let now = 100;
  t.mock.method(performance, "now", () => now);
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const entered = Promise.withResolvers(), helper = Promise.withResolvers();
  const child = fakeChild(() => child.emit("message", sealRequest));
  t.mock.method(childProcess, "spawn", () => child);
  const running = supervise(plan("unused"), { cwd, env: {}, log() {}, onBrowserExecutableSeal(_message, signal) {
    entered.resolve(signal); return helper.promise;
  } }, { readyMs: 30, runMs: 40, browserSealMs: 300, stopMs: 120, killMs: 5 });
  const signal = await entered.promise;
  now += 39;
  t.mock.timers.tick(39);
  child.disconnect();
  assert.equal(signal.aborted, false);
  now += 1;
  t.mock.timers.tick(1);
  const abortedAtCutoff = signal.aborted;
  child.close(0); helper.resolve();
  const result = await running;
  assert.equal(abortedAtCutoff, true);
  assert.equal(result.terminal, true);
  assert.equal(result.cancelled, true);
  assert.equal(result.success, false);
});

for (const mode of ["on time", "timeout", "late acknowledgement"]) test(`Browser runner's default checkpoint bound: ${mode}`, async (t) => {
  let now = 100;
  t.mock.method(performance, "now", () => now);
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const channel = new EventEmitter(); channel.connected = true;
  channel.send = (message, sent) => { assert.deepEqual(message, sealRequest); sent(null); };
  const running = requestBrowserExecutableSeal(sealTask, sealImages, sealContainers, channel).then(() => true, (error) => {
    assert.equal(error.message, browserSealRefusal); return false;
  });
  now += 30_001; t.mock.timers.tick(30_001);
  const listeningAfterShortBound = channel.listenerCount("message");
  if (mode !== "on time") {
    now += 269_999;
    if (mode === "timeout") t.mock.timers.tick(269_999);
  }
  const listeningAtCutoff = channel.listenerCount("message");
  channel.emit("message", { type: "browser-executable-seal-ack", ok: true });
  assert.equal(await running, mode === "on time");
  assert.equal(listeningAfterShortBound, 1);
  assert.equal(listeningAtCutoff, mode === "timeout" ? 0 : 1);
  assert.equal(channel.listenerCount("message") + channel.listenerCount("disconnect"), 0);
});

test("Browser requests are bounded on a lost ack and release their IPC listeners", async () => {
  const channel = new EventEmitter(); channel.connected = true;
  channel.send = (message, sent) => {
    assert.deepEqual(message, sealRequest);
    sent(null);
  };
  await assert.rejects(requestBrowserExecutableSeal(sealTask, sealImages, sealContainers, channel, 20), { message: browserSealRefusal });
  assert.equal(channel.listenerCount("message") + channel.listenerCount("disconnect"), 0);
  channel.emit("message", { type: "browser-executable-seal-ack", ok: true });
});

test("the real native bootstrap exchanges the Browser seal acknowledgement before cleanup", { timeout: 15000 }, async () => {
  using scratch = mkdtempDisposableSync(join(tmpdir(), "native-browser-seal-ipc-"));
  const entry = join(scratch.path, "seal.mjs"), source = new URL("./process.mjs", import.meta.url).href;
  writeFileSync(entry, `import { requestBrowserExecutableSeal } from ${JSON.stringify(source)};
    try { await requestBrowserExecutableSeal(${[sealTask, sealImages, sealContainers].map((value) => JSON.stringify(value)).join(", ")}); console.log("acknowledged"); }
    catch { console.log("refused"); process.exitCode = 1; }
    finally { console.log("cleaned"); }`);
  for (const accepted of [true, false]) {
    let output = "";
    const result = await supervise({ executable: "node", argv: [entry], shell: false }, { cwd, env: process.env,
      log(bytes) { output += bytes; }, onBrowserExecutableSeal(message) {
        assert.deepEqual(message, sealRequest);
        if (!accepted) throw new Error("private refusal");
      },
    });
    assert.equal(result.success, accepted);
    assert.equal(result.error, accepted ? null : browserSealRefusal);
    assert.deepEqual(output.trim().split(/\r?\n/), [accepted ? "acknowledged" : "refused", "cleaned"]);
  }
});
test("existing IPC bootstrap preserves native arguments and actual failure codes", { timeout: 15000 }, async () => {
  for (const code of [0, 7]) {
    let output = "";
    const r = await supervise(plan("exit", String(code), "a directory"), { cwd, env: process.env, log(b) { output += b; } });
    assert.equal(r.terminal, true); assert.equal(r.code, code); assert.equal(r.success, code === 0);
    assert.deepEqual(JSON.parse(output), ["exit", String(code), "a directory"]);
  }
});
test("IPC cancellation waits for native finally and does not promote zero after cancellation", { timeout: 15000 }, async (t) => {
  const abort = new AbortController(), pids = new Set(); let output = "";
  t.after(() => { for (const pid of pids) try { process.kill(pid, "SIGKILL"); } catch {} });
  const r = await supervise(plan("wait"), { cwd, env: process.env, signal: abort.signal, log(b) {
    output += b;
    for (const m of output.matchAll(/READY (\d+) (\d+)/g)) for (const pid of m.slice(1)) pids.add(Number(pid));
    if (output.includes("READY")) abort.abort();
  } });
  assert.equal(r.terminal, true); assert.equal(r.cancelled, true); assert.equal(r.success, false);
  assert.equal(r.forced, false); assert.match(output, /HANDLED SIGTERM/); assert.match(output, /CLEANUP_EXECUTED/);
  for (const pid of pids) assert.throws(() => process.kill(pid, 0), { code: "ESRCH" });
});

test("a real bootstrap waits for asynchronous host observation before executing native code", { timeout: 15000 }, async () => {
  let output = "", release, observed = false;
  const gate = new Promise((resolve) => { release = resolve; });
  const running = supervise(plan("exit", "0"), { cwd, env: process.env, log(b) { assert.equal(observed, true); output += b; },
    async onStart(pid) { assert.ok(pid > 0); await gate; observed = true; } });
  await new Promise((resolve) => setTimeout(resolve, 200)); assert.equal(output, ""); release();
  assert.equal((await running).success, true); assert.match(output, /exit/);
});

test("a real observer setup failure cancels the gated bootstrap without native execution", { timeout: 15000 }, async () => {
  let output = "";
  const result = await supervise(plan("exit", "0"), { cwd, env: process.env, log(b) { output += b; },
    onStart() { throw new Error("SYNTHETIC_PRIVATE_SENTINEL"); } });
  assert.equal(result.success, false); assert.equal(result.cancelled, true); assert.equal(result.forced, false);
  assert.equal(output, ""); assert.equal(result.error, "native host observation setup failed");
});

test("ready IPC cannot extend a hung observation setup to the native runtime deadline", { timeout: 3000 }, async (t) => {
  let starts = 0;
  const child = fakeChild(() => { starts++; });
  t.mock.method(childProcess, "spawn", () => child);
  const result = await supervise(plan("never"), { cwd, env: {}, log() {}, onStart: () => new Promise(() => {}) },
    { readyMs: 10, runMs: 10000, stopMs: 10, killMs: 10 });
  assert.equal(starts, 0); assert.equal(result.cancelled, true); assert.equal(result.success, false);
});

for (const mode of ["on time", "late setup", "late ready", "caller cancelled first", "leader exited first"]) {
  test(`startup cutoff without dispatching timers: ${mode}`, { timeout: 3000 }, async (t) => {
    const deadlines = { readyMs: 20, runMs: 250, stopMs: 80, killMs: 20 };
    let elapsed = 100;
    t.mock.method(performance, "now", () => elapsed);
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const abort = new AbortController(), messages = [];
    const child = fakeChild((c) => c.close(0), { ready: mode !== "late ready" });
    const send = child.send.bind(child);
    child.send = (message, callback) => {
      messages.push(message.type);
      if (message.type === "cancel") queueMicrotask(() => child.close(0));
      send(message, callback);
    };
    t.mock.method(childProcess, "spawn", () => child);
    const running = supervise(plan("never"), { cwd, env: {}, log() {}, signal: abort.signal,
      onStart() {
        if (mode === "caller cancelled first") abort.abort();
        if (mode === "leader exited first") child.close(0);
        if (mode !== "late ready") elapsed += deadlines.readyMs - (mode === "on time" ? 1 : 0);
      },
    }, deadlines);
    if (mode === "late ready") {
      await new Promise((resolve) => setImmediate(resolve));
      elapsed += deadlines.readyMs;
      child.emit("message", { type: "ready" });
    }
    const result = await running;
    assert.deepEqual(messages, mode === "on time" ? ["start"] : mode === "leader exited first" ? [] : ["cancel"]);
    assert.equal(result.success, mode === "on time");
    assert.equal(startupOutcome(result), mode === "late setup" ? "deadline"
      : mode.endsWith("first") ? "interrupted" : "accepted");
    if (mode === "late setup") assert.equal(result.error, "native host observation setup incomplete");
    if (mode.endsWith("first")) assert.equal(result.error, "native leader closed before host observation setup");
  });
}

for (const cause of ["caller abort", "leader exit"]) for (const elapsed of [19, 20, 21]) {
  test(`pending startup: ${cause} at ${elapsed}ms against a 20ms cutoff`, async (t) => {
    const deadlines = { readyMs: 20, runMs: 250, stopMs: 80, killMs: 20 };
    let now = 100, complete;
    t.mock.method(performance, "now", () => now);
    t.mock.timers.enable({ apis: ["setTimeout"] });
    const abort = new AbortController(), messages = [];
    const gate = new Promise((resolve) => { complete = resolve; });
    const child = fakeChild(() => { throw new Error("native command must remain gated"); });
    const send = child.send.bind(child);
    child.send = (message, callback) => { messages.push(message.type); send(message, callback); };
    t.mock.method(childProcess, "spawn", () => child);
    const running = supervise(plan("never"), { cwd, env: {}, log() {}, signal: abort.signal, onStart: () => gate }, deadlines);
    await new Promise((resolve) => setImmediate(resolve));
    now += elapsed;
    if (cause === "caller abort") abort.abort();
    child.close(0);
    complete();
    const result = await running;
    assert.equal(result.terminal, true);
    assert.equal(result.success, false);
    assert.equal(startupOutcome(result), elapsed >= deadlines.readyMs ? "deadline" : "interrupted");
    if (elapsed >= deadlines.readyMs) assert.equal(result.error, "native host observation setup incomplete");
    assert.deepEqual(messages, cause === "caller abort" || elapsed >= deadlines.readyMs ? ["cancel"] : []);
  });
}

test("an early child close retains setup ownership only until its original deadline", { timeout: 3000 }, async (t) => {
  const child = fakeChild(() => { throw new Error("native code must remain gated"); });
  t.mock.method(childProcess, "spawn", () => child);
  let release, startupSignal, completed = false;
  const gate = new Promise((resolve) => { release = resolve; });
  const result = await supervise(plan("never"), { cwd, env: {}, log() {}, async onStart(_pid, signal) {
    startupSignal = signal; child.close(0); await gate; completed = true;
  } }, { readyMs: 20, runMs: 10000, stopMs: 20, killMs: 20 });
  assert.equal(result.success, false); assert.equal(result.terminal, true);
  assert.equal(startupSignal.aborted, true); assert.equal(completed, false);
  assert.match(result.error, /closed before host observation setup/);
  release(); await new Promise((resolve) => setImmediate(resolve)); assert.equal(completed, true);
});

test("handshake/runtime/forced shutdown are bounded and never success", { timeout: 3000 }, async (t) => {
  assert.equal(limits.stopMs, 120000);
  const short = { readyMs: 10, runMs: 10, stopMs: 10, killMs: 10 };
  for (const mode of ["no-ready", "hung", "no-kill-exit"]) {
    const child = fakeChild(() => {}, { ready: mode !== "no-ready", killCloses: mode !== "no-kill-exit" });
    const mock = t.mock.method(childProcess, "spawn", () => child);
    try {
      const r = await supervise(plan("never"), { cwd, env: {}, log() {} }, short);
      assert.equal(r.success, false); assert.equal(r.cancelled, true); assert.equal(r.forced, true);
      assert.equal(r.terminal, mode !== "no-kill-exit");
    } finally { mock.mock.restore(); }
  }
});
test("IPC and output errors cannot hide behind an exit zero", async (t) => {
  const child = fakeChild((c) => { c.stdout.write("evidence"); c.close(0); });
  t.mock.method(childProcess, "spawn", () => child);
  const r = await supervise(plan("exit", "0"), { cwd, env: {}, log() { throw new Error("disk full"); } });
  assert.equal(r.code, 0); assert.equal(r.success, false); assert.match(r.error, /disk full/);
});
test("disconnect failure at the final shutdown bound still returns uncertainty", { timeout: 3000 }, async (t) => {
  const child = fakeChild(() => {}, { killCloses: false });
  child.disconnect = () => { throw new Error("disconnect raced"); };
  t.mock.method(childProcess, "spawn", () => child);
  const r = await supervise(plan("never"), { cwd, env: {}, log() {} }, { readyMs: 10, runMs: 10, stopMs: 10, killMs: 10 });
  assert.equal(r.terminal, false); assert.equal(r.success, false); assert.match(r.error, /disconnect raced/);
});
test("an exited leader's stale pid/group cannot authorize killing or terminal collection", { timeout: 3000 }, async (t) => {
  const child = fakeChild((c) => { c.emit("exit", 0, null); });
  let kills = 0; child.kill = () => { kills++; };
  t.mock.method(childProcess, "spawn", () => child);
  const r = await supervise(plan("never"), { cwd, env: {}, log() {} }, { readyMs: 10, runMs: 10, stopMs: 10, killMs: 10 });
  assert.equal(kills, 0); assert.equal(r.terminal, false); assert.equal(r.success, false);
  assert.match(r.error, /leader exited.*ownership unverified/);
});
