import { createReadStream } from "node:fs";
import { createInterface } from "node:readline";
import { cases } from "./requests.mjs";
import { resetRecords } from "./socket-events.mjs";

export const RESET_OWN_SEQUENCE = "parked-reset-own/v1";
const REPLY_BYTES = 317;
const REQUEST_BUFFER = 2560;
const RESET_BUFFER = 2501;

// Linux x86-64 syscall argument slots: i = int, u = unsigned int, - = unchanged.
/** @type {Record<string, string>} */
const argTypes = {
  accept4: "i--i", epoll_ctl: "iei-", setsockopt: "iii-i", recvfrom: "i--u--",
  clock_gettime: "i-", epoll_wait: "i-ii", sendto: "i--u-i",
  shutdown: "ii", close: "u",
};

/** @param {string} arg @param {string} kind */
function abiArg(arg, kind) {
  if (kind === "-" || (kind === "e" && /^(?:EPOLL_CTL_DEL|EPOLL_CTL_MOD)$/.test(arg))) return arg;
  if (!/^(?:-?\d{1,20}|0x[\da-f]{1,16})$/i.test(arg)) return "";
  const word = BigInt(arg);
  if (word < -(1n << 63n) || word >= (1n << 64n)) return "";
  const low = word & 0xffffffffn;
  return String(kind === "u" ? low : BigInt.asIntN(32, low));
}

/** @param {number} port */
export function resetOwnPlan(port) {
  return { requestBytes: cases["reset-own"].request(port).length, sequence: RESET_OWN_SEQUENCE };
}

/** @param {(RegExp|string)[]} fields */
function describe(fields) {
  return `(${fields.map(field => typeof field === "string" ? field : field.toString()).join(", ")})`;
}

/** @param {Parameters<typeof resetRecords>[0]} lines
 * @param {{requestBytes:number, connections:number}} plan */
export async function checkResetOwnTrace(lines, { requestBytes, connections }) {
  if (![requestBytes, connections].every(n => Number.isSafeInteger(n) && n > 0)) throw new Error("reset-own trace has an invalid plan");
  let expectedStep = "";
  let expectedResult;
  let connection = 0;
  let interruptions = 0;
  const records = resetRecords(lines, () => expectedResult === undefined ? expectedStep :
    expectedStep === "result" ? `result ${expectedResult}` : `${expectedStep} then result ${expectedResult}`, { rejectOffThread: false });
  /** @param {string} wanted @param {number} [result] */
  const next = async (wanted, result) => {
    expectedStep = wanted;
    expectedResult = result;
    return (await records.next()).value ?? { name: "end" };
  };
  const fd = /^\d+$/, ptr = /^0x[\da-f]*[1-9a-f][\da-f]*$/, positive = /^[1-9]\d*$/;
  /** @param {string} wanted @param {string} got */
  const refuse = (wanted, got) => { throw new Error(`reset-own trace expected ${wanted}, got ${got} on connection ${connection}`); };
  async function rawResult(expected) {
    const row = await next("result", expected);
    if (row.name !== "result" || !Number.isSafeInteger(row.result) ||
        (expected !== undefined && row.result !== expected)) refuse(`result ${expected ?? ""}`, row.name + ":" + row.result);
    return Number(row.result);
  }
  async function nextNonClock(wanted, result) {
    let row = await next(wanted, result);
    while (row.name === "clock_gettime") {
      await rawResult(0);
      row = await next(wanted, result);
    }
    return row;
  }
  /** @param {string} name @param {(RegExp|string)[]} fields @param {import("./socket-events.mjs").ResetRecord} row */
  function match(name, fields, row) {
    const raw = row.args ?? [];
    if (row.name !== name) refuse(name, row.name);
    const types = argTypes[name];
    const args = raw.length === types.length ? raw.map((arg, i) => abiArg(arg, types[i])) : [];
    if (fields.length !== args.length || !fields.every((field, i) =>
      typeof field === "string" ? field === args[i] : field.test(args[i]))) {
      refuse(name + describe(fields), name + describe(raw));
    }
    return args;
  }
  async function result(expected) {
    const row = await nextNonClock("result", expected);
    if (row.name === "result" && row.result === -4 && expected === 1) {
      if (++interruptions > 2) refuse("at most two interrupted dump polls", String(interruptions));
      await park();
      return result(expected);
    }
    if (row.name !== "result" || !Number.isSafeInteger(row.result) ||
        (expected !== undefined && row.result !== expected)) refuse(`result ${expected ?? ""}`, row.name + ":" + row.result);
    return Number(row.result);
  }
  async function call(name, fields, expected) {
    const args = match(name, fields, await nextNonClock(name, expected));
    await result(expected);
    return args;
  }
  async function clocks() {}
  let reactor, registry, listener;
  async function park() {
    const row = await nextNonClock("blocking epoll_wait");
    const args = match("epoll_wait", [reactor ?? fd, ptr, "1024", "-1"], row);
    if (!row.blocking) refuse("pending blocking epoll_wait", row.name);
    reactor = args[0];
  }
  async function receive(socket, bytes) {
    const args = await call("recvfrom", [socket, ptr, positive, "0", "0x0", "0x0"], bytes);
    if (bytes > Number(args[2]) && bytes > 0) refuse("read within buffer", String(bytes));
  }
  try {
    for (let n = 1; n <= connections; n++) {
      connection = n;
      if (n > 1) { await result(1); await clocks(2); }
      const accepted = match("accept4", [listener ?? fd, ptr, ptr, "526336"], await nextNonClock("accept4"));
      listener = accepted[0];
      const socket = String(await result());
      if (!fd.test(socket) || socket === listener) refuse("new accepted socket", socket);
      [registry] = await call("epoll_ctl", [registry ?? fd, "EPOLL_CTL_DEL", socket, ptr], 0);
      await call("setsockopt", [socket, "6", "1", ptr, "4"], 0);
      await call("accept4", [listener, ptr, ptr, "526336"], -11);
      await receive(socket, -11);

      // Two blocked polls are fixed before the request is released. The first
      // absorbs the prior close turn; the second is the request's own turn.
      await clocks(1); await park(); await result(1); await clocks(3);
      await park(); await result(1); await clocks(2);
      await receive(socket, requestBytes);
      await clocks(n === 1 ? 2 : 1, "0");
      await call("sendto", [socket, ptr, String(REPLY_BYTES), "16384", "0x0", "0"], REPLY_BYTES);
      await clocks(1); await park(); await result(1); await clocks(2);
      await receive(socket, -104);
      await call("shutdown", [socket, "1"], -107);
      await call("epoll_ctl", [registry, "EPOLL_CTL_MOD", socket, "0x0"], 0);
      await call("close", [socket], 0);
      await clocks(1); await park();
    }
    await result(1);
    const end = await nextNonClock("end");
    if (end.name !== "end") refuse("end of trace", end.name);
  } finally {
    await records.return(undefined);
  }
  return { ...resetOwnPlan(0), requestBytes, connections, sequence: RESET_OWN_SEQUENCE };
}

/** @param {string} path @param {{requestBytes:number, connections:number}} plan */
export function checkResetOwnFile(path, plan) {
  const lines = createInterface({ input: createReadStream(path), crlfDelay: Infinity });
  return checkResetOwnTrace(lines, plan).finally(() => lines.close());
}
