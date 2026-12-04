// Valgrind's syscall log, not instrumentation in the counted program. The probe serves
// on thread 1, and the driver opens the next connection only after reading this reply.

/** Yield events for the serially accepted socket, not for any other descriptor.
 * @param {Iterable<string> | AsyncIterable<string>} lines */
export async function* socketEvents(lines) {
  let socket;
  let pending;
  for await (const line of lines) {
    const start = /^(SYSCALL\[\d+,1\]\(\d+\)) sys_(accept4?|recvfrom|writev?|sendto|sendmsg|close)\s*\(\s*(\d+)(?:,|\s*\))/.exec(line);
    if (start) {
      const [, id, kind, fd] = start;
      pending = undefined;
      if (kind === "accept" || kind === "accept4") pending = { id, event: "accept" };
      else if (Number(fd) === socket) {
        if (kind === "close") pending = { id, event: "close" };
        else if (kind === "recvfrom") {
          // An empty request to recvfrom is not EOF. Ignore peek and other modes too.
          const read = /^\s*\S+,\s*([1-9]\d*),\s*0,\s*0x0,\s*0x0\s*\)/.exec(line.slice(start[0].length));
          if (read) pending = { id, event: "receive", limit: Number(read[1]) };
        } else {
          yield { event: "writeAttempt", size: 0 };
          pending = { id, event: "write" };
        }
      }
    }
    if (!pending || !line.startsWith(pending.id)) continue;
    const result = /--> (Success|Failure)\((0x[\da-f]+|\d+)\)/i.exec(line);
    if (!result) continue;
    const { event, limit } = pending;
    pending = undefined;
    if (result[1] !== "Success") continue;
    const size = Number(result[2]);
    if (event === "accept") socket = size;
    else if (event === "close") socket = undefined;
    yield { event, size, limit };
  }
}
