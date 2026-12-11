import { openSync, closeSync, readSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";
import { CONTINUE, resetUpload } from "./requests.mjs";
import { socketEvents } from "./socket-events.mjs";

const sequence = "parked-upload-reset/v1";

/** @param {number} port */
export function resetPlan(port) {
  const { head, first } = resetUpload(port);
  return { head: head.length, first: first.length, sequence };
}

// With no head queued the accepted socket first reads EAGAIN. The reactor processes
// its ready work and parks again. The interim write likewise has a ready turn of its
// own. Hold the next client action until it cannot share either of those turns.
/** @param {Iterable<string> | AsyncIterable<string>} lines
 * @param {{head:number, first:number, connections:number}} plan */
async function* resetSteps(lines, { head, first, connections }) {
  const steps = ["empty", "park", "wake", "park:head", "wake", "head", "writeAttempt", "continue",
    "park", "wake", "park:byte", "wake", "byte", "park:reset", "wake", "reset", "close"];
  let accepted = 0, step = 0, socket = -1, closing = false;
  for await (const { event, fd, size, limit } of socketEvents(lines, { overlapping: true, reactor: true })) {
    if (event === "accept") {
      if (socket !== -1 || closing || ++accepted > connections) throw new Error("body reset trace overlaps or exceeds the planned accepts");
      socket = fd;
      step = 0;
      continue;
    }
    if (socket === -1) {
      if (closing && event === "poll" && size !== 0) { closing = false; yield "closed"; }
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
    if (actual === "close") { socket = -1; closing = true; }
  }
  if (accepted !== connections || socket !== -1 || closing) throw new Error("incomplete body reset trace");
}

/** Replay the whole log, including warmup, independently of the live release points.
 * @param {Iterable<string> | AsyncIterable<string>} lines
 * @param {{head:number, first:number, connections:number}} plan */
export async function checkBodyResets(lines, plan) {
  for await (const _ of resetSteps(lines, plan)) { /* consume to the terminal check */ }
  return { ...plan, sequence };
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
