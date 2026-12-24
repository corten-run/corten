// Valgrind's syscall log, not code in the counted program. The driver uses clients serially.
import { closeSync, openSync, readSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";

export const POST_CLOSE_SEQUENCE = "held-fin/v1";
export const REFUSAL_CLOSE_SEQUENCE = "parked-fin/v2";
export const FEED_CLOSE_SEQUENCE = "idle-feed-fin/v2";

/** Decode reads of the accepted socket by the serving thread. A nonblocking miss or EOF adds no bytes.
 * @param {((socket: number, listener: number) => void) | undefined} [onAccept] When absent, only one connection is expected.
 * @param {{ shutWrite?(): void, wrote?(bytes: number): void, receive?(asked: number, ok: boolean, result: number): void, reading?(asked: number, ok: boolean, result: number): void, closed(): void }} [closing] */
function socketReads(onAccept, closing) {
  let call;
  let operation = "";
  let asked = 0;
  let socket;
  let listener = 0;
  let writeClosed = false;
  return (/** @type {string} */ line) => {
    const start = /^(SYSCALL\[\d+,1\]\(\d+\)) sys_(accept4?|recvfrom|shutdown|close|writev?|sendto|sendmsg)\s*\(\s*(\d+)(?=\s*[,)])/.exec(line);
    if (start) {
      operation = /** @type {string} */ (start[2]);
      const receive = operation === "recvfrom" && /,\s*(0x[\da-f]+|\d+),\s*0,\s*0x0,\s*0x0\s*\)/i.exec(line);
      const shutWrite = closing && operation === "shutdown" && /,\s*(?:1|0x1)\s*\)/.test(line);
      const closeSocket = closing && operation === "close";
      asked = receive ? Number(receive[1]) : 0;
      const write = closing?.wrote && /^(write|send)/.test(operation);
      if (operation.startsWith("accept")) listener = Number(start[3]);
      call = operation.startsWith("accept") || (Number(start[3]) === socket && (receive || shutWrite || closeSocket || write)) ? start[1] : undefined;
    }
    if (!call || !line.startsWith(call)) return 0;
    const result = /--> (Success|Failure)\((0x[\da-f]+|\d+)\)/i.exec(line);
    if (!result) {
      if (/--> (?:Success|Failure)\(/i.test(line)) throw new Error("malformed syscall result on the accepted-socket trace");
      return 0; // An asynchronous syscall returns on a later line with the same ID.
    }
    call = undefined;
    const ok = result[1] === "Success";
    const value = Number(result[2]);
    if (/^(write|send)/.test(operation)) {
      closing?.wrote?.(ok ? value : 0);
      return 0;
    }
    if (operation === "shutdown") {
      if (ok && value === 0) {
        closing?.shutWrite?.();
        writeClosed = true;
      }
      return 0;
    }
    if (operation === "close") {
      if (ok && value === 0) {
        socket = undefined;
        closing?.closed();
        writeClosed = false;
      }
      return 0;
    }
    if (operation === "recvfrom") {
      closing?.reading?.(asked, ok, value);
      if (writeClosed) closing?.receive?.(asked, ok, value);
      return ok ? value : 0;
    }
    if (!ok) return 0;
    if (!onAccept && socket !== undefined) throw new Error("split trace holds more than one accepted connection");
    onAccept?.(value, listener);
    socket = value;
    writeClosed = false;
    return 0;
  };
}

/** @typedef {{first?: "waiting" | "other", parked?: true, poll?: string, wakeWrite?: true, wakePending?: string, strayWrite?: true, invalid?: true, eof?: true, closed?: true}} CloseRead */

/** @param {CloseRead} close @param {number} asked @param {boolean} ok @param {number} result @param {boolean} [parked] */
function closeRead(close, asked, ok, result, parked) {
  if (parked && close.first && (close.poll || close.eof || asked === 0 || (ok ? !close.parked || result !== 0 : result !== 11))) {
    close.invalid = true;
  }
  close.first ??= asked === 1 && !ok && result === 11 ? "waiting" : "other";
  if (asked > 0 && ok && result === 0) close.eof = true;
}

/** The driver needs the first nonzero-timeout poll entry to send FIN. The completed
 * trace pairs each such entry with its return, not with the event that woke it.
 * @param {CloseRead} close @param {string} line */
function closePark(close, line) {
  if (close.first !== "waiting" || close.invalid || close.eof || close.closed) return;
  const wait = /^(SYSCALL\[\d+,1\]\(\d+\)) sys_epoll_(?:wait|pwait)\s*\([^,]*,[^,]*,[^,]*,\s*(0x[\da-f]+|-?\d+)\s*[,)]/i.exec(line);
  if (wait) {
    if (close.poll) { close.invalid = true; return; }
    if (Number(wait[2]) === 0) return;
    close.parked = true;
    close.poll = wait[1];
  }
  if (!close.poll || !line.startsWith(close.poll + " ")) return;
  const result = /--> (Success|Failure)\((0x[\da-f]+|\d+)\)/i.exec(line);
  if (!result) return;
  close.poll = undefined;
  if (result[1] !== "Success") close.invalid = true;
}

/** @param {CloseRead} close @param {boolean} parked */
function waiting(close, parked) {
  return close.first === "waiting" && (!parked || (close.parked === true && !close.invalid));
}

/** @param {string} path @param {(line: string) => void} consume */
function followLines(path, consume) {
  const fd = openSync(path, "r");
  const buffer = Buffer.alloc(32768);
  let partial = "";
  function advance() {
    const n = readSync(fd, buffer, 0, buffer.length, null);
    if (!n) return false;
    const lines = (partial + buffer.toString("latin1", 0, n)).split("\n");
    partial = /** @type {string} */ (lines.pop());
    for (const line of lines) consume(line);
    return true;
  }
  return { advance, close() { closeSync(fd); } };
}

/** Apply the same accepted-socket checks live and to the complete log.
 * @param {number} requestBytes */
function feedTrace(requestBytes) {
  let accepted = 0, received = 0, written = 0, turns = 0, socket = 0, listener = 0, reactor = 0, wakeFd = 0;
  /** @type {1 | 2 | undefined} */
  let expectedTurns;
  let close = /** @type {CloseRead} */ ({});
  const fail = () => { throw new Error("expected idle feed write, reactor wait, FIN and close on connection " + accepted); };
  const read = socketReads((fd, from) => {
    if (accepted && (!close.closed || close.strayWrite)) fail();
    accepted++;
    socket = fd;
    listener = from;
    received = written = turns = 0;
    close = {};
  }, {
    wrote(bytes) {
      if (!bytes || received !== requestBytes || written || close.wakePending) fail();
      const wakeWrite = close.wakeWrite === true;
      const turnsForWake = wakeWrite ? 2 : 1;
      if (expectedTurns === undefined) expectedTurns = turnsForWake;
      else if (expectedTurns !== turnsForWake) fail();
      written = bytes;
      close = { first: "waiting", ...(wakeWrite && { wakeWrite: true }) };
      turns = 0;
    },
    reading(asked, ok, result) {
      if (!asked || close.eof) fail();
      if (!close.first) {
        if (ok || result !== 11) fail();
        close.first = "waiting";
      } else if (!ok || close.poll || turns !== (written ? expectedTurns : 2)) fail();
      else if (written) {
        if (result !== 0) fail();
        close.eof = true;
      } else if (received || result > asked || result !== requestBytes) fail();
    },
    shutWrite() { if (!close.eof) fail(); },
    closed() {
      if (!close.eof) fail();
      close.closed = true;
    },
  });
  return {
    consume(/** @type {string} */ line) {
      // Accept resets the per-socket total, even when the descriptor is reused.
      const bytes = read(line);
      received += bytes;
      // The thread's next line is the result of the wake it is in: whole, and no other call's.
      if (close.wakePending && /^SYSCALL\[\d+,1\]/.test(line)) {
        if (!line.startsWith(close.wakePending + " ") || /\) sys_/.test(line) || !/--> Success\((?:0x)?8\)/.test(line)) fail();
        close.wakePending = undefined;
      }
      const polled = /^SYSCALL\[\d+,1\]\(\d+\) sys_epoll_p?wait\s*\(\s*(\d+)\s*,/.exec(line);
      if (polled) reactor = Number(polled[1]);
      // Besides the answer, the one write a feed may make is the whole eventfd wake.
      const wake = /^(SYSCALL\[\d+,1\]\(\d+\)) sys_(writev?|sendto|sendmsg)\s*\(\s*(\d+)\s*,(?:\s*[^,]+\s*,\s*(\d+)\s*\))?/.exec(line);
      // After a close no feed is open. Only a process told to stop writes there, and only after
      // the last connection: the next accept refuses such a write.
      if (wake && close.closed) close.strayWrite = true;
      else if (wake && Number(wake[3]) !== socket && accepted && received === requestBytes) {
        const fd = Number(wake[3]);
        if (written || close.wakeWrite || wake[2] !== "write" || wake[4] !== "8" || fd === listener || fd === reactor || (wakeFd && wakeFd !== fd)) fail();
        wakeFd = fd;
        close.wakeWrite = true;
        if (/--> \[async\]/.test(line)) close.wakePending = wake[1];
        else if (!/--> Success\((?:0x)?8\)/.test(line)) fail();
      }
      const pending = close.poll;
      closePark(close, line);
      if (!pending && close.poll && ++turns > (written ? expectedTurns : 2)) fail();
      if (pending && !close.poll && !/--> Success\((?:0x)?1\)/.test(line)) fail();
      if (close.invalid) fail();
    },
    ready(/** @type {number} */ connection, /** @type {number} */ bytes, /** @type {boolean} */ drained) {
      if (accepted > connection || (!drained && accepted === connection && close.eof)) fail();
      // The first ready turn is the socket registration or the timer waker. Hold
      // the request and FIN until the next non-zero-timeout wait is outstanding.
      if (accepted !== connection || (bytes && !written)) return false;
      if (!(drained ? close.closed : close.poll && turns === (written ? expectedTurns : 2))) return false;
      if (written !== bytes) fail();
      return true;
    },
    finish(/** @type {number} */ connections) {
      if (accepted !== connections || !close.closed) fail();
    },
  };
}

/** @param {string} path @param {number} requestBytes */
export function followFeeds(path, requestBytes) {
  const trace = feedTrace(requestBytes);
  const log = followLines(path, trace.consume);
  let connection = 0, bytes = 0;
  async function wait(/** @type {AbortSignal} */ signal, /** @type {boolean} */ drained) {
    while (!trace.ready(connection, bytes, drained)) {
      signal.throwIfAborted();
      if (!log.advance()) await sleep(1, undefined, { signal });
    }
    signal.throwIfAborted();
  }
  return {
    head(/** @type {AbortSignal} */ signal) {
      connection++;
      bytes = 0;
      return wait(signal, false);
    },
    waiting(/** @type {AbortSignal} */ signal, /** @type {number} */ size) {
      bytes = size;
      return wait(signal, false);
    },
    drained(/** @type {AbortSignal} */ signal) { return wait(signal, true); },
    close: log.close,
  };
}

/** @param {Iterable<string> | AsyncIterable<string>} lines @param {number} requestBytes @param {number} connections */
export async function checkFeedClose(lines, requestBytes, connections) {
  const trace = feedTrace(requestBytes);
  for await (const line of lines) trace.consume(line);
  trace.finish(connections);
  return { requestBytes, connections, sequence: FEED_CLOSE_SEQUENCE };
}

/** Whether a line enters a blocking `epoll_wait` on the serving thread: timeout -1 (as a
 * 32-bit int) and a result that arrives on a later line.
 * @param {string} line */
export function blockedPoll(line) {
  const wait = /^SYSCALL\[\d+,1\]\(232\) sys_epoll_wait\s*\(\s*[^,()]+,\s*[^,()]+,\s*[^,()]+,\s*(-?\d{1,20}|0x[\da-f]{1,16})\s*\)\s*--> \[async\] \.\.\.\s*$/i.exec(line);
  return Boolean(wait && BigInt.asIntN(32, BigInt(wait[1]) & 0xffffffffn) === -1n);
}

/** Follow the live log between writes. A timer only retries a read of the log; it never releases a piece.
 * @param {string} path @param {boolean} [multiple] Follow serial accepts, keeping the cumulative byte count.
 * @param {boolean | "parked" | "reset" | "upload"} [watchClose] Observe the first direct read after shut-write, or before an upload head. */
export function followReads(path, multiple = false, watchClose = false) {
  let accepted = 0;
  let close = /** @type {CloseRead} */ ({});
  let reset = false;
  let headWait = 0;
  let headPark = 0;
  let headPolls = 0;
  const read = socketReads(multiple ? () => {
    if ((watchClose === "parked" || watchClose === "reset") && accepted && !close.closed) throw new Error(`${watchClose === "reset" ? "reset" : "refusal"} trace overlaps accepted sockets`);
    accepted++;
    close = {};
    reset = false;
  } : undefined, watchClose === "upload" ? {
    reading: (asked, ok, result) => {
      if (asked && !ok && result === 11) headWait = accepted;
    },
    closed() {},
  } : watchClose === "reset" ? {
    reading: (asked, ok, result) => {
      if (asked && !ok && result === 11) headWait = accepted;
      // Linux EAGAIN before the next head is normal. EOF or any other ending is not a reset.
      if (reset || !asked || (ok ? result === 0 || result > asked : result !== 11 && result !== 104)) close.invalid = true;
      if (!ok && result === 104) reset = true; // ECONNRESET
    },
    shutWrite: () => { if (!reset) close.invalid = true; },
    closed: () => { close.closed = true; },
  } : watchClose ? { receive: (asked, ok, result) => closeRead(close, asked, ok, result, watchClose === "parked"), closed: () => { close.closed = true; } } : undefined);
  let received = 0;
  const log = followLines(path, line => {
    received += read(line);
    if (watchClose === "reset" && headWait && headPark < headWait && blockedPoll(line)) {
      headPolls++;
      if (headPolls >= headWait * 2) headPark = headWait;
    }
    if (watchClose === "parked") closePark(close, line);
  });
  const { advance } = log;
  /** @param {number} connection @param {AbortSignal} signal @param {boolean} drained */
  async function awaitClose(connection, signal, drained) {
    for (;;) {
      signal.throwIfAborted();
      if (accepted > connection) throw new Error(`close trace passed connection ${connection}`);
      const ready = waiting(close, watchClose === "parked");
      if (accepted === connection && (close.invalid || (drained ? close.closed : ready || close.first === "other" || close.eof || close.closed))) {
        if (!ready || (drained ? !close.eof : close.eof || close.closed)) {
          throw new Error(`close trace does not prove ${drained ? "FIN was drained" : watchClose === "parked" ? "a reactor turn with held FIN" : "a held FIN"} on connection ${connection}`);
        }
        return;
      }
      if (!advance()) await sleep(1, undefined, { signal });
    }
  }
  return {
    async beforeHead(/** @type {number} */ connection, /** @type {AbortSignal} */ signal) {
      while ((watchClose === "reset" ? headPark : headWait) < connection) {
        signal.throwIfAborted();
        if (!advance()) await sleep(1, undefined, { signal });
      }
      if (accepted !== connection) throw new Error(`upload trace passed connection ${connection}`);
    },
    async through(/** @type {number} */ wanted, /** @type {number} */ patience) {
      const deadline = performance.now() + patience;
      while (received < wanted) {
        if (performance.now() >= deadline) throw new Error(`probe read ${received} bytes, expected ${wanted}`);
        if (!advance()) await sleep(1);
      }
      if (received !== wanted) throw new Error(`probe read across the split at ${wanted}`);
    },
    async resetClosed(/** @type {number} */ connection, /** @type {number} */ bytes, /** @type {AbortSignal} */ signal) {
      while (accepted < connection || !close.closed) {
        signal.throwIfAborted();
        if (!advance()) await sleep(1, undefined, { signal });
      }
      if (accepted !== connection || close.invalid || !reset || received !== connection * bytes) {
        throw new Error(`trace does not prove a reset after the complete request on connection ${connection}`);
      }
    },
    waitingForFin(/** @type {number} */ connection, /** @type {AbortSignal} */ signal) {
      return awaitClose(connection, signal, false);
    },
    drained(/** @type {number} */ connection, /** @type {AbortSignal} */ signal) {
      return awaitClose(connection, signal, true);
    },
    close: log.close,
  };
}

/** Recheck the complete trace, not just what the driver saw before sending FIN.
 * @param {Iterable<string> | AsyncIterable<string>} lines
 * @param {{end: number, connections: number}} plan */
export async function checkRefusalClose(lines, { end, connections }) {
  let at = 0;
  let shut = false;
  let accepted = 0;
  let close = /** @type {CloseRead} */ ({});
  const done = () => {
    if (at !== end || !shut || !waiting(close, true) || !close.eof || !close.closed) {
      throw new Error(`refusal trace does not prove the request, reactor turn and FIN on connection ${accepted}`);
    }
  };
  const read = socketReads(() => {
    if (accepted) done();
    if (++accepted > connections) throw new Error(`refusal trace holds more than ${connections} connections`);
    at = 0;
    shut = false;
    close = {};
  }, {
    shutWrite: () => {
      if (shut || at !== end) close.invalid = true;
      shut = true;
    },
    receive: (asked, ok, result) => closeRead(close, asked, ok, result, true),
    closed: () => { close.closed = true; },
  });
  for await (const line of lines) {
    const size = read(line);
    at += size;
    closePark(close, line);
  }
  if (accepted !== connections) throw new Error(`refusal trace accepted ${accepted} of ${connections} connections`);
  done();
  return { end, close: REFUSAL_CLOSE_SEQUENCE, drained: accepted };
}

/** Each newly accepted connection read the head separately, and a read that started in the
 * body brought the entire following request with it. The next accept cannot stand for a
 * missing tail on the previous connection, even when Linux reuses its descriptor.
 * @param {Iterable<string> | AsyncIterable<string>} lines
 * @param {{head: number, bodyEnd: number, end: number, connections: number, heldFin?: boolean}} bounds */
export async function checkPostReads(lines, { head, bodyEnd, end, connections, heldFin }) {
  let at = 0;
  let accepted = 0;
  let sawHead = false;
  let start = -1;
  let close = /** @type {CloseRead} */ ({});
  const starts = [];
  const done = () => {
    if (at !== end || start < 0) throw new Error(`post-body trace does not prove one read from the body through the tail of connection ${accepted}`);
    if (heldFin && (close.first !== "waiting" || !close.eof || !close.closed)) throw new Error(`post-body trace does not prove a waiting read and then FIN on connection ${accepted}`);
    starts.push(start);
  };
  const read = socketReads(() => {
    if (accepted) done();
    if (++accepted > connections) throw new Error(`post-body trace holds more than ${connections} connections`);
    at = 0;
    sawHead = false;
    start = -1;
    close = {};
  }, heldFin ? {
    receive: (asked, ok, result) => closeRead(close, asked, ok, result),
    closed: () => { close.closed = true; },
  } : undefined);
  for await (const line of lines) {
    const size = read(line);
    const from = at;
    at += size;
    if ((!sawHead && at > head) || at > end) throw new Error(`post-body trace crosses the planned cut on connection ${accepted}`);
    if (at === end && from >= head && from < bodyEnd) start = from - head;
    if (at === head) sawHead = true;
  }
  if (accepted !== connections) throw new Error(`post-body trace accepted ${accepted} of ${connections} connections`);
  done();
  return { head, end, starts, ...(heldFin && { close: POST_CLOSE_SEQUENCE, drained: starts.length }) };
}

/** Independently compare every completed read to the planned cuts, including each final piece.
 * @param {Iterable<string> | AsyncIterable<string>} lines @param {number[]} cuts cumulative, including the head's end @param {number} requests */
export async function checkSplitReads(lines, cuts, requests) {
  const read = socketReads();
  let at = 0;
  let cut = 0;
  let complete = 0;
  for await (const line of lines) {
    at += read(line);
    const end = /** @type {number} */ (cuts[cut]);
    if (at > end) throw new Error(`probe read across the split at ${end} of request ${complete + 1} (through ${at})`);
    if (at !== end) continue;
    if (++cut === cuts.length) {
      complete++;
      at = cut = 0;
    }
  }
  if (at || cut || complete !== requests) throw new Error(`probe read boundaries verified for ${complete} of ${requests} requests`);
}
