import { createReadStream, openSync, closeSync, readSync, statSync } from "node:fs";
import { createInterface } from "node:readline";
import { setTimeout as sleep } from "node:timers/promises";
import { WARM } from "./figures.mjs";
import { CONTINUE, resetUpload } from "./requests.mjs";
import { resetDumpStart, resetRecords, warmDumpStart, warmDumpEnd } from "./socket-events.mjs";

const sequence = "parked-upload-reset/v6";

// Linux x86-64 syscall argument slots: i = int, u = unsigned int, - = unchanged.
// e is an int that Valgrind decodes to a label; match the existing labels exactly.
/** @type {Record<string, string>} */
const argTypes = {
  accept4: "i--i", epoll_ctl: "iei-", setsockopt: "iii-i",
  recvfrom: "i--u--", sendto: "i--u-i", shutdown: "ii", close: "u", write: "u--",
  epoll_wait: "i-ii", clock_gettime: "i-",
};

/** @param {string} arg @param {string} kind */
function abiArg(arg, kind) {
  if (kind === "-" || (kind === "e" && /^(?:EPOLL_CTL_DEL|EPOLL_CTL_MOD)$/.test(arg))) return arg;
  // Valgrind can print a full register, not just the bits the kernel consumes.
  if (!/^(?:-?\d{1,20}|0x[\da-f]{1,16})$/.test(arg)) return "";
  const word = BigInt(arg);
  if (word < -(1n << 63n) || word >= (1n << 64n)) return "";
  const low = word & 0xffffffffn;
  return String(kind === "u" ? low : BigInt.asIntN(32, low));
}

/** @param {number} port */
export function resetPlan(port) {
  const { head, first } = resetUpload(port);
  return { head: head.length, first: first.length, sequence };
}

// Keep a malformed entry from copying an unbounded field or argument list into a refusal.
/** @param {(RegExp|string)[]} fields */
function describeArgs(fields) {
  const shown = fields.slice(0, 8).map(field => typeof field === "string"
    ? JSON.stringify(field.length > 32 ? field.slice(0, 29) + "..." : field) : String(field));
  if (fields.length > shown.length) shown.push(`... ${fields.length - shown.length} more`);
  return `(${shown.join(", ")})`;
}

// Each helper consumes both halves of one call, except park(): its outstanding
// completion is what lets the client release a piece while the server is waiting.
/** @param {Parameters<typeof resetRecords>[0]} lines
 * @param {{head:number, first:number, connections:number}} plan */
async function* resetSteps(lines, { head, first, connections }) {
  if (![head, first, connections].every(n => Number.isSafeInteger(n) && n > 0)) throw new Error("body reset trace has an invalid plan");
  let expectedStep = "";
  /** @type {number | undefined} */
  let expectedResult;
  const records = resetRecords(lines, () => expectedResult === undefined ? expectedStep :
    expectedStep === "result" ? `result ${expectedResult}` : `${expectedStep} then result ${expectedResult}`);
  /** @param {string} wanted @param {number} [result] */
  const next = async (wanted, result) => {
    expectedStep = wanted;
    expectedResult = result;
    return (await records.next()).value ?? { name: "end" };
  };
  const fd = /^\d+$/, ptr = /^0x[\da-f]*[1-9a-f][\da-f]*$/, positive = /^[1-9]\d*$/;
  /** @param {string} wanted @param {string} got */
  const refuse = (wanted, got) => { throw new Error(`body reset trace expected ${wanted}, got ${got}`); };
  /** @param {string} name @param {(RegExp|string)[]} fields @param {import("./socket-events.mjs").ResetRecord} row */
  function match(name, fields, row) {
    const raw = row.args ?? [];
    if (row.name !== name) refuse(name, row.name);
    const types = argTypes[name];
    const args = raw.length === types.length ? raw.map((arg, i) => abiArg(arg, types[i])) : [];
    if (fields.length !== args.length || !fields.every((field, i) =>
      typeof field === "string" ? field === args[i] : field.test(args[i]))) {
      refuse(name + describeArgs(fields), name + describeArgs(raw));
    }
    return args;
  }
  /** @param {number} [expected] */
  async function result(expected) {
    const row = await next("result", expected);
    if (row.name !== "result" || !Number.isSafeInteger(row.result) ||
        (expected !== undefined && row.result !== expected)) refuse(`result ${expected ?? ""}`, row.name + ":" + row.result);
    return Number(row.result);
  }
  /** @param {string} name @param {(RegExp|string)[]} fields @param {number} expected */
  async function call(name, fields, expected) {
    const args = match(name, fields, await next(name, expected));
    await result(expected);
    return args;
  }
  /** @param {number} n */
  async function clocks(n) {
    for (let i = 0; i < n; i++) await call("clock_gettime", ["1", ptr], 0);
  }
  /** @type {string | undefined} */
  let reactor, registry, waker, listener;
  /** @type {boolean | undefined} */
  let expectedWake;
  async function park() {
    const row = await next("blocking epoll_wait");
    const args = match("epoll_wait", [reactor ?? fd, ptr, "1024", /^(?:-1|[1-9]\d*)$/], row);
    if (!row.blocking) refuse("pending blocking epoll_wait", row.name);
    reactor = args[0];
  }
  /** @param {string} end */
  async function dump(end) {
    let row = await next(`interrupted poll or blocked final poll at ${end}`);
    if (row.name === "result" && row.result === -4) {
      await clocks(3);
      await park();
      row = await next(`blocked final poll at ${end}`);
    }
    if (row.name !== end) refuse(`blocked final poll at ${end}`, row.name);
  }
  try {
    for (let n = 1; n <= connections; n++) {
      if (n > 1) { await result(1); await clocks(2); }
      const accepted = match("accept4", [listener ?? fd, ptr, ptr, "526336"], await next("accept4"));
      listener = accepted[0];
      const socket = String(await result());
      if (!fd.test(socket) || socket === listener) refuse("new accepted socket", socket);
      // Valgrind 3.26's epoll decoder names operations off by one: DEL for registration,
      // MOD for removal. If an update corrects the labels, diagnose the refusal rather
      // than loosening the verifier.
      [registry] = await call("epoll_ctl", [registry ?? fd, "EPOLL_CTL_DEL", socket, ptr], 0);
      await call("setsockopt", [socket, "6", "1", ptr, "4"], 0);
      await call("accept4", [listener, ptr, ptr, "526336"], -11);
      const readArgs = [socket, ptr, positive, "0", "0x0", "0x0"];
      // The trace can include one CLOCK_MONOTONIC_COARSE sample before this read.
      let row = await next("clock_gettime then result 0, or recvfrom then result -11");
      if (row.name === "clock_gettime") {
        match("clock_gettime", ["6", ptr], row);
        await result(0);
        row = await next("recvfrom", -11);
      }
      match("recvfrom", readArgs, row);
      await result(-11);
      await clocks(1); await park(); await result(1); await clocks(3);
      await park(); yield "head"; await result(1); await clocks(2);
      const receive = async (/** @type {number} */ bytes) => {
        const args = await call("recvfrom", readArgs, bytes);
        if (bytes > Number(args[2])) refuse("read within buffer", String(bytes));
      };
      await receive(head);
      await clocks(1);
      let wake = false;
      row = await next("write or sendto");
      if (row.name === "write") {
        [waker] = match("write", [waker ?? fd, ptr, "8"], row);
        await result(8);
        wake = true;
      } else if (row.name === "sendto") {
        match("sendto", [socket, ptr, String(CONTINUE.length), "16384", "0x0", "0"], row);
        await result(CONTINUE.length);
      } else refuse("write or sendto", row.name);
      if (expectedWake === undefined) expectedWake = wake;
      else if (expectedWake !== wake) refuse("same wake sequence", wake ? "write" : "sendto");
      if (wake && new Set([socket, listener, waker, registry, reactor]).size !== 5) refuse("distinct descriptors", "alias");
      if (!wake && new Set([socket, listener, registry, reactor]).size !== 4) refuse("distinct descriptors", "alias");
      if (wake) await call("sendto", [socket, ptr, String(CONTINUE.length), "16384", "0x0", "0"], CONTINUE.length);
      await clocks(2); await park();
      if (wake) {
        await result(1); await clocks(4); await park();
      }
      yield "byte";
      await result(1); await clocks(2);
      await receive(first);
      await clocks(2); await park(); yield "reset"; await result(1); await clocks(2);
      await receive(-104);
      await call("shutdown", [socket, "1"], -107);
      await call("epoll_ctl", [registry, "EPOLL_CTL_MOD", socket, "0x0"], 0);
      await call("close", [socket], 0);
      await clocks(1); await park(); yield "closed";
      if (n === WARM && n < connections) {
        const cut = await next("warm-start");
        if (cut.name !== "warm-start") refuse("warm-start", cut.name);
        await dump("warm-end");
      }
    }
    const cut = await next("blocked final poll at counted dump");
    if (cut.name !== "counted-start") refuse("blocked final poll at counted dump", cut.name);
    await dump("end");
  } finally {
    await records.return(undefined);
  }
}

/** Replay the log through the counted dump, including warmup, independently of live release points.
 * @param {Parameters<typeof resetRecords>[0]} lines
 * @param {{head:number, first:number, connections:number}} plan */
export async function checkBodyResets(lines, plan) {
  for await (const _ of resetSteps(lines, plan)) { /* consume to the terminal check */ }
  return { ...plan, sequence };
}

/** Replay the extent captured before stopping the probe. The byte cuts around
 * each callgrind_control separate its possible interrupt from the rest of the window.
 * @param {string} path @param {{warmBefore:number, warmAfter:number, before:number, after:number}} extent @param {Parameters<typeof checkBodyResets>[1]} plan */
export async function checkBodyResetTrace(path, { warmBefore, warmAfter, before, after }, plan) {
  const fd = openSync(path, "r");
  try {
    const last = Buffer.alloc(1);
    const cuts = [warmBefore, warmAfter, before, after];
    if (!cuts.every((cut, i) => Number.isSafeInteger(cut) && cut > 0 && (!i || cut >= cuts[i - 1]))) throw new Error("body reset trace has an invalid counted dump extent");
    for (const cut of cuts) {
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
  /** @returns {AsyncGenerator<string | import("./socket-events.mjs").DumpCut>} */
  async function* throughDump() {
    yield* slice(0, warmBefore);
    yield warmDumpStart;
    yield* slice(warmBefore, warmAfter);
    yield warmDumpEnd;
    yield* slice(warmAfter, before);
    yield resetDumpStart;
    yield* slice(before, after);
  }
  return checkBodyResets(throughDump(), plan);
}

/** @param {string} path @param {Parameters<typeof checkBodyResets>[1]} plan */
export function followBodyResets(path, plan) {
  const fd = openSync(path, "r");
  let deadline = AbortSignal.abort();
  /** @type {{offset:number, marker: typeof warmDumpStart | typeof warmDumpEnd}[]} */
  const cuts = [];
  async function* lines() {
    const buffer = Buffer.alloc(32768);
    let partial = "", offset = 0;
    for (;;) {
      deadline.throwIfAborted();
      const bytes = readSync(fd, buffer, 0, buffer.length, null);
      if (!bytes) { await sleep(1, undefined, { signal: deadline }); continue; }
      const batch = (partial + buffer.toString("latin1", 0, bytes)).split("\n");
      partial = /** @type {string} */ (batch.pop());
      for (const line of batch) {
        while (cuts[0]?.offset === offset) {
          const { marker } = cuts[0];
          cuts.shift();
          yield marker;
        }
        if (cuts.length && cuts[0].offset < offset + line.length + 1) throw new Error("body reset trace has a partial warmup dump line");
        offset += line.length + 1;
        yield line;
      }
    }
  }
  const steps = resetSteps(lines(), plan);
  return {
    cut(/** @type {typeof warmDumpStart | typeof warmDumpEnd} */ marker) {
      const offset = statSync(path).size;
      cuts.push({ offset, marker });
      return offset;
    },
    async wait(/** @type {string} */ expected, /** @type {AbortSignal} */ signal) {
      deadline = signal;
      signal.throwIfAborted();
      if ((await steps.next()).value !== expected) throw new Error(`body reset driver expected ${expected}`);
    },
    close() { closeSync(fd); },
  };
}
