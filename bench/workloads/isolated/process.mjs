// The native bootstrap preserves cancellation until the runner installs its handlers.
import assert from "node:assert/strict";
import childProcess from "node:child_process";
import { fileURLToPath } from "node:url";

export const limits = Object.freeze({ readyMs: 30000, browserSealMs: 5 * 60 * 1000,
  runMs: 36 * 60 * 60 * 1000, stopMs: 120000, killMs: 5000 });
const sealRequest = "browser-executable-seal", sealAck = "browser-executable-seal-ack";
const teardownRequest = "browser-teardown-slot", teardownAck = "browser-teardown-slot-ack";
const teardownWaiters = new Map();
let teardownSequence = 0;
export const browserDockerGateEnv = "CORTEN_BROWSER_DOCKER_GATE";
export const browserMonotonicMs = () => Number(process.hrtime.bigint() / 1000000n);
export const browserTeardownRefusal = "Browser Docker stopped-container observation unavailable";

export function publishBrowserTeardownSample(identity, admitted) {
  const waiter = teardownWaiters.get(identity);
  const grant = waiter && admitted(waiter.target);
  if (grant) {
    teardownWaiters.delete(identity);
    waiter.ready(grant);
  }
}

export function waitForBrowserTeardownSample(identity, target, ready) {
  assert.ok(!teardownWaiters.has(identity));
  const waiter = { target, ready };
  teardownWaiters.set(identity, waiter);
  return () => { if (teardownWaiters.get(identity) === waiter) teardownWaiters.delete(identity); };
}

export function requestBrowserTeardownSlot(task, container, { stop = false, channel = process, deadline = Infinity } = {}) {
  return new Promise((resolve, reject) => {
    const now = browserMonotonicMs(), cutoff = Math.min(now + 2000, deadline);
    if (cutoff <= now) { reject(new Error(browserTeardownRefusal)); return; }
    const id = ++teardownSequence;
    const refuse = () => finish();
    const timer = setTimeout(refuse, cutoff - now);
    function finish(message) {
      clearTimeout(timer); channel.off("message", ack); channel.off("disconnect", refuse);
      const now = browserMonotonicMs();
      if (message?.ok === true && now < cutoff && (!stop || Number.isSafeInteger(message.deadline) && now < message.deadline))
        resolve(message.deadline);
      else reject(new Error(browserTeardownRefusal));
    }
    function ack(message) { if (message?.type === teardownAck && message.id === id) finish(message); }
    channel.on("message", ack); channel.once("disconnect", refuse);
    try {
      if (!channel.connected || !validBrowserSeal(task, [], [container])) return refuse();
      channel.send({ type: teardownRequest, id, task, container, stop }, (error) => { if (error) refuse(); });
    } catch { refuse(); }
  });
}
export const browserSealRefusal = "Browser executable cleanup checkpoint unconfirmed";
export const browserSealTask = (task) => typeof task === "string" && /^browser-[a-f0-9]{8}-[a-f0-9]{3}$/.test(task);
export function validBrowserSeal(task, images, containers) {
  const ids = (values, max, format) => Array.isArray(values) && values.length <= max && new Set(values).size === values.length
    && [...values].every((id) => typeof id === "string" && format.test(id));
  return browserSealTask(task) && ids(images, 64, /^sha256:[a-f0-9]{64}$/) && ids(containers, 1024, /^[a-f0-9]{64}$/);
}

export function requestBrowserExecutableSeal(task, images, containers, channel = process, timeout = limits.browserSealMs) {
  return new Promise((resolve, reject) => {
    const deadline = performance.now() + timeout;
    const refuse = () => finish(false);
    const timer = setTimeout(refuse, timeout);
    function finish(ok) {
      clearTimeout(timer); channel.off("message", ack); channel.off("disconnect", refuse);
      if (ok) resolve(); else reject(new Error(browserSealRefusal));
    }
    function ack(message) {
      if (message?.type === sealAck) finish(message.ok === true && performance.now() < deadline);
    }
    channel.on("message", ack); channel.once("disconnect", refuse);
    try {
      if (!channel.connected || !validBrowserSeal(task, images, containers)) return refuse();
      channel.send({ type: sealRequest, task, images, containers }, (error) => { if (error) refuse(); });
    } catch { refuse(); }
  });
}
const bootstrap = fileURLToPath(new URL("./bootstrap.mjs", import.meta.url));
// The live observer's admission is not part of the serialized command result.
const startupOutcomes = new WeakMap();
export const startupOutcome = (result) => startupOutcomes.get(result);
const unsettledBrowserSeals = new WeakSet();
export const browserSealUnsettled = (result) => unsettledBrowserSeals.has(result);

/** Supervision is bounded; force/IPC uncertainty is never a clean successful exit. */
export function supervise(invocation, { cwd, env, log, signal, onStart, onStartupRejected, browserDockerFd, onBrowserExecutableSeal }, deadlines = limits) {
  assert.equal(invocation.executable, "node");
  assert.equal(invocation.shell, false);
  assert.ok(Array.isArray(invocation.argv) && invocation.argv.length > 0);
  return new Promise((resolve) => {
    let child, ready = false, settled = false, cancelled = false, forced = false, error = null, exited = false;
    let code = null, exitSignal = null, timer, stopTimer, killTimer, setupTimer, pendingTerminal;
    let started = false, sealController, sealComplete = false, sealTimer, sealJoinTimer, sealJoinCutoff, sealTerminal;
    let sealPending = false, acknowledgeSeal, browserRunCutoff, stopTeardownWait;
    const browserRuntimeElapsed = () => browserRunCutoff !== undefined && performance.now() >= browserRunCutoff;
    function refuseSeal() { error ??= browserSealRefusal; }
    function stopSeal() { clearTimeout(sealTimer); sealController?.abort(); }
    function browserSeal(message) {
      if (!onBrowserExecutableSeal || settled) return;
      if (!started || exited) { refuseSeal(); stopSeal(); return; }
      if (sealController) { refuseSeal(); acknowledgeSeal(false); return; }
      sealController = new AbortController();
      const sealMs = deadlines.browserSealMs ?? limits.browserSealMs;
      const sealSignal = sealController.signal, deadline = performance.now() + sealMs;
      acknowledgeSeal = (ok) => {
        if (sealSignal.aborted || settled) return;
        if (ok && browserRuntimeElapsed()) { requestStop(); return; }
        if (!ok || performance.now() >= deadline) { refuseSeal(); ok = false; }
        stopSeal();
        // Refusal/lost IPC invalidates qualification but must not send cancel
        // or force a child that is about to run safe owned cleanup.
        try {
          if (!child.connected) return refuseSeal();
          child.send({ type: sealAck, ok }, (failure) => { if (failure) refuseSeal(); else sealComplete = ok; });
        } catch { refuseSeal(); }
      };
      sealTimer = setTimeout(() => acknowledgeSeal(false), sealMs);
      if (browserRuntimeElapsed()) requestStop();
      if (cancelled || !validBrowserSeal(message.task, message.images, message.containers)) return acknowledgeSeal(false);
      sealPending = true;
      function sealDone(ok) {
        sealPending = false;
        acknowledgeSeal(ok);
        if (sealTerminal !== undefined) {
          const late = performance.now() >= sealJoinCutoff;
          finish(sealTerminal && !late, late);
        }
      }
      Promise.resolve().then(() => {
        if (browserRuntimeElapsed()) requestStop();
        sealSignal.throwIfAborted();
        return onBrowserExecutableSeal(message, sealSignal);
      }).then(() => sealDone(true), () => sealDone(false));
    }
    const startup = new AbortController();
    // Rejection stops capture immediately, but the callback remains owned until
    // it returns or its original join bound expires.
    let startupCutoff, setupPending = true, setupExpired = false, admission;
    function rejectStartup(outcome = "interrupted") {
      const first = admission === undefined;
      if (first) admission = outcome;
      startup.abort();
      if (first) {
        try { onStartupRejected?.(outcome); }
        catch { error ??= "native host observation disposal failed"; }
      }
    }
    function expireReady() { if (setupPending) expireSetup(); else requestStop(); }
    function expireSetup() {
      if (!setupPending || setupExpired || settled) return;
      setupExpired = true; error ??= "native host observation setup incomplete";
      rejectStartup("deadline"); requestStop();
      if (pendingTerminal !== undefined) finish(pendingTerminal);
    }
    function expireElapsedSetup() {
      if (setupPending && admission === undefined && performance.now() >= startupCutoff) {
        expireSetup(); return true;
      }
      return false;
    }
    function checkStartup() {
      expireElapsedSetup();
      startup.signal.throwIfAborted();
    }
    const finish = (terminal, sealJoinExpired = false) => {
      if (settled) return;
      // Child close does not transfer an outstanding observation callback to
      // nobody. Join it up to the original startup deadline, never a renewed one.
      if (setupPending && !setupExpired) {
        pendingTerminal = terminal;
        if (expireElapsedSetup()) return;
        error ??= "native leader closed before host observation setup";
        rejectStartup(); return;
      }
      rejectStartup();
      stopSeal();
      stopTeardownWait?.();
      if (started && onBrowserExecutableSeal && !sealComplete) refuseSeal();
      clearTimeout(timer); clearTimeout(stopTimer); clearTimeout(killTimer); clearTimeout(setupTimer);
      signal?.removeEventListener("abort", cancel);
      // A negative acknowledgement allows the runner to clean up, but its
      // close does not establish closure of the helper's inherited descriptors.
      if (sealPending && !sealJoinExpired) {
        sealTerminal = (sealTerminal ?? true) && terminal;
        if (sealJoinCutoff === undefined) {
          sealJoinCutoff = performance.now() + deadlines.killMs;
          sealJoinTimer = setTimeout(() => finish(false, true), deadlines.killMs);
        }
        return;
      }
      settled = true;
      clearTimeout(sealJoinTimer);
      if (!terminal) {
        try {
          child?.unref(); child?.stdout?.unref?.(); child?.stderr?.unref?.();
          if (child?.connected) child.disconnect();
        } catch (failure) { error ??= failure.message; }
      }
      const result = { terminal, code, signal: exitSignal, cancelled, forced, error,
        success: terminal && code === 0 && !cancelled && !forced && error === null };
      startupOutcomes.set(result, admission);
      if (sealJoinExpired) unsettledBrowserSeals.add(result);
      resolve(result);
    };
    const send = (message) => {
      try {
        if (!child.connected) throw new Error("native IPC disconnected");
        child.send(message, (failure) => { if (failure && !settled) { error ??= failure.message; cancel(); } });
      } catch (failure) { error ??= failure.message; if (!cancelled) cancel(); }
    };
    function cancel() {
      if (!expireElapsedSetup()) requestStop();
    }
    function requestStop() {
      if (settled || cancelled) return;
      cancelled = true;
      rejectStartup();
      stopTeardownWait?.();
      if (ready) send({ type: "cancel", signal: "SIGTERM" });
      stopTimer = setTimeout(() => {
        if (settled) return;
        if (exited || child.exitCode != null || child.signalCode != null) {
          error ??= "native leader exited without drained output; descendant ownership unverified";
          finish(false); return;
        }
        forced = true;
        // Only this spawned process group, never a pid supplied by a receipt.
        try {
          if (process.platform === "linux" && child.pid) process.kill(-child.pid, "SIGKILL");
          else child.kill("SIGKILL");
        } catch (failure) { error ??= failure.message; }
        killTimer = setTimeout(() => finish(false), deadlines.killMs);
      }, deadlines.stopMs);
      // The runner waits for this acknowledgement before removing its images.
      // Abort the helper now, but still join it when the runner closes.
      acknowledgeSeal?.(false);
    }
    function start() {
      if (!ready || admission !== "accepted" || settled || cancelled || exited || startup.signal.aborted) return;
      if (performance.now() >= startupCutoff) { expireReady(); return; }
      if (onBrowserExecutableSeal) browserRunCutoff = performance.now() + deadlines.runMs;
      clearTimeout(timer); timer = setTimeout(cancel, deadlines.runMs);
      started = true;
      send({ type: "start" });
    }
    try {
      child = childProcess.spawn(process.execPath, [bootstrap, ...invocation.argv], {
        cwd, env, shell: false, windowsHide: true, detached: process.platform === "linux",
        stdio: browserDockerFd === undefined ? ["ignore", "pipe", "pipe", "ipc"] : ["ignore", "pipe", "pipe", "ipc", browserDockerFd],
      });
      child.on("error", (failure) => {
        error ??= failure.message;
        if (!child.pid) finish(true); else cancel();
      });
      for (const stream of [child.stdout, child.stderr]) stream?.on("data", (bytes) => {
        if (settled) return;
        try { log(bytes); } catch (failure) { error ??= failure.message; cancel(); }
      });
      for (const stream of [child.stdout, child.stderr]) stream?.on("error", (failure) => { error ??= failure.message; cancel(); });
      child.on("message", (message) => {
        if (message?.type === sealRequest) return browserSeal(message);
        if (message?.type === teardownRequest) {
          const { id, task, container, stop } = message, gate = env?.[browserDockerGateEnv];
          if (started && !settled && !exited && onBrowserExecutableSeal && gate && Number.isSafeInteger(id)
            && typeof stop === "boolean" && validBrowserSeal(task, [], [container])) {
            stopTeardownWait?.();
            if (cancelled || browserRuntimeElapsed()) send({ type: teardownAck, id });
            else stopTeardownWait = waitForBrowserTeardownSample(gate, { task, container, stop },
              (grant) => send({ type: teardownAck, id, ok: true, ...(stop && { deadline: grant }) }));
          }
          return;
        }
        if (settled || message?.type !== "ready" || ready) return;
        ready = true;
        if (cancelled) send({ type: "cancel", signal: "SIGTERM" });
        else if (!expireElapsedSetup()) start();
      });
      child.on("disconnect", () => {
        if (exited || settled) return;
        // Normal process exit can close IPC before the exit/close events arrive.
        // Keep the earlier runtime timer when its deadline is closer.
        if (browserRuntimeElapsed()) return cancel();
        if (browserRunCutoff !== undefined && browserRunCutoff - performance.now() <= deadlines.readyMs) return;
        clearTimeout(timer);
        timer = setTimeout(() => { error ??= "native IPC disconnected without exit"; cancel(); }, deadlines.readyMs);
      });
      child.once("exit", (value, reason) => {
        exited = true; code = value; exitSignal = reason;
        if (!expireElapsedSetup()) rejectStartup();
      });
      child.once("close", (value, reason) => {
        code = value; exitSignal = reason;
        // Latch at runner close, not when the separate helper join finishes.
        if (browserRuntimeElapsed()) cancelled = true;
        finish(true);
      });
      startupCutoff = performance.now() + deadlines.readyMs;
      timer = setTimeout(expireReady, deadlines.readyMs);
      setupTimer = setTimeout(expireSetup, deadlines.readyMs);
      signal?.addEventListener("abort", cancel, { once: true });
      if (signal?.aborted) cancel();
      // Observation/containment must precede the bootstrap start message. A
      // rejected setup still drains this owned child through normal cancellation.
      Promise.resolve().then(() => onStart?.(child.pid ?? null, startup.signal, checkStartup)).then(() => {
        // A setup continuation can run before the already-due timer callback.
        expireElapsedSetup();
        setupPending = false; clearTimeout(setupTimer);
        admission ??= "accepted";
        if (pendingTerminal !== undefined) { finish(pendingTerminal); return; }
        start();
      }, () => {
        expireElapsedSetup();
        setupPending = false; clearTimeout(setupTimer);
        error ??= "native host observation setup failed"; cancel();
        if (pendingTerminal !== undefined) finish(pendingTerminal);
      });
    } catch (failure) {
      setupPending = false; clearTimeout(setupTimer);
      error ??= failure.message;
      if (child?.pid) cancel(); else finish(true);
    }
  });
}
