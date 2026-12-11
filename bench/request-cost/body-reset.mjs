import { createReadStream, openSync, closeSync, readSync } from "node:fs";
import { constants } from "node:os";
import { createInterface } from "node:readline";
import { setTimeout as sleep } from "node:timers/promises";
import { WARM } from "./figures.mjs";
import { CONTINUE, resetUpload } from "./requests.mjs";
import { resetDumpStart, socketEvents } from "./socket-events.mjs";

const sequence = "parked-upload-reset/v3";

/** @param {number} port */
export function resetPlan(port) {
  const { head, first } = resetUpload(port);
  return { head: head.length, first: first.length, sequence };
}

// With no head queued the accepted socket first reads EAGAIN. The reactor processes
// its ready work and parks again. The interim write likewise has a ready turn of its
// own. Hold the next client action until it cannot share either of those turns.
/** @param {Parameters<typeof socketEvents>[0]} lines
 * @param {{head:number, first:number, connections:number}} plan */
async function* resetSteps(lines, { head, first, connections }) {
  const steps = ["listener-empty", "empty", "park", "wake", "park:head", "wake", "head", "writeAttempt", "continue",
    "park", "wake", "park:byte", "wake", "byte", "park:reset", "wake", "reset", "close"];
  let accepted = 0, step = 0, socket = -1, listener = -1;
  let boundary = "accept";
  let dumpInterrupted = false;
  let finalDump = "";
  for await (const { event, fd, size, limit, listener: acceptedOn } of socketEvents(lines, { overlapping: true, strictReset: true })) {
    if (event === "acceptError") {
      // The listener drains readiness after the successful accept, before the socket's first read.
      if (socket === -1 || step !== 0 || fd !== listener || size !== constants.errno.EAGAIN) {
        throw new Error(`body reset trace saw an unexpected failed accept (${size})`);
      }
      step++;
      continue;
    }
    if (event === "dump" || boundary === "terminal") {
      if (event === "dump" && boundary === "terminal" && !finalDump) finalDump = "waiting";
      else if (finalDump === "waiting" && event === "pollError" && size === constants.errno.EINTR) finalDump = "interrupted";
      else if (finalDump === "interrupted" && event === "poll" && size !== 0) finalDump = "reparked";
      else throw new Error(`body reset trace expected only a blocked final poll and the counted dump interrupt, got ${event}`);
      continue;
    }
    if (event === "accept") {
      if (socket !== -1 || accepted >= connections) throw new Error("body reset trace overlaps or exceeds the planned accepts");
      if (boundary !== "accept") throw new Error("body reset trace accepted another socket before the completed inter-connection wake");
      accepted++;
      socket = fd;
      listener = acceptedOn ?? -1;
      step = 0;
      continue;
    }
    if (socket === -1) {
      // Startup precedes the sequence. Between connections, prove the whole turn.
      if (accepted === 0) continue;
      if (boundary === "park" && event === "poll" && size !== 0) {
        boundary = accepted === connections ? "terminal" : "wake";
        yield "closed"; // Let the driver connect while this poll is still blocked.
      } else if (boundary === "wake" && event === "wake" && size === 1) {
        boundary = "accept";
      } else if (boundary === "wake" && accepted === WARM && event === "pollError" &&
        size === constants.errno.EINTR && !dumpInterrupted) {
        // Callgrind's first dump can interrupt the wait at the warmup/count cut.
        dumpInterrupted = true;
        boundary = "dump-park";
      } else if (boundary === "dump-park" && event === "poll" && size !== 0) {
        boundary = "wake";
      } else {
        throw new Error(`body reset trace expected inter-connection ${boundary}, got ${event} (${size}) after connection ${accepted}`);
      }
      continue;
    }
    const actual = event === "poll" && size !== 0 ? "park" : event === "wake" && size === 1 ? "wake" :
      fd !== socket ? "other" : event === "receiveError" && size === 11 ? "empty" :
      event === "receiveError" && size === 104 ? "reset" :
      event === "receive" && size <= Number(limit) ? (size === head ? "head" : size === first ? "byte" : "other") :
      event === "write" && size === CONTINUE.length ? "continue" : event;
    const [expected, release] = /** @type {string} */ (steps[step++]).split(":");
    if (actual !== expected) throw new Error(`body reset trace expected ${expected}, got ${actual} on connection ${accepted}`);
    if (release) yield release;
    if (actual === "close") { socket = -1; boundary = "park"; }
  }
  if (accepted !== connections || !finalDump) throw new Error("incomplete body reset trace");
}

/** Replay the log through the counted dump, including warmup, independently of live release points.
 * @param {Parameters<typeof socketEvents>[0]} lines
 * @param {{head:number, first:number, connections:number}} plan */
export async function checkBodyResets(lines, plan) {
  for await (const _ of resetSteps(lines, plan)) { /* consume to the terminal check */ }
  return { ...plan, sequence };
}

/** Replay the trace through the dump, before stopping the probe. The byte cut before
 * callgrind_control separates the measured settle from the interrupt the dump can cause.
 * @param {string} path @param {{before:number, after:number}} extent @param {Parameters<typeof checkBodyResets>[1]} plan */
export async function checkBodyResetTrace(path, { before, after }, plan) {
  const fd = openSync(path, "r");
  try {
    const last = Buffer.alloc(1);
    if (before <= 0 || before > after) throw new Error("body reset trace has an invalid counted dump extent");
    for (const cut of [before, after]) {
      if (readSync(fd, last, 0, 1, cut - 1) !== 1 || last[0] !== 10) {
        throw new Error("body reset trace ends with a missing or partial line at the counted dump");
      }
    }
  } finally {
    closeSync(fd);
  }
  async function* slice(/** @type {number} */ start, /** @type {number} */ through) {
    if (start === through) return;
    const input = createReadStream(path, { start, end: through - 1, encoding: "latin1" });
    const lines = createInterface({ input, crlfDelay: Infinity });
    try {
      yield* lines;
    } finally {
      lines.close();
      input.destroy();
    }
  }
  /** @returns {AsyncGenerator<string | typeof resetDumpStart>} */
  async function* throughDump() {
    yield* slice(0, before);
    yield resetDumpStart;
    yield* slice(before, after);
  }
  return checkBodyResets(throughDump(), plan);
}

/** @param {string} path @param {Parameters<typeof checkBodyResets>[1]} plan */
export function followBodyResets(path, plan) {
  const fd = openSync(path, "r");
  let deadline = AbortSignal.abort();
  async function* lines() {
    const buffer = Buffer.alloc(32768);
    let partial = "";
    for (;;) {
      deadline.throwIfAborted();
      const bytes = readSync(fd, buffer, 0, buffer.length, null);
      if (!bytes) { await sleep(1, undefined, { signal: deadline }); continue; }
      const batch = (partial + buffer.toString("latin1", 0, bytes)).split("\n");
      partial = /** @type {string} */ (batch.pop());
      yield* batch;
    }
  }
  const steps = resetSteps(lines(), plan);
  return {
    async wait(/** @type {string} */ expected, /** @type {AbortSignal} */ signal) {
      deadline = signal;
      signal.throwIfAborted();
      if ((await steps.next()).value !== expected) throw new Error(`body reset driver expected ${expected}`);
    },
    close() { closeSync(fd); },
  };
}
