// Valgrind's syscall log, not instrumentation in the counted program. The probe serves
// on thread 1, and the driver opens the next connection only after reading this reply.

export const resetDumpStart = Symbol("counted reset dump requested");

/** Yield events for accepted sockets, not for any other descriptor. Closing drains can
 * still own their socket after the client sees EOF and opens the next connection.
 * @param {Iterable<string | typeof resetDumpStart> | AsyncIterable<string | typeof resetDumpStart>} lines
 * @param {{ overlapping?: boolean, strictReset?: boolean }} [options] */
export async function* socketEvents(lines, { overlapping = false, strictReset = false } = {}) {
  const sockets = new Set();
  let pending;
  for await (const line of lines) {
    if (line === resetDumpStart) {
      if (strictReset) yield { event: "dump", fd: -1, size: 0 };
      continue;
    }
    if (strictReset) {
      const wait = /^(SYSCALL\[\d+,1\]\(\d+\)) sys_epoll_((?:p?wait)\w*)\b/.exec(line);
      if (wait) {
        const timeout = /^\s*\([^,]+,[^,]+,[^,]+,\s*(-?\d+|0x[\da-f]+)\s*[,)]/i.exec(line.slice(wait[0].length));
        if ((wait[2] !== "wait" && wait[2] !== "pwait") || !timeout) {
          throw new Error("body reset trace has an unsupported epoll wait");
        }
        pending = { id: wait[1], event: "wake", fd: -1 };
        yield { event: "poll", fd: -1, size: Number(timeout[1]) };
      }
    }
    const start = /^(SYSCALL\[\d+,1\]\(\d+\)) sys_(accept4?|recvfrom|writev?|sendto|sendmsg|shutdown|close)\s*\(\s*(\d+)(?:,|\s*\))/.exec(line);
    if (start) {
      const [, id, kind, rawFd] = start;
      const fd = Number(rawFd);
      pending = undefined;
      if (kind === "accept" || kind === "accept4") pending = { id, event: "accept", listener: fd };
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
    const { event, limit, listener, fd = Number(result[2]) } = pending;
    pending = undefined;
    const size = Number(result[2]);
    if (result[1] !== "Success") {
      if (event === "wake") yield { event: "pollError", fd, size };
      if (event === "accept" && strictReset) yield { event: "acceptError", fd: listener ?? -1, size };
      if (event === "receive") yield { event: "receiveError", fd, size, limit };
      continue;
    }
    if (event === "accept") {
      if (!overlapping) sockets.clear();
      sockets.add(fd);
    } else if (event === "close") sockets.delete(fd);
    yield { event, fd, size, limit, ...(strictReset && event === "accept" && { listener }) };
  }
}
