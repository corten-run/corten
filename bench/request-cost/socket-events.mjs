// Valgrind's syscall log, not instrumentation in the counted program. The probe serves
// on thread 1, and the driver opens the next connection only after reading this reply.

export const resetDumpStart = Symbol("counted reset dump requested");
export const warmDumpStart = Symbol("warm reset dump requested");
export const warmDumpEnd = Symbol("warm reset dump returned");

/** @typedef {typeof warmDumpStart | typeof warmDumpEnd | typeof resetDumpStart} DumpCut */
/** @typedef {{name:string, args?:string[], result?:number, blocking?:boolean}} ResetRecord */

// Linux x86-64: verify the number as well as Valgrind's decoded call name.
const resetNumbers = { accept4: 288, epoll_ctl: 233, setsockopt: 54, recvfrom: 45,
  clock_gettime: 228, epoll_wait: 232, write: 1, sendto: 44, shutdown: 48, close: 3 };

// Only the spelling and width of numeric arguments, never values or symbolic text.
/** @param {string} fields */
function resetArgShape(fields) {
  const raw = fields.trim();
  const args = raw ? raw.split(/\s*,\s*/) : [];
  const width = (/** @type {number} */ digits) => digits > 99 ? "99+" : String(digits);
  const shown = args.slice(0, 6).map(arg => {
    if (/^0x[\da-f]+$/i.test(arg)) return `hex:${width(arg.length - 2)}`;
    if (/^\d+$/.test(arg)) return `dec:${width(arg.length)}`;
    if (/^-\d+$/.test(arg)) return `signed:${width(arg.length - 1)}`;
    return /^\w+$/.test(arg) ? "symbol" : "other";
  });
  if (args.length > shown.length) shown.push(`... ${args.length - shown.length} more`);
  return `[${shown.join(", ")}]`;
}

// Unlike the socket-only readers below, the reset witness consumes the unfiltered
// Valgrind syscall log. Start at the first accept entry; never resynchronize after it.
/** @param {Iterable<string | DumpCut> | AsyncIterable<string | DumpCut>} lines
 * @param {() => string} expectedStep the reader's current step, without trace values
 * @param {{rejectOffThread?: boolean}} [options]
 * @returns {AsyncGenerator<ResetRecord>} */
export async function* resetRecords(lines, expectedStep, { rejectOffThread = true } = {}) {
  let pid, pending;
  let window = "warmup", index = 0;
  for await (const line of lines) {
    if (typeof line !== "string") {
      if (line === warmDumpStart) yield { name: "warm-start" };
      else if (line === warmDumpEnd) {
        window = "counted";
        index = 0;
        yield { name: "warm-end" };
      } else if (line === resetDumpStart) yield { name: "counted-start" };
      else throw new Error("body reset trace has an unknown cut");
      continue;
    }
    const row = /^SYSCALL\[(\d+),(\d+)\]\((\d+)\) (.*)$/.exec(line);
    if (!pid) {
      if (row?.[2] !== "1" || !/^sys_accept4?\b/.test(row[4])) continue;
      pid = row[1];
    }
    if (!row || row[1] !== pid) throw new Error("body reset trace has an unidentified record");
    if (row[2] !== "1") {
      // Turnover counts all threads. A clock sweep that purges pages or contends
      // on a lock is extra work even if the serving thread never blocks.
      // By number, or by name on an entry whose number disagrees: a result row has no name.
      const call = row[3] === "28" || /^sys_madvise\b/.test(row[4]) ? "madvise" : row[3] === "202" || /^sys_futex\b/.test(row[4]) ? "futex" : undefined;
      if (call && rejectOffThread) throw new Error(`body reset trace has an off-thread ${call} during ${window}`);
      continue;
    }
    const [, , , nr, body] = row;
    const entry = /^sys_(\w+)\s*\(\s*([^()]*)\s*\)\s*(.*)$/.exec(body);
    let tail;
    if (entry) {
      if (pending) throw new Error("body reset trace has an entry before the pending result");
      const [, name, fields, rest] = entry;
      index++;
      if (String(resetNumbers[/** @type {keyof typeof resetNumbers} */ (name)]) !== nr) {
        const traced = name.length > 44 ? name.slice(0, 41) + "..." : name;
        const number = nr.length > 10 ? "over 10 digits" : nr;
        throw new Error(`body reset trace has an unsupported syscall at ${window} entry ${index}: sys_${traced} (${number}), args ${resetArgShape(fields)}; expected ${expectedStep()}`);
      }
      const blocking = /^--> \[async\] \.\.\.\s*$/.test(rest);
      yield { name, args: fields.trim().split(/\s*,\s*/), blocking };
      if (blocking) { pending = nr; continue; }
      if (!rest.startsWith("[sync]")) throw new Error("body reset trace has an invalid syscall entry");
      tail = rest.slice(6);
    } else {
      if (pending !== nr || !body.startsWith("... [async]")) throw new Error("body reset trace has an unmatched syscall result");
      pending = undefined;
      tail = body.slice("... [async]".length);
    }
    const result = /^ --> (Success|Failure)\((0x[\da-f]+|\d+)\)\s*$/.exec(tail);
    if (!result || (result[1] === "Failure" && !(Number(result[2]) > 0 && Number(result[2]) <= 4095))) {
      throw new Error("body reset trace has an invalid syscall result");
    }
    yield { name: "result", result: Number(result[2]) * (result[1] === "Success" ? 1 : -1) };
  }
}

/** Yield events for accepted sockets, not for any other descriptor. Closing drains can
 * still own their socket after the client sees EOF and opens the next connection.
 * @param {Iterable<string> | AsyncIterable<string>} lines
 * @param {{ overlapping?: boolean }} [options] */
export async function* socketEvents(lines, { overlapping = false } = {}) {
  const sockets = new Set();
  let pending;
  for await (const line of lines) {
    const start = /^(SYSCALL\[\d+,1\]\(\d+\)) sys_(accept4?|recvfrom|writev?|sendto|sendmsg|shutdown|close)\s*\(\s*(\d+)(?:,|\s*\))/.exec(line);
    if (start) {
      const [, id, kind, rawFd] = start;
      const fd = Number(rawFd);
      pending = undefined;
      if (kind === "accept" || kind === "accept4") pending = { id, event: "accept" };
      else if (sockets.has(fd)) {
        if (kind === "close") pending = { id, fd, event: "close" };
        else if (kind === "shutdown") {
          if (/^\s*1\s*\)/.test(line.slice(start[0].length))) pending = { id, fd, event: "shutdownWrite" };
        } else if (kind === "recvfrom") {
          // An empty request to recvfrom is not EOF. Ignore peek and other modes too.
          const read = /^\s*\S+,\s*([1-9]\d*),\s*0,\s*0x0,\s*0x0\s*\)/.exec(line.slice(start[0].length));
          if (read) pending = { id, fd, event: "receive", limit: Number(read[1]) };
        } else {
          yield { event: "writeAttempt", fd, size: 0 };
          pending = { id, fd, event: "write" };
        }
      }
    }
    if (!pending || !line.startsWith(pending.id)) continue;
    const result = /--> (Success|Failure)\((0x[\da-f]+|\d+)\)/i.exec(line);
    if (!result) continue;
    const { event, limit, fd = Number(result[2]) } = pending;
    pending = undefined;
    const size = Number(result[2]);
    if (result[1] !== "Success") {
      if (event === "receive") yield { event: "receiveError", fd, size, limit };
      continue;
    }
    if (event === "accept") {
      if (!overlapping) sockets.clear();
      sockets.add(fd);
    } else if (event === "close") sockets.delete(fd);
    yield { event, fd, size, limit };
  }
}
